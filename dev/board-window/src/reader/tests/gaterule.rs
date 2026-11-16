use super::*;

#[test]
fn every_key_gate_set_writes_has_a_field_and_comes_back() {
    let mut gate = Gate::default();
    for key in KEYS {
        let value = gate.get(key).unwrap_or_else(|| panic!("no field for {key}"));
        assert_eq!(gate.set(key, &value), Some(()), "{key}");
    }
    assert_eq!(gate, Gate::default());
    assert_eq!(gate.set("nope", &json!(1)), None);
    assert_eq!(gate.set("points", &json!("x")), None);
}
