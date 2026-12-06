use syncplayer_proto::clock::ClockSync;

fn add_sample(clock: &mut ClockSync, offset: f64, delay: f64) {
    let master_time = offset + delay;
    clock.add(0.0, master_time, master_time, 2.0 * delay);
}

#[test]
fn ready_after_eight_samples_and_cleared_by_reset() {
    let mut clock = ClockSync::new();
    for _ in 0..7 {
        add_sample(&mut clock, 5.0, 0.001);
    }
    assert_eq!(clock.count(), 7);
    assert!(!clock.ready());

    add_sample(&mut clock, 5.0, 0.001);
    assert_eq!(clock.count(), 8);
    assert!(clock.ready());

    clock.reset();
    assert_eq!(clock.count(), 0);
    assert!(!clock.ready());
}

#[test]
fn uses_the_five_shortest_round_trips() {
    let mut clock = ClockSync::new();
    for _ in 0..5 {
        add_sample(&mut clock, 9.0, 0.2);
        add_sample(&mut clock, 5.0, 0.001);
    }

    assert!((clock.offset - 5.0).abs() <= 1e-9, "offset: {}", clock.offset);
    assert!((clock.rtt - 0.002).abs() <= 1e-9, "rtt: {}", clock.rtt);
}

#[test]
fn retains_at_most_120_samples() {
    let mut clock = ClockSync::new();
    for _ in 0..130 {
        add_sample(&mut clock, 5.0, 0.001);
    }
    assert_eq!(clock.count(), 120);
}

#[test]
fn rejects_round_trips_outside_the_accepted_range() {
    let mut clock = ClockSync::new();
    clock.add(0.0, 0.0, 0.0, 0.5);
    clock.add(0.0, 0.0, 0.0, 0.6);
    clock.add(1.0, 1.0, 1.0, 0.9);
    assert_eq!(clock.count(), 0);

    clock.add(0.0, 0.0, 0.0, 0.4999);
    assert_eq!(clock.count(), 1);
}
