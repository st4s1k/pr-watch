use std::fs;

use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::apply::Apply;

#[test]
fn saving_another_setting_preserves_hand_written_slack_block() {
    let dir = fresh_dir("prw-slack-preserve");
    let state_dir = StateDir::new(dir);
    let initial = json!({
        "check_interval": 60,
        "slack": {
            "on": true,
            "channels": ["build"],
            "interval": 600
        }
    });
    fs::write(state_dir.config(), initial.to_string()).unwrap();

    let result = Apply::of(&state_dir).set("check_interval", &json!(90), "test: slack preserve");
    assert_eq!(result["ok"], json!(true), "{result}");

    let saved: Value =
        serde_json::from_str(&fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["check_interval"], json!(90));
    assert_eq!(
        saved["slack"],
        json!({"on": true, "channels": ["build"], "interval": 600})
    );
}
