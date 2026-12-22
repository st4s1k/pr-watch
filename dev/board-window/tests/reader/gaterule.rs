use prw_dev::reader::gaterule::{Gate, Mode, KEYS, MODES};
use serde_json::json;

#[test]
fn every_key_gate_set_writes_has_a_field_and_comes_back() {
    let mut gate = Gate::default();
    for key in KEYS {
        let value = gate
            .get(key)
            .unwrap_or_else(|| panic!("no field for {key}"));
        assert_eq!(gate.set(key, &value), Some(()), "{key}");
    }
    assert_eq!(gate, Gate::default());
    assert_eq!(gate.set("nope", &json!(1)), None);
    assert_eq!(gate.set("points", &json!("x")), None);
}

#[test]
fn each_old_mode_word_reads_as_its_new_mode_with_its_number() {
    let share = Gate::read(Some(&json!({"mode": "share", "keep_day": 12})));
    assert_eq!((share.mode, share.keep_day), (Mode::Workdays, 12.0));
    assert!(share.bad.is_empty(), "{:?}", share.bad);
    for word in ["line", "budget", "rate", "auto", "auto-daily"] {
        let gate = Gate::read(Some(&json!({"mode": word, "points": 7})));
        assert_eq!((gate.mode, gate.points), (Mode::Calendar, 7.0), "{word}");
        assert!(gate.bad.is_empty(), "{word}: {:?}", gate.bad);
    }
}

#[test]
fn a_file_with_no_points_reads_0() {
    assert_eq!(Gate::read(Some(&json!({"mode": "calendar"}))).points, 0.0);
}

#[test]
fn the_gate_offers_only_three_modes() {
    assert_eq!(MODES, [Mode::Whole, Mode::Workdays, Mode::Calendar]);
    let u = prw_dev::reader::usage::Usage::default();
    let tz = jiff::tz::TimeZone::UTC;
    let keys = |mode| -> Vec<&str> {
        prw_dev::gatebox::specs(mode, &u, &tz)
            .iter()
            .map(|s| s.key)
            .collect()
    };
    assert_eq!(keys(Mode::Whole), Vec::<&str>::new());
    assert_eq!(keys(Mode::Workdays), ["keep_day"]);
    assert_eq!(
        keys(Mode::Calendar),
        ["points", "spend", "gap", "pause_start", "corner"]
    );
}

#[test]
fn follow_line_reads_false_by_default_and_true_when_saved() {
    assert!(!Gate::read(Some(&json!({"mode": "calendar"}))).follow_line);
    assert!(Gate::read(Some(&json!({"follow_line": true}))).follow_line);
    let bad = Gate::read(Some(&json!({"follow_line": "yes"})));
    assert!(!bad.follow_line && bad.bad.contains_key("follow_line"));
    let mut gate = Gate::default();
    assert_eq!(gate.set("follow_line", &json!("yes")), None);
    assert_eq!(gate.set("follow_line", &json!(true)), Some(()));
    assert_eq!(gate.get("follow_line"), Some(json!(true)));
}

#[test]
fn spend_keys_round_trip_and_reject_bad_values() {
    let raw = json!({
        "mode": "calendar",
        "spend": 4,
        "spend_until": "tools",
        "spend_at": 1700000000000_i64,
        "spend_end": 1700003600000_i64
    });
    let mut gate = Gate::read(Some(&raw));
    assert!(gate.bad.is_empty(), "{:?}", gate.bad);
    assert_eq!(gate.spend, 4.0);
    assert_eq!(gate.spend_until, "tools");
    assert_eq!(gate.spend_at, Some(1700000000000));
    assert_eq!(gate.spend_end, Some(1700003600000));
    assert_eq!(gate.get("spend"), Some(json!(4.0)));
    assert_eq!(gate.get("spend_until"), Some(json!("tools")));
    assert_eq!(gate.get("spend_at"), Some(json!(1700000000000_i64)));
    assert_eq!(gate.get("spend_end"), Some(json!(1700003600000_i64)));
    assert_eq!(gate.set("spend", &json!(80)), Some(()));
    assert_eq!(gate.spend, 50.0);
    assert_eq!(gate.set("spend_until", &json!("nope")), None);
    assert_eq!(gate.set("spend_at", &json!("soon")), None);
    let bad = Gate::read(Some(&json!({"spend_until": "nope", "spend_at": "soon"})));
    assert!(bad.bad.contains_key("spend_until"));
    assert!(bad.bad.contains_key("spend_at"));
}

#[test]
fn spend_now_holds_then_slopes_over_twelve_hours() {
    let hour = 3600 * 1000_i64;
    let end = 100 * hour;
    let mut g = Gate {
        spend: 4.0,
        spend_until: "tools".into(),
        ..Gate::default()
    };
    assert_eq!(prw_dev::spend::spend_now(&g, end), 4.0);
    g.spend_end = Some(end);
    assert_eq!(prw_dev::spend::spend_now(&g, end), 4.0);
    assert!((prw_dev::spend::spend_now(&g, end + 6 * hour) - 2.0).abs() < 1e-9);
    assert_eq!(prw_dev::spend::spend_now(&g, end + 12 * hour), 0.0);
    assert_eq!(prw_dev::spend::spend_now(&g, end + 13 * hour), 0.0);

    let timed = Gate {
        spend: 4.0,
        spend_until: "time".into(),
        spend_at: Some(end),
        ..Gate::default()
    };
    assert_eq!(prw_dev::spend::spend_now(&timed, end - hour), 4.0);
    assert_eq!(prw_dev::spend::spend_now(&timed, end), 4.0);
    assert!((prw_dev::spend::spend_now(&timed, end + 6 * hour) - 2.0).abs() < 1e-9);
    assert_eq!(prw_dev::spend::spend_now(&timed, end + 12 * hour), 0.0);
    assert_eq!(prw_dev::spend::spend_now(&timed, end + 13 * hour), 0.0);
}
