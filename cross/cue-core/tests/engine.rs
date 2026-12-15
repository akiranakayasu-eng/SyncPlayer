use cue_core::*;

fn pl(n: usize, len: u64) -> Playlist {
    Playlist::new((0..n).map(|i| Cue::new(&format!("c{}", i + 1), "clip", len)).collect())
}
fn eng(p: Playlist) -> Engine {
    Engine::new(p).unwrap()
}
fn starts(ev: &[Event]) -> Vec<String> {
    ev.iter().filter_map(|e| if let Event::StartCue { cue, .. } = e { Some(cue.clone()) } else { None }).collect()
}
fn stops(ev: &[Event]) -> Vec<String> {
    ev.iter().filter_map(|e| if let Event::StopCue { cue } = e { Some(cue.clone()) } else { None }).collect()
}
fn cur(e: &Engine) -> String {
    e.status().current_name.unwrap()
}

#[test]
fn play_starts_first_cue() {
    let mut e = eng(pl(2, 1000));
    let ev = e.command(Command::Play, 100);
    assert_eq!(starts(&ev), vec!["c1"]);
    assert_eq!(e.state(), EngineState::Playing);
}
#[test]
fn play_when_playing_is_noop() {
    let mut e = eng(pl(1, 1000));
    e.command(Command::Play, 0);
    assert!(e.command(Command::Play, 10).is_empty());
}
#[test]
fn pause_and_resume_keep_position() {
    let mut e = eng(pl(1, 1000));
    e.command(Command::Play, 0);
    e.tick(300);
    let ev = e.command(Command::Pause, 300);
    assert!(ev.contains(&Event::Paused));
    e.tick(900); // paused: nothing moves
    assert_eq!(e.status().position_ms, 300);
    let ev = e.command(Command::Play, 900);
    assert!(ev.contains(&Event::Resumed));
    e.tick(1000);
    assert_eq!(e.status().position_ms, 400);
}
#[test]
fn toggle_play() {
    let mut e = eng(pl(1, 1000));
    e.command(Command::TogglePlay, 0);
    assert_eq!(e.state(), EngineState::Playing);
    e.command(Command::TogglePlay, 10);
    assert_eq!(e.state(), EngineState::Paused);
    e.command(Command::TogglePlay, 20);
    assert_eq!(e.state(), EngineState::Playing);
}
#[test]
fn stop_rewinds_to_first() {
    let mut e = eng(pl(3, 1000));
    e.command(Command::Play, 0);
    e.command(Command::Next, 10);
    let ev = e.command(Command::Stop, 20);
    assert_eq!(e.state(), EngineState::Stopped);
    assert_eq!(cur(&e), "c1");
    assert!(stops(&ev).contains(&"c2".to_string()));
}
#[test]
fn next_and_previous() {
    let mut e = eng(pl(3, 1000));
    e.command(Command::Play, 0);
    let ev = e.command(Command::Next, 5);
    assert_eq!(starts(&ev), vec!["c2"]);
    assert_eq!(stops(&ev), vec!["c1"]);
    e.command(Command::Previous, 6);
    assert_eq!(cur(&e), "c1");
}
#[test]
fn previous_at_first_and_next_at_last_stay() {
    let mut e = eng(pl(2, 1000));
    e.command(Command::Play, 0);
    assert!(starts(&e.command(Command::Previous, 1)).is_empty());
    e.command(Command::Last, 2);
    assert!(starts(&e.command(Command::Next, 3)).is_empty());
    assert_eq!(cur(&e), "c2");
}
#[test]
fn first_and_last() {
    let mut e = eng(pl(4, 1000));
    e.command(Command::Play, 0);
    e.command(Command::Last, 1);
    assert_eq!(cur(&e), "c4");
    e.command(Command::First, 2);
    assert_eq!(cur(&e), "c1");
}
#[test]
fn goto_by_id_and_cue_id() {
    let mut p = pl(3, 1000);
    p.cues[2].cue_id = Some("X3".into());
    let mut e = eng(p);
    e.command(Command::Play, 0);
    e.command(Command::GotoCue("c2".into()), 1);
    assert_eq!(cur(&e), "c2");
    e.command(Command::GotoCueId("X3".into()), 2);
    assert_eq!(cur(&e), "c3");
    assert!(e.command(Command::GotoCueId("nope".into()), 3).is_empty());
}
#[test]
fn cue_advances_gaplessly_at_end() {
    let mut e = eng(pl(2, 1000));
    e.command(Command::Play, 0);
    let ev = e.tick(1250);
    assert_eq!(starts(&ev), vec!["c2"]);
    assert!(ev.contains(&Event::StartCue { cue: "c2".into(), at_ms: 1000 }));
    assert_eq!(e.status().position_ms, 250);
}
#[test]
fn stops_after_last_cue() {
    let mut e = eng(pl(2, 1000));
    e.command(Command::Play, 0);
    e.tick(2500);
    assert_eq!(e.state(), EngineState::Stopped);
    assert_eq!(cur(&e), "c1");
}
#[test]
fn loop_playlist_wraps() {
    let mut p = pl(2, 1000);
    p.loop_playlist = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(2100);
    assert_eq!(e.state(), EngineState::Playing);
    assert_eq!(starts(&ev), vec!["c2", "c1"]);
    assert_eq!(e.status().position_ms, 100);
}
#[test]
fn pause_at_start_waits_then_plays() {
    let mut p = pl(2, 1000);
    p.cues[1].pause_at_start = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(1000);
    assert!(starts(&ev).is_empty());
    assert_eq!(e.state(), EngineState::WaitingAtStart);
    let ev = e.command(Command::Play, 5000);
    assert_eq!(starts(&ev), vec!["c2"]);
    assert_eq!(e.state(), EngineState::Playing);
}
#[test]
fn pause_at_end_holds_last_frame() {
    let mut p = pl(2, 1000);
    p.cues[0].pause_at_end = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    e.tick(1500);
    assert_eq!(e.state(), EngineState::WaitingAtEnd);
    assert_eq!(cur(&e), "c1");
    assert_eq!(e.status().time_left_ms, 0);
    let ev = e.command(Command::Play, 4000);
    assert_eq!(starts(&ev), vec!["c2"]);
}
#[test]
fn cue_loop_forever() {
    let mut p = pl(2, 1000);
    p.cues[0].loop_cue = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(3500);
    assert_eq!(cur(&e), "c1");
    assert_eq!(starts(&ev).len(), 3);
}
#[test]
fn play_count_then_next() {
    let mut p = pl(2, 1000);
    p.cues[0].loop_cue = true;
    p.cues[0].play_count = Some(3);
    let mut e = eng(p);
    e.command(Command::Play, 0);
    e.tick(2999);
    assert_eq!(cur(&e), "c1");
    let ev = e.tick(3000);
    assert_eq!(starts(&ev), vec!["c2"]);
}
#[test]
fn goto_at_end() {
    let mut p = pl(3, 1000);
    p.cues[0].goto = Some("c3".into());
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(1000);
    assert_eq!(starts(&ev), vec!["c3"]);
}
#[test]
fn goto_after_play_count() {
    let mut p = pl(3, 1000);
    p.cues[0].loop_cue = true;
    p.cues[0].play_count = Some(2);
    p.cues[0].goto = Some("c3".into());
    let mut e = eng(p);
    e.command(Command::Play, 0);
    e.tick(1000);
    assert_eq!(cur(&e), "c1");
    e.tick(2000);
    assert_eq!(cur(&e), "c3");
}
#[test]
fn dissolve_crossfades_before_end() {
    let mut p = pl(2, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Dissolve, duration_ms: 200 });
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(850);
    assert!(ev.contains(&Event::CrossfadeStart { from: "c1".into(), to: "c2".into(), duration_ms: 200, at_ms: 800 }));
    assert_eq!(starts(&ev), vec!["c2"]);
    assert_eq!(cur(&e), "c1"); // both playing, c1 still the current one
    let ev = e.tick(1000);
    assert_eq!(stops(&ev), vec!["c1"]);
    assert_eq!(cur(&e), "c2");
    assert_eq!(e.status().position_ms, 200);
}
#[test]
fn dissolve_in_one_big_tick() {
    let mut p = pl(2, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Dissolve, duration_ms: 200 });
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(1100);
    assert_eq!(starts(&ev), vec!["c2"]); // started once, not twice
    assert_eq!(cur(&e), "c2");
    assert_eq!(e.status().position_ms, 100);
}
#[test]
fn cut_transition_is_immediate() {
    let mut p = pl(2, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Cut, duration_ms: 500 });
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(900);
    assert!(ev.iter().all(|x| !matches!(x, Event::CrossfadeStart { .. })));
    let ev = e.tick(1000);
    assert_eq!(starts(&ev), vec!["c2"]);
}
#[test]
fn no_dissolve_into_pause_at_start_or_with_pause_at_end() {
    let mut p = pl(3, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Dissolve, duration_ms: 200 });
    p.cues[1].pause_at_start = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(900);
    assert!(ev.iter().all(|x| !matches!(x, Event::CrossfadeStart { .. })));
    let mut p = pl(2, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Dissolve, duration_ms: 200 });
    p.cues[0].pause_at_end = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let ev = e.tick(900);
    assert!(ev.iter().all(|x| !matches!(x, Event::CrossfadeStart { .. })));
}
#[test]
fn panic_fade_out_pause() {
    let mut e = eng(pl(2, 1000));
    e.panic_action = PanicAction::FadeOutPause;
    e.command(Command::Play, 0);
    e.tick(300);
    let ev = e.command(Command::Panic, 300);
    assert!(ev.contains(&Event::Panic { action: PanicAction::FadeOutPause }));
    assert_eq!(e.state(), EngineState::Paused);
    assert_eq!(e.status().position_ms, 300);
}
#[test]
fn panic_fade_out_rewind() {
    let mut e = eng(pl(2, 1000));
    e.panic_action = PanicAction::FadeOutRewind;
    e.command(Command::Play, 0);
    e.tick(300);
    e.command(Command::Panic, 300);
    assert_eq!(e.state(), EngineState::Stopped);
    assert_eq!(e.status().position_ms, 0);
    assert_eq!(cur(&e), "c1");
}
#[test]
fn panic_fade_out_load_next() {
    let mut e = eng(pl(2, 1000));
    e.panic_action = PanicAction::FadeOutLoadNext;
    e.command(Command::Play, 0);
    e.command(Command::Panic, 100);
    assert_eq!(cur(&e), "c2");
    assert_eq!(e.state(), EngineState::WaitingAtStart);
    let ev = e.command(Command::Play, 200);
    assert_eq!(starts(&ev), vec!["c2"]);
}
#[test]
fn panic_cancels_crossfade() {
    let mut p = pl(2, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Dissolve, duration_ms: 200 });
    let mut e = eng(p);
    e.command(Command::Play, 0);
    e.tick(900);
    let ev = e.command(Command::Panic, 900);
    let s = stops(&ev);
    assert!(s.contains(&"c1".to_string()) && s.contains(&"c2".to_string()));
}
#[test]
fn set_opacity_targets() {
    let mut e = eng(pl(3, 1000));
    e.command(Command::Play, 0);
    let ev = e.command(Command::SetOpacity { target: Target::Current, value: 0.5 }, 1);
    assert_eq!(ev, vec![Event::OpacityChanged { cue: "c1".into(), value: 0.5 }]);
    e.command(Command::SetOpacity { target: Target::Next, value: 0.25 }, 2);
    assert_eq!(e.playlist.cues[1].opacity, 0.25);
    assert!(e.command(Command::SetOpacity { target: Target::Previous, value: 0.1 }, 3).is_empty());
    let ev = e.command(Command::SetOpacity { target: Target::All, value: 2.0 }, 4);
    assert_eq!(ev.len(), 3);
    assert_eq!(e.playlist.cues[2].opacity, 1.0); // clamped
    e.select(&["c3"]);
    e.command(Command::SetOpacity { target: Target::Selected, value: 0.0 }, 5);
    assert_eq!(e.playlist.cues[2].opacity, 0.0);
    e.command(Command::SetOpacity { target: Target::Index(0), value: 0.7 }, 6);
    assert_eq!(e.playlist.cues[0].opacity, 0.7);
    assert!(e.command(Command::SetOpacity { target: Target::Index(9), value: 0.7 }, 7).is_empty());
}
#[test]
fn set_loop_commands() {
    let mut e = eng(pl(2, 1000));
    e.command(Command::SetLoopCue(true), 0);
    assert!(e.playlist.cues[0].loop_cue);
    e.command(Command::SetLoopPlaylist(true), 0);
    assert!(e.playlist.loop_playlist);
}
#[test]
fn duplicate_ids_rejected() {
    let mut p = pl(2, 1000);
    p.cues[1].id = "c1".into();
    assert!(matches!(Engine::new(p), Err(PlaylistError::DuplicateId(_))));
    let mut p = pl(2, 1000);
    p.cues[0].cue_id = Some("A".into());
    p.cues[1].cue_id = Some("A".into());
    assert!(matches!(Engine::new(p), Err(PlaylistError::DuplicateCueId(_))));
    let mut p = pl(1, 1000);
    p.cues[0].cue_id = Some("TOOLONG".into());
    assert!(matches!(Engine::new(p), Err(PlaylistError::CueIdTooLong(_))));
    let mut p = pl(1, 1000);
    p.cues[0].goto = Some("zz".into());
    assert!(matches!(Engine::new(p), Err(PlaylistError::UnknownGoto { .. })));
}
#[test]
fn json_round_trip_and_defaults() {
    let mut p = pl(2, 1000);
    p.cues[0].transition = Some(Transition { kind: TransitionKind::Dissolve, duration_ms: 100 });
    p.cues[1].cue_id = Some("B".into());
    let s = serde_json::to_string(&p).unwrap();
    let back: Playlist = serde_json::from_str(&s).unwrap();
    assert_eq!(p, back);
    let min: Playlist = serde_json::from_str(r#"{"version":1,"fps":30,"cues":[{"id":"a","clip":"x","clip_duration_ms":500}]}"#).unwrap();
    assert_eq!(min.cues[0].speed, 1.0);
    assert_eq!(min.cues[0].opacity, 1.0);
}
#[test]
fn tick_is_idempotent() {
    let mut e = eng(pl(2, 1000));
    e.command(Command::Play, 0);
    assert!(!e.tick(1200).is_empty());
    assert!(e.tick(1200).is_empty());
    assert!(e.tick(1200).is_empty());
    assert_eq!(e.status().position_ms, 200);
}
#[test]
fn tick_backwards_does_nothing() {
    let mut e = eng(pl(1, 1000));
    e.command(Command::Play, 500);
    assert!(e.tick(100).is_empty());
    assert_eq!(e.status().position_ms, 0);
}
#[test]
fn durations_with_in_out_speed() {
    let mut p = pl(3, 10_000);
    p.cues[0].in_ms = 2000;
    p.cues[0].out_ms = Some(6000); // 4000 at speed 1
    p.cues[1].speed = 2.0; // 10000 / 2
    assert_eq!(p.cues[0].len_ms(), 4000);
    assert_eq!(p.cues[1].len_ms(), 5000);
    assert_eq!(p.total_duration(), 4000 + 5000 + 10_000);
    assert_eq!(p.time_at(0), 0);
    assert_eq!(p.time_at(2), 9000);
}
#[test]
fn status_reports_names_and_time_left() {
    let mut p = pl(2, 1000);
    p.cues[0].name = "Intro".into();
    p.cues[0].cue_id = Some("I1".into());
    p.cues[1].name = "Song".into();
    let mut e = eng(p);
    e.command(Command::Play, 0);
    e.tick(250);
    let s = e.status();
    assert_eq!(s.current_name.as_deref(), Some("Intro"));
    assert_eq!(s.current_cue_id.as_deref(), Some("I1"));
    assert_eq!(s.next_name.as_deref(), Some("Song"));
    assert_eq!(s.time_left_ms, 750);
}
#[test]
fn empty_playlist_is_safe() {
    let mut e = eng(Playlist::new(vec![]));
    assert!(e.command(Command::Play, 0).is_empty());
    assert!(e.tick(100).is_empty());
    assert!(e.command(Command::Next, 0).is_empty());
    assert!(e.status().current_name.is_none());
}
#[test]
fn zero_length_cues_do_not_hang() {
    let mut p = pl(2, 0);
    p.loop_playlist = true;
    let mut e = eng(p);
    e.command(Command::Play, 0);
    let _ = e.tick(1000); // must return
}
