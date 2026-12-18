use calib_core::*;

fn mat(h: Homography) -> Homography { h }
// proj -> camera: a perspective-ish map
const H_PC: Homography = [[1.1, 0.12, 20.0], [-0.08, 1.05, 14.0], [0.0004, 0.0002, 1.0]];

fn inv(m: &Homography) -> Homography {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let c = |r1: usize, c1: usize, r2: usize, c2: usize| m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1];
    [[c(1, 1, 2, 2) / det, -c(0, 1, 2, 2) / det, c(0, 1, 1, 2) / det], [-c(1, 0, 2, 2) / det, c(0, 0, 2, 2) / det, -c(0, 0, 1, 2) / det], [c(1, 0, 2, 1) / det, -c(0, 0, 2, 1) / det, c(0, 0, 1, 1) / det]]
}

struct Sim { cw: u32, ch: u32, ambient: f64, amp: f64, noise: i32, shadow_x: Option<u32> }

fn simulate(gc: &GrayCode, sim: &Sim) -> Vec<Vec<u8>> {
    let hinv = inv(&H_PC);
    let mut seed = 12345u64;
    let mut rnd = |m: i32| -> i32 { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); if m == 0 { 0 } else { ((seed >> 33) as i32 % (2 * m + 1)) - m } };
    gc.frames().iter().map(|&f| {
        let pat = gc.render(f);
        let mut img = vec![0u8; (sim.cw * sim.ch) as usize];
        for y in 0..sim.ch { for x in 0..sim.cw {
            let (px, py) = apply(&hinv, x as f64 + 0.5, y as f64 + 0.5).unwrap();
            let lit = px >= 0.0 && py >= 0.0 && (px as u32) < gc.width && (py as u32) < gc.height;
            let mut v = sim.ambient;
            let in_shadow = sim.shadow_x.map_or(false, |s| x < s);
            if lit && !in_shadow { v += sim.amp * pat[(py as u32 * gc.width + px as u32) as usize] as f64 / 255.0; }
            img[(y * sim.cw + x) as usize] = (v as i32 + rnd(sim.noise)).clamp(0, 255) as u8;
        }}
        img
    }).collect()
}

fn corners_err(h: &Homography, gc: &GrayCode) -> f64 {
    let pts = [(0.0, 0.0), (gc.width as f64, 0.0), (gc.width as f64, gc.height as f64), (0.0, gc.height as f64), (gc.width as f64 / 2.0, gc.height as f64 / 2.0)];
    pts.iter().map(|&(x, y)| { let a = apply(h, x, y).unwrap(); let b = apply(&H_PC, x, y).unwrap(); ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() }).fold(0.0, f64::max)
}

fn points(d: &Decoded, step: usize) -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
    let (mut s, mut t) = (vec![], vec![]);
    for (i, p) in d.proj.iter().enumerate().step_by(step) {
        if let Some((px, py)) = p { s.push((*px as f64 + 0.5, *py as f64 + 0.5)); t.push(((i as u32 % d.cam_w) as f64 + 0.5, (i as u32 / d.cam_w) as f64 + 0.5)); }
    }
    (s, t)
}

#[test] fn bit_counts() { let g = GrayCode::new(1024, 768); assert_eq!((g.bits_x, g.bits_y), (10, 10)); assert_eq!(GrayCode::new(1920, 1080).bits_y, 11); assert_eq!(GrayCode::new(1, 1).bits_x, 0); }
#[test] fn frame_count() { let g = GrayCode::new(256, 128); assert_eq!(g.frames().len(), 2 + 2 * 8 + 2 * 7); }
#[test] fn black_and_white_render() { let g = GrayCode::new(8, 4); assert!(g.render(Frame::Black).iter().all(|&v| v == 0)); assert!(g.render(Frame::White).iter().all(|&v| v == 255)); }
#[test] fn inverse_is_complement() {
    let g = GrayCode::new(16, 8);
    let a = g.render(Frame::Bit { axis: Axis::X, bit: 2, inverted: false });
    let b = g.render(Frame::Bit { axis: Axis::X, bit: 2, inverted: true });
    assert!(a.iter().zip(b.iter()).all(|(x, y)| *x as u32 + *y as u32 == 255));
}
#[test] fn neighbors_differ_in_one_bit() {
    let g = GrayCode::new(64, 4);
    let imgs: Vec<_> = g.frames().into_iter().filter(|f| matches!(f, Frame::Bit { axis: Axis::X, inverted: false, .. })).map(|f| g.render(f)).collect();
    for x in 0..63usize { let d = imgs.iter().filter(|im| im[x] != im[x + 1]).count(); assert_eq!(d, 1, "x={x}"); }
}
#[test] fn identity_camera_decodes_every_pixel() {
    let g = GrayCode::new(37, 21);
    let imgs: Vec<_> = g.frames().into_iter().map(|f| g.render(f)).collect();
    let d = decode(&g, &imgs, 37, 21, Thresholds::default()).unwrap();
    for y in 0..21u32 { for x in 0..37u32 { assert_eq!(d.proj[(y * 37 + x) as usize], Some((x, y))); } }
}
#[test] fn wrong_image_count_rejected() { let g = GrayCode::new(8, 8); assert!(decode(&g, &[], 8, 8, Thresholds::default()).is_err()); }
#[test] fn wrong_image_size_rejected() { let g = GrayCode::new(8, 8); let imgs: Vec<_> = g.frames().into_iter().map(|f| g.render(f)).collect(); assert!(decode(&g, &imgs, 7, 8, Thresholds::default()).is_err()); }
#[test] fn dark_pixels_are_invalid() {
    let g = GrayCode::new(8, 8);
    let imgs: Vec<_> = g.frames().into_iter().map(|_| vec![5u8; 64]).collect();
    assert_eq!(decode(&g, &imgs, 8, 8, Thresholds::default()).unwrap().valid_count(), 0);
}
#[test] fn unclear_bit_is_invalid() {
    let g = GrayCode::new(8, 8);
    let mut imgs: Vec<_> = g.frames().into_iter().map(|f| g.render(f)).collect();
    let fr = g.frames();
    let k = fr.iter().position(|f| *f == Frame::Bit { axis: Axis::X, bit: 0, inverted: true }).unwrap();
    imgs[k][10] = g.render(Frame::Bit { axis: Axis::X, bit: 0, inverted: false })[10]; // pattern == inverse at pixel 10
    let d = decode(&g, &imgs, 8, 8, Thresholds::default()).unwrap();
    assert_eq!(d.proj[10], None);
    assert_eq!(d.valid_count(), 63);
}
#[test] fn out_of_range_code_is_invalid() {
    let g = GrayCode::new(5, 5); // 3 bits, codes 5..7 are outside
    let imgs: Vec<_> = g.frames().into_iter().map(|f| {
        let hi = GrayCode { width: 8, height: 8, bits_x: 3, bits_y: 3 };
        hi.render(f)
    }).collect();
    let d = decode(&g, &imgs, 8, 8, Thresholds::default()).unwrap();
    assert_eq!(d.valid_count(), 25);
}
#[test] fn exact_fit_from_four_points() {
    let src = [(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0)];
    let dst: Vec<_> = src.iter().map(|p| apply(&H_PC, p.0, p.1).unwrap()).collect();
    let h = fit_homography(&src, &dst).unwrap();
    for p in src { let a = apply(&h, p.0, p.1).unwrap(); let b = apply(&H_PC, p.0, p.1).unwrap(); assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6); }
}
#[test] fn too_few_points_none() { assert!(fit_homography(&[(0.0, 0.0); 3], &[(0.0, 0.0); 3]).is_none()); }
#[test] fn collinear_points_none() { let l: Vec<_> = (0..6).map(|i| (i as f64, i as f64)).collect(); assert!(fit_homography(&l, &l).is_none()); }
#[test] fn nan_points_none() { let mut s = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]; s[2].0 = f64::NAN; let d = s.clone(); assert!(fit_homography(&s, &d).is_none()); }
#[test] fn length_mismatch_none() { assert!(fit_homography(&[(0.0, 0.0); 4], &[(0.0, 0.0); 5]).is_none()); }
#[test] fn apply_degenerate_w_none() { assert!(apply(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]], 1.0, 1.0).is_none()); }
#[test] fn identity_fit() {
    let p: Vec<_> = (0..4).flat_map(|i| (0..4).map(move |j| (i as f64 * 10.0, j as f64 * 7.0))).collect();
    let h = fit_homography(&p, &p).unwrap();
    for r in 0..3 { for c in 0..3 { assert!((h[r][c] - if r == c { 1.0 } else { 0.0 }).abs() < 1e-9); } }
}

fn run(sim: Sim, step: usize) -> f64 {
    let gc = GrayCode::new(256, 128);
    let imgs = simulate(&gc, &sim);
    let d = decode(&gc, &imgs, sim.cw, sim.ch, Thresholds::default()).unwrap();
    assert!(d.valid_count() > 1000, "valid {}", d.valid_count());
    let (s, t) = points(&d, step);
    let (h, inl) = fit_homography_ransac(&s, &t, 2.0, 200, 7, 20).unwrap();
    assert!(inl.iter().filter(|x| **x).count() * 10 > inl.len() * 8);
    corners_err(&h, &gc)
}
#[test] fn simulated_clean() { assert!(run(Sim { cw: 400, ch: 300, ambient: 5.0, amp: 200.0, noise: 0, shadow_x: None }, 3) < 0.5); }
#[test] fn simulated_noise_8() { assert!(run(Sim { cw: 400, ch: 300, ambient: 10.0, amp: 200.0, noise: 8, shadow_x: None }, 3) < 0.6); }
#[test] fn simulated_low_contrast() { assert!(run(Sim { cw: 400, ch: 300, ambient: 40.0, amp: 60.0, noise: 4, shadow_x: None }, 3) < 0.6); }
#[test] fn simulated_shadow_region() { assert!(run(Sim { cw: 400, ch: 300, ambient: 10.0, amp: 200.0, noise: 3, shadow_x: Some(100) }, 3) < 0.6); }
#[test] fn simulated_other_camera_sizes() { for (w, h) in [(320, 240), (640, 480), (800, 450)] { assert!(run(Sim { cw: w, ch: h, ambient: 8.0, amp: 180.0, noise: 3, shadow_x: None }, 5) < 1.0, "{w}x{h}"); } }
#[test] fn ransac_survives_30_percent_outliers() {
    let src: Vec<_> = (0..200).map(|i| ((i % 20) as f64 * 12.0, (i / 20) as f64 * 9.0)).collect();
    let mut dst: Vec<_> = src.iter().map(|p| apply(&H_PC, p.0, p.1).unwrap()).collect();
    for i in (0..200).filter(|i| i % 10 < 3) { dst[i].0 += 50.0 + i as f64; dst[i].1 -= 40.0; }
    let (h, inl) = fit_homography_ransac(&src, &dst, 1.0, 300, 3, 20).unwrap();
    assert!(inl.iter().enumerate().all(|(i, f)| *f == (i % 10 >= 3)));
    let a = apply(&h, 50.0, 40.0).unwrap(); let b = apply(&H_PC, 50.0, 40.0).unwrap();
    assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
}
#[test] fn ransac_is_deterministic() {
    let src: Vec<_> = (0..60).map(|i| ((i % 10) as f64 * 5.0, (i / 10) as f64 * 5.0)).collect();
    let mut dst: Vec<_> = src.iter().map(|p| apply(&H_PC, p.0, p.1).unwrap()).collect();
    dst[3].0 += 30.0;
    assert_eq!(fit_homography_ransac(&src, &dst, 1.0, 50, 1, 8), fit_homography_ransac(&src, &dst, 1.0, 50, 1, 8));
}
#[test] fn ransac_all_outliers_none() {
    let src: Vec<_> = (0..20).map(|i| ((i % 5) as f64 * 3.0, (i / 5) as f64 * 3.0)).collect();
    let dst: Vec<_> = (0..20).map(|i| (((i * 37) % 11) as f64 * 17.0, ((i * 53) % 7) as f64 * 23.0)).collect();
    assert!(fit_homography_ransac(&src, &dst, 0.01, 100, 5, 8).is_none());
}
#[test] fn mat_helper_compiles() { let _ = mat(H_PC); }
