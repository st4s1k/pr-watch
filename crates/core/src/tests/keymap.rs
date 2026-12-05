use serde_json::json;

use super::KeyMap;

fn refused(map: &serde_json::Value) -> String {
    KeyMap::parse(map)
        .expect_err("the map is refused")
        .to_string()
}

#[test]
fn a_key_on_two_actions_is_refused() {
    let why = refused(&json!({"check-now": "Cmd+R", "next-tab": "Cmd+R"}));
    assert_eq!(why, "`Cmd+R` is on check-now and next-tab.");
}

#[test]
fn a_key_without_cmd_ctrl_or_alt_is_refused() {
    for key in ["K", "Shift+K", "F5"] {
        let why = refused(&json!({"next-tab": key}));
        assert_eq!(why, "`next-tab`: a key needs Cmd, Ctrl or Alt.", "{key}");
    }
    assert!(KeyMap::parse(&json!({"next-tab": "Alt+K"})).is_ok());
    assert!(KeyMap::parse(&json!({"next-tab": "Ctrl+Shift+Tab"})).is_ok());
}

#[test]
fn no_key_may_repeat() {
    let two_without = json!({"check-now": "", "next-tab": ""});
    let kept = KeyMap::parse(&two_without).expect("no key twice is no key");
    assert_eq!(kept.to_value(), two_without);

    let three = json!({"a": "Cmd+K", "b": "Cmd+K", "c": "Cmd+K"});
    assert_eq!(refused(&three), "`Cmd+K` is on a, b and c.");
}

#[test]
fn a_map_of_the_wrong_shape_is_refused() {
    for map in [
        json!([]),
        json!({"Check Now": "Cmd+K"}),
        json!({"check-now": 5}),
        json!({"check-now": "Cmd+"}),
        json!({"check-now": "Cmd+K+"}),
        json!({"check-now": "Shift+Cmd+K"}),
        json!({"check-now": "Cmd+Cmd"}),
    ] {
        assert!(KeyMap::parse(&map).is_err(), "{map}");
    }
    let many: serde_json::Map<String, serde_json::Value> = (0..65)
        .map(|n| (format!("a{n}"), json!(format!("Cmd+K{n}"))))
        .collect();
    assert!(KeyMap::parse(&serde_json::Value::Object(many)).is_err());
}

#[test]
fn a_kept_map_gives_its_entries_back() {
    let map = KeyMap::parse(&json!({"check-now": "Cmd+K", "next-tab": ""})).unwrap();
    assert_eq!(
        map.entries().get("check-now").map(String::as_str),
        Some("Cmd+K")
    );
    assert_eq!(map.entries().get("next-tab").map(String::as_str), Some(""));
    assert_eq!(
        map.to_value(),
        json!({"check-now": "Cmd+K", "next-tab": ""})
    );
}
