//! gen-core stage 1: test patterns as RGBA8 buffers (row-major, top-left origin, alpha 255).
//! gen-core 段 1: テストパターン（RGBA8、左上原点）。計算だけで、GPU・画面は使わない。
//! 自前の定義: 色帯の色は一般的な 75% の 7 色（白・黄・シアン・緑・マゼンタ・赤・青）。

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// 格子線: 一辺 `cell` 画素ごとに幅 `line` 画素の線。縁にも線を引く。
    Grid { cell: u32, line: u32 },
    /// 縦の色帯 7 本。
    ColorBars,
    /// 黒から白までの縦の灰色段 `steps`（2 以上）。
    GrayRamp { steps: u32 },
    /// 市松模様。一辺 `cell` 画素。
    Checker { cell: u32 },
    /// 縁から `border` 画素の白い枠（中は黒）。面の輪郭の確認用。
    Outline { border: u32 },
}

#[derive(Debug, PartialEq)]
pub enum GenError { Size, Param }

fn px(buf: &mut [u8], w: u32, x: u32, y: u32, c: [u8; 3]) {
    let i = ((y * w + x) * 4) as usize;
    buf[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
}

pub fn render(p: Pattern, w: u32, h: u32) -> Result<Vec<u8>, GenError> {
    if w == 0 || h == 0 || (w as u64) * (h as u64) > 64 << 20 { return Err(GenError::Size); }
    let mut b = vec![0u8; (w * h * 4) as usize];
    const BARS: [[u8; 3]; 7] = [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191]];
    match p {
        Pattern::Grid { cell, line } => {
            if cell < 2 || line == 0 || line >= cell { return Err(GenError::Param); }
            for y in 0..h { for x in 0..w {
                let on = x % cell < line || y % cell < line || x >= w - line || y >= h - line;
                px(&mut b, w, x, y, if on { [255, 255, 255] } else { [0, 0, 0] });
            } }
        }
        Pattern::ColorBars => for y in 0..h { for x in 0..w { px(&mut b, w, x, y, BARS[(x as u64 * 7 / w as u64) as usize]); } },
        Pattern::GrayRamp { steps } => {
            if steps < 2 { return Err(GenError::Param); }
            for y in 0..h { for x in 0..w {
                let s = (x as u64 * steps as u64 / w as u64) as u32; let v = (s as u64 * 255 / (steps as u64 - 1)) as u8;
                px(&mut b, w, x, y, [v, v, v]);
            } }
        }
        Pattern::Checker { cell } => {
            if cell == 0 { return Err(GenError::Param); }
            for y in 0..h { for x in 0..w { let v = if (x / cell + y / cell) % 2 == 0 { 255 } else { 0 }; px(&mut b, w, x, y, [v, v, v]); } }
        }
        Pattern::Outline { border } => {
            if border == 0 || border * 2 >= w.min(h) { return Err(GenError::Param); }
            for y in 0..h { for x in 0..w {
                let on = x < border || y < border || x >= w - border || y >= h - border;
                px(&mut b, w, x, y, if on { [255, 255, 255] } else { [0, 0, 0] });
            } }
        }
    }
    Ok(b)
}
