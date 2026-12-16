use pixel_map_core::*;

fn fx(w: usize, h: usize) -> Fixture {
    Fixture { id: "f".into(), grid_w: w, grid_h: h, order: Order::Raster, origin: Origin::TopLeft, start_universe: 1, start_channel: 1,
        color: ColorOrder::Rgb, white: White::None, white_mode: WhiteMode::Zero, skip_channels: 0, split_pixels: true }
}
fn idx(f: &Fixture) -> Vec<usize> { (0..f.grid_h).flat_map(|y| (0..f.grid_w).map(move |x| (x, y))).map(|(x, y)| f.strip_index(x, y).unwrap()).collect() }

#[test] fn raster_topleft() { assert_eq!(idx(&fx(3, 2)), vec![0, 1, 2, 3, 4, 5]); }
#[test] fn serpentine_topleft() { let mut f = fx(3, 2); f.order = Order::Serpentine; assert_eq!(idx(&f), vec![0, 1, 2, 5, 4, 3]); }
#[test] fn raster_topright() { let mut f = fx(3, 2); f.origin = Origin::TopRight; assert_eq!(idx(&f), vec![2, 1, 0, 5, 4, 3]); }
#[test] fn raster_bottomleft() { let mut f = fx(3, 2); f.origin = Origin::BottomLeft; assert_eq!(idx(&f), vec![3, 4, 5, 0, 1, 2]); }
#[test] fn raster_bottomright() { let mut f = fx(3, 2); f.origin = Origin::BottomRight; assert_eq!(idx(&f), vec![5, 4, 3, 2, 1, 0]); }
#[test] fn serp_topright() { let mut f = fx(3, 2); f.order = Order::Serpentine; f.origin = Origin::TopRight; assert_eq!(idx(&f), vec![2, 1, 0, 3, 4, 5]); }
#[test] fn serp_bottomleft() { let mut f = fx(3, 2); f.order = Order::Serpentine; f.origin = Origin::BottomLeft; assert_eq!(idx(&f), vec![5, 4, 3, 0, 1, 2]); }
#[test] fn serp_bottomright() { let mut f = fx(3, 2); f.order = Order::Serpentine; f.origin = Origin::BottomRight; assert_eq!(idx(&f), vec![3, 4, 5, 2, 1, 0]); }
#[test] fn every_origin_is_a_permutation() {
    for o in [Origin::TopLeft, Origin::TopRight, Origin::BottomLeft, Origin::BottomRight] { for s in [Order::Raster, Order::Serpentine] {
        let mut f = fx(5, 4); f.origin = o; f.order = s;
        let mut v = idx(&f); v.sort(); assert_eq!(v, (0..20).collect::<Vec<_>>());
    }}
}
#[test] fn pixel_out_of_grid() { assert_eq!(fx(3, 2).strip_index(3, 0), Err(Error::Pixel(3, 0))); assert_eq!(fx(3, 2).strip_index(0, 2), Err(Error::Pixel(0, 2))); }
#[test] fn locate_first_pixel() { assert_eq!(fx(3, 2).locate(0, 0).unwrap(), (1, 1)); }
#[test] fn locate_second_pixel_rgb() { assert_eq!(fx(3, 2).locate(1, 0).unwrap(), (1, 4)); }
#[test] fn locate_with_start_channel() { let mut f = fx(3, 2); f.start_channel = 10; f.start_universe = 5; assert_eq!(f.locate(1, 0).unwrap(), (5, 13)); }
#[test] fn locate_with_skip() { let mut f = fx(3, 2); f.skip_channels = 1; assert_eq!(f.locate(2, 0).unwrap(), (1, 9)); }
#[test] fn split_pixels_straddles() {
    let mut f = fx(200, 1); f.split_pixels = true; // 170 pixels fill 510 channels; pixel 170 starts at 511
    assert_eq!(f.locate(170, 0).unwrap(), (1, 511));
    assert_eq!(f.locate(171, 0).unwrap(), (2, 2));
}
#[test] fn no_split_moves_pixel_whole() {
    let mut f = fx(200, 1); f.split_pixels = false;
    assert_eq!(f.locate(169, 0).unwrap(), (1, 508));
    assert_eq!(f.locate(170, 0).unwrap(), (2, 1));
    assert_eq!(f.locate(171, 0).unwrap(), (2, 4));
}
#[test] fn no_split_with_offset_start() {
    let mut f = fx(200, 1); f.split_pixels = false; f.start_channel = 500; // room for 4 pixels (500..511)
    assert_eq!(f.locate(3, 0).unwrap(), (1, 509));
    assert_eq!(f.locate(4, 0).unwrap(), (2, 1));
}
#[test] fn bad_start_channel() { let mut f = fx(2, 2); f.start_channel = 0; assert_eq!(f.locate(0, 0), Err(Error::Channel(0))); f.start_channel = 513; assert_eq!(f.locate(0, 0), Err(Error::Channel(513))); }
#[test] fn empty_grid_rejected() { assert!(matches!(fx(0, 2).locate_index(0), Err(Error::Fixture(_)))); }

fn px(r: u8, g: u8, b: u8) -> [u8; 3] { [r, g, b] }
fn one(f: &Fixture, p: [u8; 3]) -> Vec<u8> { let mut f = f.clone(); f.grid_w = 1; f.grid_h = 1; pack(&f, &[p]).unwrap().remove(0).1 }

#[test] fn all_color_orders() {
    let want = [(ColorOrder::Rgb, [1, 2, 3]), (ColorOrder::Rbg, [1, 3, 2]), (ColorOrder::Grb, [2, 1, 3]), (ColorOrder::Gbr, [2, 3, 1]), (ColorOrder::Brg, [3, 1, 2]), (ColorOrder::Bgr, [3, 2, 1])];
    for (c, w) in want { let mut f = fx(1, 1); f.color = c; assert_eq!(one(&f, px(1, 2, 3)), w.to_vec(), "{c:?}"); }
}
#[test] fn rgbw_zero_mode() { let mut f = fx(1, 1); f.white = White::Last; f.white_mode = WhiteMode::Zero; assert_eq!(one(&f, px(10, 20, 30)), vec![10, 20, 30, 0]); }
#[test] fn rgbw_subtract_mode() { let mut f = fx(1, 1); f.white = White::Last; f.white_mode = WhiteMode::Subtract; assert_eq!(one(&f, px(10, 20, 30)), vec![0, 10, 20, 10]); }
#[test] fn wrgb_first() { let mut f = fx(1, 1); f.white = White::First; f.white_mode = WhiteMode::Subtract; assert_eq!(one(&f, px(10, 20, 30)), vec![10, 0, 10, 20]); }
#[test] fn rgbw_pure_white_subtract() { let mut f = fx(1, 1); f.white = White::Last; f.white_mode = WhiteMode::Subtract; assert_eq!(one(&f, px(255, 255, 255)), vec![0, 0, 0, 255]); }
#[test] fn subtract_with_grb() { let mut f = fx(1, 1); f.white = White::Last; f.white_mode = WhiteMode::Subtract; f.color = ColorOrder::Grb; assert_eq!(one(&f, px(10, 20, 30)), vec![10, 0, 20, 10]); }
#[test] fn all_black_and_white_frames() {
    let f = fx(4, 2);
    assert_eq!(pack(&f, &vec![[0, 0, 0]; 8]).unwrap(), vec![(1, vec![0; 24])]);
    assert_eq!(pack(&f, &vec![[255, 255, 255]; 8]).unwrap(), vec![(1, vec![255; 24])]);
}
#[test] fn pack_serpentine_order() {
    let mut f = fx(2, 2); f.order = Order::Serpentine;
    let frame = [px(1, 1, 1), px(2, 2, 2), px(3, 3, 3), px(4, 4, 4)]; // row-major
    let out = pack(&f, &frame).unwrap();
    assert_eq!(out[0].1, vec![1, 1, 1, 2, 2, 2, 4, 4, 4, 3, 3, 3]);
}
#[test] fn pack_skip_channels_zero_filled() {
    let mut f = fx(2, 1); f.skip_channels = 2;
    assert_eq!(pack(&f, &[px(1, 2, 3), px(4, 5, 6)]).unwrap()[0].1, vec![1, 2, 3, 0, 0, 4, 5, 6]);
}
#[test] fn pack_splits_across_universes_straddle() {
    let f = fx(171, 1);
    let frame: Vec<[u8; 3]> = (0..171).map(|i| px(i as u8, 0, 0)).collect();
    let out = pack(&f, &frame).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].0, 1); assert_eq!(out[0].1.len(), 512);
    assert_eq!(out[0].1[510], 170); assert_eq!(out[0].1[511], 0);
    assert_eq!(out[1].0, 2); assert_eq!(out[1].1, vec![0]);
}
#[test] fn pack_no_split_next_universe() {
    let mut f = fx(171, 1); f.split_pixels = false;
    let frame: Vec<[u8; 3]> = (0..171).map(|i| px(i as u8, 9, 8)).collect();
    let out = pack(&f, &frame).unwrap();
    assert_eq!(out[0].1.len(), 510);
    assert_eq!(out[1], (2, vec![170, 9, 8]));
}
#[test] fn pack_wrong_frame_size() { assert_eq!(pack(&fx(2, 2), &[[0, 0, 0]; 3]), Err(Error::Frame { want: 4, got: 3 })); }
#[test] fn gamma_identity_and_curve() {
    let f = [[0, 128, 255]];
    assert_eq!(apply_gamma(&f, 1.0), f.to_vec());
    let g = apply_gamma(&f, 2.2);
    assert_eq!(g[0][0], 0); assert_eq!(g[0][2], 255); assert!(g[0][1] < 128 && g[0][1] > 50);
}
#[test] fn fixture_json_round_trip() { let f = fx(3, 3); assert_eq!(serde_json::from_str::<Fixture>(&serde_json::to_string(&f).unwrap()).unwrap(), f); }

#[test] fn sacn_universe_range() {
    let cid = [0u8; 16];
    assert_eq!(build_sacn(0, 0, &[1], &cid, "a", 100), Err(Error::Universe(0)));
    assert_eq!(build_sacn(64000, 0, &[1], &cid, "a", 100), Err(Error::Universe(64000)));
    assert!(build_sacn(63999, 0, &[1], &cid, "a", 100).is_ok());
    assert_eq!(build_sacn(1, 0, &[], &cid, "a", 100), Err(Error::SlotCount(0)));
    assert_eq!(build_sacn(1, 0, &[0; 513], &cid, "a", 100), Err(Error::SlotCount(513)));
}
#[test] fn artnet_range() {
    assert!(build_artnet(0, 0, &[1]).is_ok());
    assert!(build_artnet(32767, 0, &[1]).is_ok());
    assert_eq!(build_artnet(32768, 0, &[1]), Err(Error::Universe(32768)));
    assert_eq!(build_artnet(1, 0, &[]), Err(Error::SlotCount(0)));
}
#[test] fn artnet_pads_odd_length() { let p = build_artnet(1, 0, &[1, 2, 3]).unwrap(); assert_eq!(p.len(), 22); assert_eq!((p[16], p[17]), (0, 4)); assert_eq!(p[21], 0); }

fn unhex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
#[test] fn packets_match_typescript_vectors() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/vectors/sacn-artnet-vectors.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 8);
    for c in cases {
        let slots: Vec<u8> = c["slots"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u8).collect();
        let (uni, seq) = (c["universe"].as_u64().unwrap() as u32, c["sequence"].as_u64().unwrap() as u32);
        let want = unhex(c["hex"].as_str().unwrap());
        let got = if c["kind"] == "sacn" {
            let cid: [u8; 16] = unhex(c["cid"].as_str().unwrap()).try_into().unwrap();
            build_sacn(uni, seq, &slots, &cid, c["name"].as_str().unwrap(), c["priority"].as_u64().unwrap() as u8).unwrap()
        } else { build_artnet(uni, seq, &slots).unwrap() };
        assert_eq!(got, want, "{c}");
    }
}
