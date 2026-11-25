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
fn rate_now_is_read_set_and_only_a_rate_mode_starts_from_now() {
    let mut g = Gate::read(Some(&json!({"mode": "rate", "rate_now": 1})));
    assert!(g.from_now());
    assert_eq!(g.get("rate_now"), Some(json!(1.0)));
    g.set("rate_now", &json!(0));
    assert!(!g.from_now(), "from Monday again");
    g.set("rate_now", &json!(1));
    g.mode = Mode::Budget;
    assert!(!g.from_now(), "the other modes never");
}
