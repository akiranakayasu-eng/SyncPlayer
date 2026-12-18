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

// ---- stage 2: mesh ----
// A curved camera->projector map: the homography inverse plus a smooth bulge (not a homography).
fn bulge(x: f64, y: f64) -> (f64, f64) { (3.0 * (y / 40.0).sin(), 2.5 * (x / 55.0).sin()) }
fn g_cam_to_proj(x: f64, y: f64) -> (f64, f64) {
    let (px, py) = apply(&inv(&H_PC), x, y).unwrap();
    let (bx, by) = bulge(x, y);
    (px + bx, py + by)
}
fn curved_decoded(gc: &GrayCode, cw: u32, ch: u32) -> Decoded {
    let mut proj = vec![None; (cw * ch) as usize];
    for y in 0..ch { for x in 0..cw {
        let (px, py) = g_cam_to_proj(x as f64 + 0.5, y as f64 + 0.5);
        if px >= 0.0 && py >= 0.0 && (px as u32) < gc.width && (py as u32) < gc.height { proj[(y * cw + x) as usize] = Some((px as u32, py as u32)); }
    }}
    Decoded { cam_w: cw, cam_h: ch, proj }
}
fn node_err(fit: &MeshFit) -> (f64, usize) {
    let mut worst = 0.0f64; let mut measured = 0;
    for (n, p) in fit.nodes.iter().zip(fit.node_proj.iter()) {
        let Some((cx, cy)) = *n else { continue };
        measured += 1;
        let (qx, qy) = g_cam_to_proj(cx, cy);
        worst = worst.max(((qx - p.0).powi(2) + (qy - p.1).powi(2)).sqrt());
    }
    (worst, measured)
}
#[test] fn mesh_on_pure_homography_has_tiny_offsets() {
    let gc = GrayCode::new(256, 128);
    let imgs = simulate(&gc, &Sim { cw: 640, ch: 480, ambient: 5.0, amp: 200.0, noise: 0, shadow_x: None });
    let d = decode(&gc, &imgs, 640, 480, Thresholds::default()).unwrap();
    let fit = fit_mesh(&d, 256, 128, 8, 4, 8).unwrap();
    assert!(fit.max_offset(&H_PC) < 1.0, "{}", fit.max_offset(&H_PC));
}
#[test] fn mesh_follows_a_curved_surface() {
    let gc = GrayCode::new(256, 128);
    let d = curved_decoded(&gc, 640, 480);
    let fit = fit_mesh(&d, 256, 128, 8, 4, 8).unwrap();
    let (worst, measured) = node_err(&fit);
    assert!(measured >= 35, "measured {measured}");
    assert!(worst < 0.8, "worst {worst}");
}
#[test] fn mesh_beats_homography_on_curved_surface() {
    let gc = GrayCode::new(256, 128);
    let d = curved_decoded(&gc, 640, 480);
    let fit = fit_mesh(&d, 256, 128, 8, 4, 8).unwrap();
    let (s, t) = points(&d, 7);
    let (h, _) = fit_homography_ransac(&s, &t, 3.0, 200, 1, 20).unwrap();
    assert!(fit.max_offset(&h) > 1.5, "{}", fit.max_offset(&h)); // the bend is real: a homography alone misses it
}
#[test] fn mesh_sizes_1x1_to_16x16() {
    let gc = GrayCode::new(256, 128);
    let d = curved_decoded(&gc, 640, 480);
    for (c, r) in [(1, 1), (2, 2), (4, 3), (16, 16)] {
        let fit = fit_mesh(&d, 256, 128, c, r, 6).unwrap();
        assert_eq!(fit.nodes.len(), (c + 1) * (r + 1));
        let (worst, measured) = node_err(&fit);
        assert!(measured * 4 >= fit.nodes.len() * 3, "{c}x{r}");
        // a coarse mesh fits one affine patch per node over a big window, so it cannot follow the bend closely
        assert!(worst < if c >= 4 { 1.0 } else { 6.0 }, "{c}x{r}: {worst}");
    }
}
#[test] fn mesh_node_missing_in_shadow() {
    let gc = GrayCode::new(256, 128);
    let mut d = curved_decoded(&gc, 640, 480);
    for y in 0..480usize { for x in 0..200usize { d.proj[y * 640 + x] = None; } }
    let fit = fit_mesh(&d, 256, 128, 8, 4, 8).unwrap();
    assert!(fit.nodes.iter().any(|n| n.is_none()));
    assert!(fit.nodes.iter().any(|n| n.is_some()));
}
#[test] fn mesh_empty_decoded_all_none() {
    let d = Decoded { cam_w: 10, cam_h: 10, proj: vec![None; 100] };
    assert!(fit_mesh(&d, 64, 64, 4, 4, 8).unwrap().nodes.iter().all(|n| n.is_none()));
}
#[test] fn mesh_bad_arguments() {
    let d = Decoded { cam_w: 10, cam_h: 10, proj: vec![None; 100] };
    assert!(fit_mesh(&d, 64, 64, 0, 4, 8).is_err());
    assert!(fit_mesh(&d, 1, 64, 4, 4, 8).is_err());
    let bad = Decoded { cam_w: 10, cam_h: 10, proj: vec![None; 99] };
    assert!(fit_mesh(&bad, 64, 64, 4, 4, 8).is_err());
}
#[test] fn mesh_low_resolution_camera_grows_radius() {
    let gc = GrayCode::new(256, 128);
    let d = curved_decoded(&gc, 160, 120); // camera has fewer pixels than the projector, and sees only its left part
    let fit = fit_mesh(&d, 256, 128, 8, 4, 8).unwrap();
    let (worst, measured) = node_err(&fit);
    assert!(measured >= 12 && measured < 45, "measured {measured}");
    assert!(worst < 2.5, "worst {worst}");
}

// ---- stage 3: edge blend ----
// Two projectors (256x128 each) side by side or stacked in a camera view; maps are linear so the answer is known.
fn band(cw: u32, ch: u32, cam_x: (f64, f64), cam_y: (f64, f64)) -> Decoded {
    let mut proj = vec![None; (cw * ch) as usize];
    for y in 0..ch { for x in 0..cw {
        let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
        if fx >= cam_x.0 && fx < cam_x.1 && fy >= cam_y.0 && fy < cam_y.1 {
            let px = ((fx - cam_x.0) / (cam_x.1 - cam_x.0) * 256.0) as u32;
            let py = ((fy - cam_y.0) / (cam_y.1 - cam_y.0) * 128.0) as u32;
            proj[(y * cw + x) as usize] = Some((px.min(255), py.min(127)));
        }
    }}
    Decoded { cam_w: cw, cam_h: ch, proj }
}
fn near(a: f64, b: f64, tol: f64) -> bool { (a - b).abs() <= tol }

#[test] fn blend_side_by_side() {
    let a = band(800, 300, (0.0, 420.0), (0.0, 300.0));
    let b = band(800, 300, (380.0, 800.0), (0.0, 300.0));
    let f = fit_blend(&a, (256, 128), &b, (256, 128), 100).unwrap();
    assert!(near(f.a[1], 40.0 / 420.0, 0.01), "{:?}", f.a); // A's right edge
    assert!(near(f.b[0], 40.0 / 420.0, 0.01), "{:?}", f.b); // B's left edge
    assert_eq!((f.a[0], f.a[2], f.a[3]), (0.0, 0.0, 0.0));
    assert_eq!((f.b[1], f.b[2], f.b[3]), (0.0, 0.0, 0.0));
}
#[test] fn blend_swapped_order() {
    let a = band(800, 300, (380.0, 800.0), (0.0, 300.0));
    let b = band(800, 300, (0.0, 420.0), (0.0, 300.0));
    let f = fit_blend(&a, (256, 128), &b, (256, 128), 100).unwrap();
    assert!(f.a[0] > 0.05 && f.a[1] == 0.0 && f.b[1] > 0.05 && f.b[0] == 0.0);
}
#[test] fn blend_stacked() {
    let a = band(400, 600, (0.0, 400.0), (0.0, 330.0));
    let b = band(400, 600, (0.0, 400.0), (270.0, 600.0));
    let f = fit_blend(&a, (256, 128), &b, (256, 128), 100).unwrap();
    assert!(near(f.a[3], 60.0 / 330.0, 0.01), "{:?}", f.a);
    assert!(near(f.b[2], 60.0 / 330.0, 0.01), "{:?}", f.b);
}
#[test] fn blend_no_overlap_err() {
    let a = band(800, 300, (0.0, 400.0), (0.0, 300.0));
    let b = band(800, 300, (400.0, 800.0), (0.0, 300.0));
    assert!(fit_blend(&a, (256, 128), &b, (256, 128), 100).is_err());
}
#[test] fn blend_ignores_a_few_stray_pixels() {
    let a = band(800, 300, (0.0, 420.0), (0.0, 300.0));
    let mut b = band(800, 300, (380.0, 800.0), (0.0, 300.0));
    // stray pixels of B seen far inside A
    for i in 0..30usize { b.proj[(50 + i) * 800 + 10] = Some((10, 10)); }
    let f = fit_blend(&a, (256, 128), &b, (256, 128), 100).unwrap();
    assert!(near(f.a[1], 40.0 / 420.0, 0.02), "{:?}", f.a);
}
#[test] fn blend_with_holes_in_the_overlap() {
    let a = band(800, 300, (0.0, 420.0), (0.0, 300.0));
    let mut b = band(800, 300, (380.0, 800.0), (0.0, 300.0));
    for i in (0..b.proj.len()).step_by(3) { b.proj[i] = None; }
    let f = fit_blend(&a, (256, 128), &b, (256, 128), 100).unwrap();
    assert!(near(f.b[0], 40.0 / 420.0, 0.02), "{:?}", f.b);
}
#[test] fn blend_corner_overlap_not_decided() {
    let a = band(800, 600, (0.0, 420.0), (0.0, 320.0));
    let b = band(800, 600, (380.0, 800.0), (280.0, 600.0));
    assert!(fit_blend(&a, (256, 128), &b, (256, 128), 100).is_err());
}
#[test] fn blend_camera_size_mismatch() {
    let a = band(800, 300, (0.0, 420.0), (0.0, 300.0));
    let b = band(400, 300, (0.0, 420.0), (0.0, 300.0));
    assert!(fit_blend(&a, (256, 128), &b, (256, 128), 1).is_err());
}
#[test] fn blend_widths_between_zero_and_one() {
    for ov in [10.0, 40.0, 100.0, 200.0] {
        let a = band(800, 300, (0.0, 400.0 + ov / 2.0), (0.0, 300.0));
        let b = band(800, 300, (400.0 - ov / 2.0, 800.0), (0.0, 300.0));
        let f = fit_blend(&a, (256, 128), &b, (256, 128), 10).unwrap();
        assert!(f.a.iter().chain(f.b.iter()).all(|v| (0.0..=1.0).contains(v)), "{ov}: {f:?}");
        assert!(near(f.a[1], ov / (400.0 + ov / 2.0), 0.02), "{ov}: {:?}", f.a);
    }
}
