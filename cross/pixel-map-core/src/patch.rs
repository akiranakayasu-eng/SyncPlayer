use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub enum Error {
    Universe(u32),
    Channel(usize),
    SlotCount(usize),
    Pixel(usize, usize),
    Frame { want: usize, got: usize },
    Fixture(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order { Raster, Serpentine }

/// Where pixel number 0 sits on the grid, and so where the strip starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin { TopLeft, TopRight, BottomLeft, BottomRight }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorOrder { Rgb, Rbg, Grb, Gbr, Brg, Bgr }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum White { None, Last, First }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhiteMode {
    /// W = min(R,G,B) and it is subtracted from R, G, B.
    Subtract,
    /// W = 0, R, G, B untouched.
    Zero,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fixture {
    pub id: String,
    pub grid_w: usize,
    pub grid_h: usize,
    pub order: Order,
    pub origin: Origin,
    pub start_universe: u32,
    /// 1..=512
    pub start_channel: usize,
    pub color: ColorOrder,
    pub white: White,
    pub white_mode: WhiteMode,
    /// Unused channels after each pixel.
    pub skip_channels: usize,
    /// true: a pixel may straddle the end of a universe. false: it moves whole to the next one.
    pub split_pixels: bool,
}

impl Fixture {
    pub fn channels_per_pixel(&self) -> usize { if self.white == White::None { 3 } else { 4 } }
    fn stride(&self) -> usize { self.channels_per_pixel() + self.skip_channels }

    fn validate(&self) -> Result<(), Error> {
        if self.grid_w == 0 || self.grid_h == 0 { return Err(Error::Fixture("empty grid")); }
        if !(1..=512).contains(&self.start_channel) { return Err(Error::Channel(self.start_channel)); }
        if self.stride() > 512 { return Err(Error::Fixture("pixel wider than a universe")); }
        Ok(())
    }

    /// Strip position (0-based) of grid pixel (x, y), x right, y down.
    pub fn strip_index(&self, x: usize, y: usize) -> Result<usize, Error> {
        if x >= self.grid_w || y >= self.grid_h { return Err(Error::Pixel(x, y)); }
        let (mut cx, mut cy) = (x, y);
        if matches!(self.origin, Origin::TopRight | Origin::BottomRight) { cx = self.grid_w - 1 - cx; }
        if matches!(self.origin, Origin::BottomLeft | Origin::BottomRight) { cy = self.grid_h - 1 - cy; }
        let col = if self.order == Order::Serpentine && cy % 2 == 1 { self.grid_w - 1 - cx } else { cx };
        Ok(cy * self.grid_w + col)
    }

    /// Universe and first channel (1..=512) of the pixel at strip position `n`.
    pub fn locate_index(&self, n: usize) -> Result<(u32, usize), Error> {
        self.validate()?;
        let s = self.stride();
        let first = self.start_channel - 1;
        let (uni, ch0) = if self.split_pixels {
            let abs = first + n * s;
            (abs / 512, abs % 512)
        } else {
            let in_first = (512 - first) / s;
            if n < in_first { (0, first + n * s) } else {
                let per = 512 / s;
                let k = n - in_first;
                (1 + k / per, (k % per) * s)
            }
        };
        let u = self.start_universe as u64 + uni as u64;
        if u > u32::MAX as u64 { return Err(Error::Universe(u32::MAX)); }
        Ok((u as u32, ch0 + 1))
    }

    /// Universe and first channel of grid pixel (x, y).
    pub fn locate(&self, x: usize, y: usize) -> Result<(u32, usize), Error> {
        self.locate_index(self.strip_index(x, y)?)
    }

    fn colors(&self, rgb: [u8; 3]) -> Vec<u8> {
        let [r, g, b] = rgb;
        let (mut r, mut g, mut b, mut w) = (r, g, b, 0u8);
        if self.white != White::None && self.white_mode == WhiteMode::Subtract {
            w = r.min(g).min(b);
            r -= w; g -= w; b -= w;
        }
        let mut out: Vec<u8> = match self.color {
            ColorOrder::Rgb => vec![r, g, b],
            ColorOrder::Rbg => vec![r, b, g],
            ColorOrder::Grb => vec![g, r, b],
            ColorOrder::Gbr => vec![g, b, r],
            ColorOrder::Brg => vec![b, r, g],
            ColorOrder::Bgr => vec![b, g, r],
        };
        match self.white {
            White::None => {}
            White::Last => out.push(w),
            White::First => out.insert(0, w),
        }
        out
    }
}

/// Applies `out = round(255 * (in/255)^gamma)`. gamma 1.0 returns the frame unchanged.
pub fn apply_gamma(frame: &[[u8; 3]], gamma: f64) -> Vec<[u8; 3]> {
    if gamma == 1.0 { return frame.to_vec(); }
    let lut: Vec<u8> = (0..256).map(|i| (255.0 * (i as f64 / 255.0).powf(gamma)).round().clamp(0.0, 255.0) as u8).collect();
    frame.iter().map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]).collect()
}

/// Packs a frame (row-major `grid_w * grid_h` RGB) into DMX slots per universe, sorted by universe.
/// Each universe's vector ends at its last used channel (at most 512). Unused channels in between are 0.
pub fn pack(fx: &Fixture, frame: &[[u8; 3]]) -> Result<Vec<(u32, Vec<u8>)>, Error> {
    fx.validate()?;
    let want = fx.grid_w * fx.grid_h;
    if frame.len() != want { return Err(Error::Frame { want, got: frame.len() }); }
    let mut map: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    for y in 0..fx.grid_h {
        for x in 0..fx.grid_w {
            let n = fx.strip_index(x, y)?;
            let (uni, ch) = fx.locate_index(n)?;
            for (k, v) in fx.colors(frame[y * fx.grid_w + x]).into_iter().enumerate() {
                let slot = ch - 1 + k;
                let (u, s) = (uni as u64 + (slot / 512) as u64, slot % 512);
                if u > u32::MAX as u64 { return Err(Error::Universe(u32::MAX)); }
                let buf = map.entry(u as u32).or_default();
                if buf.len() <= s { buf.resize(s + 1, 0); }
                buf[s] = v;
            }
        }
    }
    Ok(map.into_iter().collect())
}
