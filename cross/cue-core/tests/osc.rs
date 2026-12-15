use cue_core::osc::{decode, decode_packet, encode};
use cue_core::router::{hms, route, status_messages};
use cue_core::*;

fn m(addr: &str, args: Vec<Arg>) -> Message {
    Message::new(addr, args)
}

// ---- codec
#[test]
fn round_trip_each_type() {
    for a in [Arg::Int(-5), Arg::Float(0.25), Arg::Str("héllo".into()), Arg::Blob(vec![1, 2, 3]), Arg::True, Arg::False, Arg::Nil] {
        let msg = m("/a/b", vec![a]);
        assert_eq!(decode(&encode(&msg)).unwrap(), msg);
    }
}
#[test]
fn round_trip_mixed() {
    let msg = m("/x", vec![Arg::Int(1), Arg::Str("s".into()), Arg::Float(2.5), Arg::Blob(vec![9; 5]), Arg::True]);
    assert_eq!(decode(&encode(&msg)).unwrap(), msg);
}
#[test]
fn no_args_message() {
    let msg = m("/mitti/play", vec![]);
    let b = encode(&msg);
    assert_eq!(b.len() % 4, 0);
    assert_eq!(decode(&b).unwrap(), msg);
}
#[test]
fn padding_boundaries() {
    for n in 0..9 {
        let s: String = "a".repeat(n);
        let msg = m("/p", vec![Arg::Str(s)]);
        let b = encode(&msg);
        assert_eq!(b.len() % 4, 0, "len {}", n);
        assert_eq!(decode(&b).unwrap(), msg);
        let msg = m("/p", vec![Arg::Blob(vec![7; n])]);
        let b = encode(&msg);
        assert_eq!(b.len() % 4, 0);
        assert_eq!(decode(&b).unwrap(), msg);
    }
}
#[test]
fn known_bytes() {
    // "/a" ",i" 1  -> 2f 61 00 00 | 2c 69 00 00 | 00 00 00 01
    let b = [0x2f, 0x61, 0, 0, 0x2c, 0x69, 0, 0, 0, 0, 0, 1];
    assert_eq!(decode(&b).unwrap(), m("/a", vec![Arg::Int(1)]));
    assert_eq!(encode(&m("/a", vec![Arg::Int(1)])), b.to_vec());
}
#[test]
fn bundle_reads_inner_messages_in_order() {
    let a = encode(&m("/one", vec![Arg::Int(1)]));
    let b = encode(&m("/two", vec![]));
    let mut bun = b"#bundle\0".to_vec();
    bun.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    for el in [&a, &b] {
        bun.extend_from_slice(&(el.len() as i32).to_be_bytes());
        bun.extend_from_slice(el);
    }
    let got = decode_packet(&bun).unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].addr, "/one");
    assert_eq!(got[1].addr, "/two");
    assert_eq!(decode(&bun), Err(OscError::NotAMessage));
}
#[test]
fn decode_packet_takes_plain_message() {
    let got = decode_packet(&encode(&m("/q", vec![]))).unwrap();
    assert_eq!(got.len(), 1);
}
#[test]
fn bad_truncated_string() {
    assert_eq!(decode(b"/abc"), Err(OscError::Truncated));
    assert!(decode(b"").is_err());
}
#[test]
fn bad_missing_type_tags() {
    assert_eq!(decode(&[0x2f, 0x61, 0, 0]), Err(OscError::MissingTypeTags));
    assert_eq!(decode(&[0x2f, 0x61, 0, 0, 0x69, 0, 0, 0]), Err(OscError::MissingTypeTags));
}
#[test]
fn bad_address() {
    assert_eq!(decode(&[0x61, 0, 0, 0, 0x2c, 0, 0, 0]), Err(OscError::BadAddress));
}
#[test]
fn bad_args_truncated() {
    // says one int but has no data
    let b = [0x2f, 0x61, 0, 0, 0x2c, 0x69, 0, 0];
    assert_eq!(decode(&b), Err(OscError::Truncated));
}
#[test]
fn bad_blob_length() {
    let mut b = vec![0x2f, 0x61, 0, 0, 0x2c, 0x62, 0, 0];
    b.extend_from_slice(&(-1i32).to_be_bytes());
    assert_eq!(decode(&b), Err(OscError::BadLength));
    let mut b = vec![0x2f, 0x61, 0, 0, 0x2c, 0x62, 0, 0];
    b.extend_from_slice(&i32::MAX.to_be_bytes());
    assert_eq!(decode(&b), Err(OscError::Truncated));
}
#[test]
fn bad_unknown_type() {
    let b = [0x2f, 0x61, 0, 0, 0x2c, 0x7a, 0, 0];
    assert_eq!(decode(&b), Err(OscError::UnknownType('z')));
}
#[test]
fn bad_bundle_element_length() {
    let mut bun = b"#bundle\0".to_vec();
    bun.extend_from_slice(&[0; 8]);
    bun.extend_from_slice(&1000i32.to_be_bytes());
    assert_eq!(decode_packet(&bun), Err(OscError::Truncated));
    let mut bun = b"#bundle\0".to_vec();
    bun.extend_from_slice(&[0; 8]);
    bun.extend_from_slice(&(-4i32).to_be_bytes());
    assert_eq!(decode_packet(&bun), Err(OscError::BadLength));
    assert_eq!(decode_packet(b"#bundle\0"), Err(OscError::Truncated));
}
#[test]
fn never_panics_on_any_prefix() {
    let full = encode(&m("/mitti/1/opacity", vec![Arg::Float(0.5), Arg::Str("x".into()), Arg::Blob(vec![1; 7])]));
    for n in 0..full.len() {
        let _ = decode(&full[..n]);
        let _ = decode_packet(&full[..n]);
    }
}
#[test]
fn bad_utf8_string() {
    let b = [0x2f, 0xff, 0, 0];
    assert_eq!(decode(&b), Err(OscError::BadString));
}

// ---- router
#[test]
fn route_play_and_toggle() {
    assert_eq!(route(&m("/mitti/play", vec![])), Ok(Command::Play));
    assert_eq!(route(&m("/mitti/play", vec![Arg::Int(1)])), Ok(Command::Play));
    assert_eq!(route(&m("/mitti/togglePlay", vec![Arg::Int(1)])), Ok(Command::TogglePlay));
    assert_eq!(route(&m("/mitti/togglePlay", vec![Arg::Float(1.0)])), Ok(Command::TogglePlay));
}
#[test]
fn route_release_value_is_ignored() {
    assert_eq!(route(&m("/mitti/togglePlay", vec![Arg::Int(0)])), Err(RouteError::Ignored));
}
#[test]
fn route_trigger_with_text_arg_is_bad() {
    assert_eq!(route(&m("/mitti/play", vec![Arg::Str("x".into())])), Err(RouteError::BadArgs));
}
#[test]
fn route_opacity_targets() {
    let t = |a: &str| route(&m(a, vec![Arg::Float(0.5)]));
    assert_eq!(t("/mitti/current/opacity"), Ok(Command::SetOpacity { target: Target::Current, value: 0.5 }));
    assert_eq!(t("/mitti/next/opacity"), Ok(Command::SetOpacity { target: Target::Next, value: 0.5 }));
    assert_eq!(t("/mitti/previous/opacity"), Ok(Command::SetOpacity { target: Target::Previous, value: 0.5 }));
    assert_eq!(t("/mitti/all/opacity"), Ok(Command::SetOpacity { target: Target::All, value: 0.5 }));
    assert_eq!(t("/mitti/selected/opacity"), Ok(Command::SetOpacity { target: Target::Selected, value: 0.5 }));
    // cue numbers count from 1
    assert_eq!(t("/mitti/1/opacity"), Ok(Command::SetOpacity { target: Target::Index(0), value: 0.5 }));
    assert_eq!(t("/mitti/12/opacity"), Ok(Command::SetOpacity { target: Target::Index(11), value: 0.5 }));
    assert_eq!(t("/mitti/0/opacity"), Err(RouteError::Unknown));
}
#[test]
fn route_opacity_clamps_and_accepts_int() {
    assert_eq!(route(&m("/mitti/1/opacity", vec![Arg::Float(3.0)])), Ok(Command::SetOpacity { target: Target::Index(0), value: 1.0 }));
    assert_eq!(route(&m("/mitti/1/opacity", vec![Arg::Int(0)])), Ok(Command::SetOpacity { target: Target::Index(0), value: 0.0 }));
}
#[test]
fn route_opacity_needs_a_number() {
    assert_eq!(route(&m("/mitti/1/opacity", vec![])), Err(RouteError::BadArgs));
    assert_eq!(route(&m("/mitti/1/opacity", vec![Arg::Str("a".into())])), Err(RouteError::BadArgs));
}
#[test]
fn route_own_names() {
    for (a, c) in [
        ("/cue/pause", Command::Pause),
        ("/cue/stop", Command::Stop),
        ("/cue/next", Command::Next),
        ("/cue/previous", Command::Previous),
        ("/cue/first", Command::First),
        ("/cue/last", Command::Last),
        ("/cue/panic", Command::Panic),
    ] {
        assert_eq!(route(&m(a, vec![])), Ok(c));
    }
}
#[test]
fn route_goto() {
    assert_eq!(route(&m("/cue/goto", vec![Arg::Str("A1".into())])), Ok(Command::GotoCueId("A1".into())));
    assert_eq!(route(&m("/cue/goto", vec![])), Err(RouteError::BadArgs));
    assert_eq!(route(&m("/cue/goto", vec![Arg::Int(3)])), Err(RouteError::BadArgs));
    assert_eq!(route(&m("/cue/goto", vec![Arg::Str(String::new())])), Err(RouteError::BadArgs));
}
#[test]
fn route_unknown_addresses() {
    for a in ["/", "/mitti", "/mitti/unknownThing", "/other/play", "/mitti/current/volume", "/mitti/play/extra", "/cue"] {
        assert_eq!(route(&m(a, vec![])), Err(RouteError::Unknown), "{}", a);
    }
}
#[test]
fn hms_formats() {
    assert_eq!(hms(0), "00:00:00");
    assert_eq!(hms(999), "00:00:00");
    assert_eq!(hms(61_000), "00:01:01");
    assert_eq!(hms(3_725_000), "01:02:05");
}
#[test]
fn replies_reflect_status() {
    let mut p = Playlist::new(vec![Cue::new("a", "x", 5000)]);
    p.cues[0].name = "Intro".into();
    let mut e = Engine::new(p).unwrap();
    e.command(Command::Play, 0);
    e.tick(1500);
    let r = status_messages(&e.status());
    assert_eq!(r[0], m("/mitti/currentCueName", vec![Arg::Str("Intro".into())]));
    assert_eq!(r[1], m("/mitti/cueTimeLeft", vec![Arg::Str("00:00:03".into())]));
    assert_eq!(r[2], m("/cue/state", vec![Arg::Str("playing".into())]));
}
#[test]
fn replies_when_nothing_loaded() {
    let e = Engine::new(Playlist::new(vec![])).unwrap();
    let r = status_messages(&e.status());
    assert_eq!(r[0].args, vec![Arg::Str(String::new())]);
    assert_eq!(r[1].args, vec![Arg::Str("00:00:00".into())]);
}
#[test]
fn end_to_end_osc_bytes_drive_engine() {
    let mut e = Engine::new(Playlist::new(vec![Cue::new("a", "x", 1000), Cue::new("b", "x", 1000)])).unwrap();
    let msg = decode(&encode(&m("/mitti/play", vec![]))).unwrap();
    e.command(route(&msg).unwrap(), 0);
    assert_eq!(e.state(), EngineState::Playing);
    let msg = decode(&encode(&m("/cue/next", vec![]))).unwrap();
    e.command(route(&msg).unwrap(), 10);
    assert_eq!(e.status().current_name.as_deref(), Some("b"));
}
