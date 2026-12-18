use cue_core::*;
use serde_json::json;

fn rt<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(v: T) -> serde_json::Value {
    let j = serde_json::to_value(&v).unwrap();
    let back: T = serde_json::from_value(j.clone()).unwrap();
    assert_eq!(v, back);
    j
}

#[test]
fn command_json_forms_are_pinned() {
    assert_eq!(rt(Command::Play), json!("Play"));
    assert_eq!(rt(Command::GotoCue("c2".into())), json!({"GotoCue": "c2"}));
    assert_eq!(rt(Command::SetLoopCue(true)), json!({"SetLoopCue": true}));
    assert_eq!(
        rt(Command::SetOpacity { target: Target::Current, value: 0.5 }),
        json!({"SetOpacity": {"target": "Current", "value": 0.5}})
    );
    assert_eq!(
        rt(Command::SetOpacity { target: Target::Index(2), value: 1.0 }),
        json!({"SetOpacity": {"target": {"Index": 2}, "value": 1.0}})
    );
}
#[test]
fn event_json_forms_are_pinned() {
    assert_eq!(rt(Event::Paused), json!("Paused"));
    assert_eq!(rt(Event::StartCue { cue: "c1".into(), at_ms: 1000 }), json!({"StartCue": {"cue": "c1", "at_ms": 1000}}));
    assert_eq!(rt(Event::StopCue { cue: "c1".into() }), json!({"StopCue": {"cue": "c1"}}));
    assert_eq!(
        rt(Event::CrossfadeStart { from: "a".into(), to: "b".into(), duration_ms: 200, at_ms: 800 }),
        json!({"CrossfadeStart": {"from": "a", "to": "b", "duration_ms": 200, "at_ms": 800}})
    );
    assert_eq!(rt(Event::Panic { action: PanicAction::FadeOutPause }), json!({"Panic": {"action": "FadeOutPause"}}));
    assert_eq!(rt(Event::OpacityChanged { cue: "c".into(), value: 0.25 }), json!({"OpacityChanged": {"cue": "c", "value": 0.25}}));
    assert_eq!(rt(Event::StatusChanged), json!("StatusChanged"));
}
#[test]
fn status_json_form_is_pinned() {
    let s = Status {
        current_name: Some("Intro".into()),
        current_cue_id: None,
        time_left_ms: 750,
        position_ms: 250,
        state: EngineState::Playing,
        next_name: None,
    };
    assert_eq!(
        rt(s),
        json!({"current_name": "Intro", "current_cue_id": null, "time_left_ms": 750, "position_ms": 250, "state": "Playing", "next_name": null})
    );
}
#[test]
fn engine_round_trip_through_json_commands() {
    let mut e = Engine::new(Playlist::new(vec![Cue::new("a", "x", 1000), Cue::new("b", "x", 1000)])).unwrap();
    let c: Command = serde_json::from_str("\"Play\"").unwrap();
    let ev = e.command(c, 0);
    let s = serde_json::to_string(&ev).unwrap();
    let back: Vec<Event> = serde_json::from_str(&s).unwrap();
    assert_eq!(ev, back);
}
#[test]
fn bad_command_json_is_an_error() {
    assert!(serde_json::from_str::<Command>("\"Fly\"").is_err());
    assert!(serde_json::from_str::<Command>("{\"GotoCue\":5}").is_err());
}
#[test]
fn seconds_and_milliseconds() {
    assert_eq!(ms_from_secs(1.0), 1000);
    assert_eq!(ms_from_secs(0.0004), 0);
    assert_eq!(ms_from_secs(0.0005), 1);
    assert_eq!(ms_from_secs(12.3456), 12346);
    assert_eq!(ms_from_secs(-3.0), 0);
    assert_eq!(ms_from_secs(f64::NAN), 0);
    assert_eq!(ms_from_secs(f64::INFINITY), 0);
    assert_eq!(secs_from_ms(1500), 1.5);
    assert_eq!(ms_from_secs(secs_from_ms(123_456_789)), 123_456_789);
}
#[test]
fn address_list_covers_every_route_and_reply() {
    let list = address_list();
    assert_eq!(list.iter().filter(|a| a.direction == "in").count(), 12);
    assert_eq!(list.iter().filter(|a| a.direction == "out").count(), 3);
    // every "in" address that has no placeholder must route (given a plausible argument)
    for a in list.iter().filter(|a| a.direction == "in" && !a.address.contains('{')) {
        let args = if a.address == "/cue/goto" { vec![Arg::Str("A1".into())] } else { vec![] };
        assert!(router::route(&Message::new(a.address, args)).is_ok(), "{}", a.address);
    }
    // placeholders
    for t in ["1", "current", "next", "previous", "all", "selected"] {
        assert!(router::route(&Message::new(&format!("/mitti/{}/opacity", t), vec![Arg::Float(0.5)])).is_ok());
    }
    // every "out" address is what status_messages sends
    let st = Engine::new(Playlist::new(vec![])).unwrap().status();
    let sent: Vec<String> = router::status_messages(&st).into_iter().map(|m| m.addr).collect();
    for a in list.iter().filter(|a| a.direction == "out") {
        assert!(sent.iter().any(|s| s == a.address), "{}", a.address);
    }
}
#[test]
fn address_list_serializes_and_marks_origin() {
    let list = address_list();
    let j = serde_json::to_value(&list).unwrap();
    assert!(j.as_array().unwrap().iter().all(|e| e["origin"] == "mitti" || e["origin"] == "own"));
    assert!(list.iter().any(|a| a.address == "/mitti/play" && a.origin == "mitti"));
    assert!(list.iter().filter(|a| a.address.starts_with("/cue/")).all(|a| a.origin == "own"));
}
