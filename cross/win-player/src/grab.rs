//! The closed hand shown while something is dragged. Windows has no such pointer of its own (winit
//! gives the four-way arrow for `CursorIcon::Grabbing`), so it is drawn here, as the Mac's closedHand.
use winit::window::{CustomCursor, CustomCursorSource};

/// `#` black edge, `o` white, anything else clear.
const HAND: [&str; 17] = [
    "                    ",
    "     ## ## ##       ",
    "    #oo#oo#oo##     ",
    "    #oo#oo#oo#o#    ",
    "    #oo#oo#oo#o#    ",
    "    #oooooooooo#    ",
    "  ###oooooooooo#    ",
    " #oo#oooooooooo#    ",
    " #ooooooooooooo#    ",
    "  #oooooooooooo#    ",
    "   #ooooooooooo#    ",
    "   #oooooooooo#     ",
    "    #ooooooooo#     ",
    "     #oooooooo#     ",
    "     #oooooooo#     ",
    "     ##########     ",
    "                    ",
];
const WIDE: usize = 20;
/// Each dot of the drawing is this many pixels, so that it is not tiny on a scaled display.
const DOT: usize = 2;

fn picture() -> (Vec<u8>, u16, u16) {
    let (w, h) = (WIDE * DOT, HAND.len() * DOT);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let line = HAND[y / DOT].as_bytes();
        for x in 0..w {
            rgba.extend_from_slice(match line[x / DOT] { b'#' => &[0, 0, 0, 255], b'o' => &[255, 255, 255, 255], _ => &[0, 0, 0, 0] });
        }
    }
    (rgba, w as u16, h as u16)
}

/// The pointer's hot spot is the middle of the hand.
pub fn closed_hand() -> Option<CustomCursorSource> {
    let (rgba, w, h) = picture();
    CustomCursor::from_rgba(rgba, w, h, w / 2, h / 2).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closed_hand_is_a_whole_picture() {
        assert!(HAND.iter().all(|l| l.len() == WIDE));
        let (rgba, w, h) = picture();
        assert_eq!(rgba.len(), w as usize * h as usize * 4);
        assert!(closed_hand().is_some());
    }
}
