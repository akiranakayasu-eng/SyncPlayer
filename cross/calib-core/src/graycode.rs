/// Which coordinate a pattern encodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis { X, Y }

/// One frame of the sequence the app shows (and the camera captures), in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Black,
    White,
    /// `bit` counts from the most significant bit (0) down.
    Bit { axis: Axis, bit: u32, inverted: bool },
}

/// Gray code pattern set for a projector of `width` x `height`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrayCode {
    pub width: u32,
    pub height: u32,
    pub bits_x: u32,
    pub bits_y: u32,
}

fn bits_for(n: u32) -> u32 { if n <= 1 { 0 } else { 32 - (n - 1).leading_zeros() } }

impl GrayCode {
    pub fn new(width: u32, height: u32) -> GrayCode {
        GrayCode { width, height, bits_x: bits_for(width), bits_y: bits_for(height) }
    }

    /// Black, White, then for X and Y: every bit as a pattern followed by its inverse.
    pub fn frames(&self) -> Vec<Frame> {
        let mut v = vec![Frame::Black, Frame::White];
        for (axis, n) in [(Axis::X, self.bits_x), (Axis::Y, self.bits_y)] {
            for bit in 0..n {
                v.push(Frame::Bit { axis, bit, inverted: false });
                v.push(Frame::Bit { axis, bit, inverted: true });
            }
        }
        v
    }

    /// Luma image (0 or 255), row-major `width * height`.
    pub fn render(&self, f: Frame) -> Vec<u8> {
        let mut out = vec![0u8; (self.width * self.height) as usize];
        for y in 0..self.height {
            for x in 0..self.width {
                out[(y * self.width + x) as usize] = self.value(f, x, y);
            }
        }
        out
    }

    fn value(&self, f: Frame, x: u32, y: u32) -> u8 {
        match f {
            Frame::Black => 0,
            Frame::White => 255,
            Frame::Bit { axis, bit, inverted } => {
                let (c, n) = if axis == Axis::X { (x, self.bits_x) } else { (y, self.bits_y) };
                let gray = c ^ (c >> 1);
                let on = (gray >> (n - 1 - bit)) & 1 == 1;
                if on != inverted { 255 } else { 0 }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Thresholds {
    /// Smallest (white - black) a camera pixel needs to count as lit by the projector.
    pub black: i32,
    /// Smallest |pattern - inverse| for a bit to be trusted.
    pub white: i32,
}

impl Default for Thresholds { fn default() -> Thresholds { Thresholds { black: 20, white: 10 } } }

/// For every camera pixel: the projector pixel it sees, or `None` (shadow, too dark, unclear).
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded {
    pub cam_w: u32,
    pub cam_h: u32,
    pub proj: Vec<Option<(u32, u32)>>,
}

impl Decoded {
    pub fn valid_count(&self) -> usize { self.proj.iter().filter(|p| p.is_some()).count() }
}

fn gray_to_bin(mut g: u32) -> u32 {
    let mut b = 0;
    while g != 0 { b ^= g; g >>= 1; }
    b
}

/// `images` are camera luma images, one per `gc.frames()` entry in the same order, each `cam_w * cam_h`.
pub fn decode(gc: &GrayCode, images: &[Vec<u8>], cam_w: u32, cam_h: u32, th: Thresholds) -> Result<Decoded, String> {
    let frames = gc.frames();
    if images.len() != frames.len() { return Err(format!("expected {} images, got {}", frames.len(), images.len())); }
    let n = (cam_w * cam_h) as usize;
    if images.iter().any(|i| i.len() != n) { return Err("image size mismatch".into()); }
    let at = |f: Frame, i: usize| images[frames.iter().position(|g| *g == f).unwrap()][i] as i32;
    let mut proj = vec![None; n];
    for i in 0..n {
        if at(Frame::White, i) - at(Frame::Black, i) < th.black { continue; }
        let mut coord = [0u32; 2];
        let mut ok = true;
        'axes: for (k, (axis, nbits)) in [(Axis::X, gc.bits_x), (Axis::Y, gc.bits_y)].into_iter().enumerate() {
            let mut gray = 0u32;
            for bit in 0..nbits {
                let d = at(Frame::Bit { axis, bit, inverted: false }, i) - at(Frame::Bit { axis, bit, inverted: true }, i);
                if d.abs() < th.white { ok = false; break 'axes; }
                gray = (gray << 1) | (d > 0) as u32;
            }
            coord[k] = gray_to_bin(gray);
        }
        if ok && coord[0] < gc.width && coord[1] < gc.height { proj[i] = Some((coord[0], coord[1])); }
    }
    Ok(Decoded { cam_w, cam_h, proj })
}
