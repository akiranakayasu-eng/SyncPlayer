use stage_core::*;

fn close(a: P2, b: P2, eps: f64) -> bool { (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps }
fn unit() -> [P2; 4] { [P2::new(0.0, 0.0), P2::new(1.0, 0.0), P2::new(1.0, 1.0), P2::new(0.0, 1.0)] }
fn tilted() -> [P2; 4] { [P2::new(0.1, 0.15), P2::new(0.8, 0.05), P2::new(0.9, 0.85), P2::new(0.05, 0.7)] }

#[test] fn identity_quad_maps_through() {
    let s = Surface::quad(unit());
    for &(u, v) in &[(0.0, 0.0), (0.3, 0.7), (1.0, 1.0), (0.5, 0.5)] {
        assert!(close(s.stage_point(u, v), P2::new(u, v), 1e-12));
    }
}
#[test] fn corners_land_on_corners() {
    let s = Surface::quad(tilted());
    let c = s.corners;
    assert!(close(s.stage_point(0.0, 0.0), c[0], 1e-12));
    assert!(close(s.stage_point(1.0, 0.0), c[1], 1e-12));
    assert!(close(s.stage_point(1.0, 1.0), c[2], 1e-12));
    assert!(close(s.stage_point(0.0, 1.0), c[3], 1e-12));
}
#[test] fn round_trip_quad() {
    let s = Surface::quad(tilted());
    for i in 0..=10 { for j in 0..=10 {
        let (u, v) = (i as f64 / 10.0, j as f64 / 10.0);
        let q = s.stage_point(u, v);
        let uv = s.surface_point_at(q).unwrap();
        assert!(close(uv, P2::new(u, v), 1e-9), "{u},{v}");
    }}
}
fn mesh_surface() -> Surface {
    let mut s = Surface::quad(tilted());
    s.mesh_cols = 3; s.mesh_rows = 2;
    s.mesh = vec![P2::ZERO; 4 * 3];
    s.mesh[5] = P2::new(0.02, -0.015);
    s.mesh[6] = P2::new(-0.01, 0.02);
    s
}
#[test] fn round_trip_mesh() {
    let s = mesh_surface();
    s.validate().unwrap();
    for i in 0..=10 { for j in 0..=10 {
        let (u, v) = (i as f64 / 10.0, j as f64 / 10.0);
        let uv = s.surface_point_at(s.stage_point(u, v)).unwrap();
        assert!(close(uv, P2::new(u, v), 1e-6), "{u},{v}: {uv:?}");
    }}
}
#[test] fn zero_mesh_equals_bilinear_quad() {
    let mut s = Surface::quad(tilted());
    s.mesh_cols = 3; s.mesh_rows = 2; s.mesh = vec![P2::ZERO; 12];
    let q = Surface::quad(tilted());
    for &(u, v) in &[(0.2, 0.3), (0.9, 0.1), (0.5, 0.5)] {
        assert!(close(s.stage_point(u, v), q.stage_point(u, v), 1e-12));
    }
}
#[test] fn mesh_node_position_includes_offset() {
    let s = mesh_surface();
    let base = s.homography().map(2.0 / 3.0, 1.0 / 2.0);
    assert!(close(s.node_position(2, 1), P2::new(base.x - 0.01, base.y + 0.02), 1e-12));
}
#[test] fn mesh_offset_hits_node_value_at_node() {
    let s = mesh_surface();
    let o = s.mesh_offset(1.0 / 3.0, 0.5);
    assert!(close(o, P2::new(0.02, -0.015), 1e-12));
}
#[test] fn mesh_offset_clamped_at_edges() {
    let s = mesh_surface();
    let _ = s.mesh_offset(0.0, 0.0);
    let _ = s.mesh_offset(1.0, 1.0);
    let _ = s.mesh_offset(-0.5, 2.0);
}
#[test] fn degenerate_quad_unmaps_none() {
    let line = [P2::new(0.0, 0.0), P2::new(0.5, 0.5), P2::new(1.0, 1.0), P2::new(0.25, 0.25)];
    let s = Surface::quad(line);
    assert_eq!(s.surface_point_at(P2::new(0.4, 0.4)), None);
}
#[test] fn all_same_corners_none() {
    let p = P2::new(0.5, 0.5);
    let s = Surface::quad([p, p, p, p]);
    assert_eq!(s.surface_point_at(P2::new(0.2, 0.2)), None);
}
#[test] fn outside_point_gives_uv_outside() {
    let s = Surface::quad(unit());
    let uv = s.surface_point_at(P2::new(1.5, 0.5)).unwrap();
    assert!(close(uv, P2::new(1.5, 0.5), 1e-12));
    assert_eq!(s.surface_point_inside(P2::new(1.5, 0.5)), None);
    assert!(s.surface_point_inside(P2::new(0.5, 0.5)).is_some());
}
#[test] fn inside_on_edge_ok() {
    let s = Surface::quad(tilted());
    let q = s.stage_point(1.0, 0.5);
    assert!(s.surface_point_inside(q).is_some());
}
#[test] fn rejects_nan_and_inf() {
    let mut s = Surface::quad(unit());
    s.corners[1] = P2::new(f64::NAN, 0.0);
    assert_eq!(s.validate(), Err(Error::NotFinite));
    let mut s = Surface::quad(unit());
    s.mesh[0] = P2::new(f64::INFINITY, 0.0);
    assert_eq!(s.validate(), Err(Error::NotFinite));
    assert_eq!(Surface::quad(unit()).surface_point_at(P2::new(f64::NAN, 0.0)), None);
}
#[test] fn rejects_bad_mesh_size() {
    let mut s = Surface::quad(unit());
    s.mesh_cols = 3; // mesh still has 4 nodes
    assert_eq!(s.validate(), Err(Error::BadMesh));
    s.mesh_cols = 0;
    assert_eq!(s.validate(), Err(Error::BadMesh));
}
#[test] fn bad_mesh_gives_zero_offset() {
    let mut s = Surface::quad(unit());
    s.mesh_cols = 3;
    assert_eq!(s.mesh_offset(0.5, 0.5), P2::ZERO);
}
#[test] fn full_screen_is_identity() {
    let sc = Screen::full();
    assert!(close(sc.stage_to_frame(P2::new(0.3, 0.6)).unwrap(), P2::new(0.3, 0.6), 1e-12));
    assert!(close(sc.frame_to_stage(P2::new(0.3, 0.6)), P2::new(0.3, 0.6), 1e-12));
}
#[test] fn half_screen_covers_left_half() {
    let sc = Screen::new([P2::new(0.0, 0.0), P2::new(0.5, 0.0), P2::new(0.5, 1.0), P2::new(0.0, 1.0)]);
    assert!(close(sc.stage_to_frame(P2::new(0.25, 0.5)).unwrap(), P2::new(0.5, 0.5), 1e-12));
    let f = sc.stage_to_frame(P2::new(0.75, 0.5)).unwrap();
    assert!(f.x > 1.0);
}
#[test] fn tilted_screen_round_trip() {
    let sc = Screen::new(tilted());
    for i in 0..=8 { for j in 0..=8 {
        let f = P2::new(i as f64 / 8.0, j as f64 / 8.0);
        let back = sc.stage_to_frame(sc.frame_to_stage(f)).unwrap();
        assert!(close(back, f, 1e-9));
    }}
}
#[test] fn degenerate_screen_none() {
    let p = P2::new(0.2, 0.2);
    assert_eq!(Screen::new([p, p, p, p]).stage_to_frame(P2::new(0.5, 0.5)), None);
}
#[test] fn parallelogram_is_affine() {
    let s = Surface::quad([P2::new(0.0, 0.0), P2::new(0.6, 0.1), P2::new(0.7, 0.5), P2::new(0.1, 0.4)]);
    let m = s.stage_point(0.5, 0.5);
    assert!(close(m, P2::new(0.35, 0.25), 1e-12));
}
#[test] fn json_round_trip_surface() {
    let s = mesh_surface();
    let j = serde_json::to_string(&s).unwrap();
    let back: Surface = serde_json::from_str(&j).unwrap();
    assert_eq!(s, back);
}
#[test] fn json_round_trip_screen() {
    let mut sc = Screen::new(tilted());
    sc.blend = [0.1, 0.0, 0.05, 0.0];
    let back: Screen = serde_json::from_str(&serde_json::to_string(&sc).unwrap()).unwrap();
    assert_eq!(sc, back);
}
#[test] fn mesh_bend_moves_interior_not_corners() {
    let s = mesh_surface();
    let flat = Surface::quad(tilted());
    assert!(close(s.stage_point(0.0, 0.0), flat.stage_point(0.0, 0.0), 1e-12));
    assert!(!close(s.stage_point(1.0 / 3.0, 0.5), flat.stage_point(1.0 / 3.0, 0.5), 1e-6));
}
#[test] fn large_mesh_16x16_round_trip() {
    let mut s = Surface::quad(tilted());
    s.mesh_cols = 16; s.mesh_rows = 16;
    s.mesh = (0..17 * 17).map(|k| P2::new(((k * 7 % 11) as f64 - 5.0) * 0.0005, ((k * 5 % 13) as f64 - 6.0) * 0.0005)).collect();
    s.validate().unwrap();
    for &(u, v) in &[(0.1, 0.1), (0.5, 0.5), (0.93, 0.2)] {
        let uv = s.surface_point_at(s.stage_point(u, v)).unwrap();
        assert!(close(uv, P2::new(u, v), 1e-5));
    }
}
#[test] fn vectors_file_matches() {
    // vectors/stage-vectors.json holds stage_point values for fixed surfaces; see tools/gen in the file header.
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/vectors/stage-vectors.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 3);
    let mut points = 0;
    for c in cases {
        let s: Surface = serde_json::from_value(c["surface"].clone()).unwrap();
        for p in c["points"].as_array().unwrap() {
            let (u, vv) = (p["u"].as_f64().unwrap(), p["v"].as_f64().unwrap());
            let want = P2::new(p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap());
            assert!(close(s.stage_point(u, vv), want, 1e-9), "{u},{vv}");
            points += 1;
        }
    }
    assert!(points >= 40);
}
