use std::fs;

use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Presets;

#[test]
fn a_preset_from_your_config_keeps_the_hours_in_force() {
    let rows = [
        (
            json!({"auto_review": {"hours": {"from": "09:00", "to": "17:00"}}}),
            "09:00",
            "17:00",
        ),
        (
            json!({"working_hours": {"from": "09:00", "to": "17:00"}}),
            "09:00",
            "17:00",
        ),
        (json!({"working_hours": {"on": true}}), "08:00", "19:00"),
        (
            json!({"working_hours": {"on": false, "from": "09:00", "to": "17:00"}}),
            "",
            "",
        ),
        (
            json!({"working_hours": {"on": true, "from": "09:00", "to": "17:00"}}),
            "09:00",
            "17:00",
        ),
    ];
    let state_dir = StateDir::new(fresh_dir("prw-presets-hours"));
    let mut wrong = Vec::new();
    for (config, from, to) in rows {
        let config = config.to_string();
        fs::write(state_dir.config(), &config).unwrap();
        let form = Presets::of(&state_dir).open("config", "").unwrap();
        if (form.hours_from.as_str(), form.hours_to.as_str()) != (from, to) {
            wrong.push(format!(
                "{config}: \"{}\" to \"{}\", not \"{from}\" to \"{to}\"",
                form.hours_from, form.hours_to
            ));
        }
        assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), config);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
