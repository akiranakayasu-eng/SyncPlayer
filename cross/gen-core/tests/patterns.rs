use gen_core::*;
fn at(b: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] { let i = ((y * w + x) * 4) as usize; [b[i], b[i + 1], b[i + 2], b[i + 3]] }
const W: [u8; 4] = [255, 255, 255, 255]; const K: [u8; 4] = [0, 0, 0, 255];

#[test] fn size_and_alpha() {
    for p in [Pattern::Grid { cell: 16, line: 2 }, Pattern::ColorBars, Pattern::GrayRamp { steps: 8 }, Pattern::Checker { cell: 8 }, Pattern::Outline { border: 4 }] {
        let b = render(p, 96, 54).unwrap(); assert_eq!(b.len(), 96 * 54 * 4); assert!(b.chunks(4).all(|c| c[3] == 255)); }
}
#[test] fn grid_lines_and_edges() {
    let b = render(Pattern::Grid { cell: 16, line: 2 }, 64, 48).unwrap();
    assert_eq!(at(&b, 64, 0, 5), W); assert_eq!(at(&b, 64, 1, 5), W); assert_eq!(at(&b, 64, 2, 5), K);
    assert_eq!(at(&b, 64, 63, 5), W); assert_eq!(at(&b, 64, 5, 47), W); assert_eq!(at(&b, 64, 8, 8), K); assert_eq!(at(&b, 64, 16, 8), W);
}
#[test] fn bars_are_seven_equal_columns() {
    let b = render(Pattern::ColorBars, 70, 4).unwrap();
    assert_eq!(at(&b, 70, 0, 0), [191, 191, 191, 255]); assert_eq!(at(&b, 70, 9, 0), [191, 191, 191, 255]); assert_eq!(at(&b, 70, 10, 0), [191, 191, 0, 255]); assert_eq!(at(&b, 70, 69, 0), [0, 0, 191, 255]);
}
#[test] fn gray_ramp_ends_black_to_white_and_monotonic() {
    let b = render(Pattern::GrayRamp { steps: 5 }, 100, 2).unwrap();
    assert_eq!(at(&b, 100, 0, 0), K); assert_eq!(at(&b, 100, 99, 0), W);
    let mut last = 0; for x in 0..100 { let v = at(&b, 100, x, 0)[0]; assert!(v >= last); last = v; }
}
#[test] fn checker_alternates() {
    let b = render(Pattern::Checker { cell: 4 }, 16, 16).unwrap();
    assert_eq!(at(&b, 16, 0, 0), W); assert_eq!(at(&b, 16, 4, 0), K); assert_eq!(at(&b, 16, 0, 4), K); assert_eq!(at(&b, 16, 4, 4), W);
}
#[test] fn outline_border_only() {
    let b = render(Pattern::Outline { border: 3 }, 40, 30).unwrap();
    assert_eq!(at(&b, 40, 0, 15), W); assert_eq!(at(&b, 40, 2, 15), W); assert_eq!(at(&b, 40, 3, 15), K); assert_eq!(at(&b, 40, 39, 29), W); assert_eq!(at(&b, 40, 20, 15), K);
}
#[test] fn bad_parameters_are_errors() {
    assert_eq!(render(Pattern::ColorBars, 0, 10), Err(GenError::Size));
    assert_eq!(render(Pattern::Grid { cell: 4, line: 4 }, 10, 10), Err(GenError::Param));
    assert_eq!(render(Pattern::GrayRamp { steps: 1 }, 10, 10), Err(GenError::Param));
    assert_eq!(render(Pattern::Outline { border: 6 }, 10, 10), Err(GenError::Param));
    assert_eq!(render(Pattern::Checker { cell: 0 }, 10, 10), Err(GenError::Param));
}
