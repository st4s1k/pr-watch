use std::fs;
use std::path::Path;

use serde_json::json;

use crate::config::Settings;
use crate::slackkeys::{SlackKeys, DEFAULT_INTERVAL, LEAST_INTERVAL};

#[test]
fn slack_keys_defaults_validation_and_example_config() {
    let missing = Settings::from(json!({})).slack();
    assert_eq!(
        missing,
        SlackKeys {
            on: false,
            channels: vec![],
            interval: DEFAULT_INTERVAL,
            client_id: String::new(),
        }
    );

    let full = Settings::from(json!({
        "slack": {
            "on": true,
            "channels": ["#build", " C0TEST01 ", "build", "", 7],
            "interval": 600,
            "client_id": " 1234.5678 "
        }
    }))
    .slack();
    assert_eq!(
        full,
        SlackKeys {
            on: true,
            channels: vec!["build".into(), "C0TEST01".into()],
            interval: 600,
            client_id: "1234.5678".into(),
        }
    );

    assert_eq!(
        Settings::from(json!({"slack": {"interval": 10}}))
            .slack()
            .interval,
        LEAST_INTERVAL
    );
    assert_eq!(
        Settings::from(json!({"slack": {"interval": 60}}))
            .slack()
            .interval,
        60
    );
    for bad in [json!("soon"), json!(null), json!(-5)] {
        assert_eq!(
            Settings::from(json!({"slack": {"interval": bad}}))
                .slack()
                .interval,
            DEFAULT_INTERVAL
        );
    }

    assert!(!Settings::from(json!({"slack": "yes"})).slack().on);
    assert!(!Settings::from(json!({"slack": {"on": "yes"}})).slack().on);

    let example_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config.example.json");
    let raw = fs::read_to_string(&example_path).expect("config.example.json");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
    assert_eq!(Settings::from(parsed).slack(), SlackKeys::default());
}
