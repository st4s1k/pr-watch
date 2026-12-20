use super::Preset;
use serde_json::json;

#[test]
fn interval_text_zero_is_manual() {
    assert_eq!(Preset::interval_text(&json!(0)), "Manual");
}
