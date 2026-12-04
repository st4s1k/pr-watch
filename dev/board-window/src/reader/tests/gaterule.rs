use super::*;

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
    let u = crate::reader::usage::Usage::default();
    let tz = jiff::tz::TimeZone::UTC;
    let keys = |mode| -> Vec<&str> {
        crate::gatebox::specs(mode, &u, &tz)
            .iter()
            .map(|s| s.key)
            .collect()
    };
    assert_eq!(keys(Mode::Whole), Vec::<&str>::new());
    assert_eq!(keys(Mode::Workdays), ["keep_day"]);
    assert_eq!(
        keys(Mode::Calendar),
        ["points", "gap", "pause_start", "corner"]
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
