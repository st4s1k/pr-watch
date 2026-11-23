use super::SectionView;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};
use std::fs;

/// A state folder of its own holding this config.json.
fn answer(name: &str, config: &Value) -> Value {
    let folder =
        std::env::temp_dir().join(format!("prw-sectionview-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    SectionView::of(&state_dir).answer()
}

/// The setting `name` of `section`.
fn setting(all: &Value, section: &str, name: &str) -> Value {
    all["sections"][section]
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .find(|s| s["name"] == json!(name))
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn a_text_shows_what_is_saved_and_its_default_as_the_hint() {
    let all = answer("text", &json!({"me": "me"}));
    let title = &setting(&all, "general", "Title")["parts"][0];
    assert_eq!(title["kind"], json!("text"));
    assert_eq!(
        (title["value"].clone(), title["default"].clone()),
        (json!(""), json!("PR watch"))
    );
    let all = answer("text-saved", &json!({"title": "Our PRs"}));
    assert_eq!(
        setting(&all, "general", "Title")["parts"][0]["value"],
        json!("Our PRs")
    );
}

#[test]
fn a_switch_not_set_takes_its_default_and_one_set_shows_that() {
    let all = answer("switch", &json!({"auto_rebase": {"on": true}}));
    let on = |name: &str| setting(&all, "automation", name)["parts"][0]["value"].clone();
    assert_eq!(on("Auto-rebase"), json!("true"));
    assert_eq!(on("Auto-fix"), json!("true"), "its default is on");
    assert_eq!(on("Auto-merge"), json!("false"), "its default is off");
}

#[test]
fn an_interval_lists_its_presets_and_a_saved_value_no_preset_has() {
    let all = answer("time", &json!({"check_interval": 7200}));
    let part = &setting(&all, "checking", "Check PRs every")["parts"][0];
    assert_eq!(part["kind"], json!("time"));
    assert_eq!(part["value"], json!("7200"));
    assert_eq!(part["choices"][0], json!(["0", "Manual"]));
    assert_eq!(
        part["choices"].as_array().unwrap().last().unwrap(),
        &json!(["7200", "2 h"])
    );
    let all = answer("time-default", &json!({}));
    let part = &setting(&all, "checking", "Check PRs every")["parts"][0];
    assert_eq!(part["value"], json!("60"), "left out, it is its default");
    assert_eq!(part["choices"].as_array().unwrap().len(), 6);
}

#[test]
fn a_pick_not_set_shows_its_default_and_a_model_row_starts_with_default() {
    let all = answer("pick", &json!({}));
    let level = &setting(&all, "reviews", "What a review may do")["parts"][0];
    assert_eq!(level["value"], json!("comments"));
    let model = &setting(&all, "reviews", "Full review of others' PRs")["parts"];
    assert_eq!(model[0]["key"], json!("auto_review.models.full.model"));
    assert_eq!(model[0]["value"], json!("default"));
    assert_eq!(model[1]["key"], json!("auto_review.models.full.effort"));
    assert_eq!(model[1]["choices"][1], json!(["low", "Low"]));
}

#[test]
fn the_models_stand_in_the_advanced_fold_of_reviews() {
    let all = answer("advanced", &json!({}));
    let model = setting(&all, "reviews", "Full review of others' PRs");
    assert_eq!(model["advanced"], json!(true));
    assert_eq!(model["group"], json!("Model per kind of session"));
    assert_eq!(
        setting(&all, "reviews", "What a review may do")["advanced"],
        json!(false)
    );
}

#[test]
fn working_hours_are_live_only_while_their_switch_is_on() {
    let off = answer("hours-off", &json!({}));
    let parts = &setting(&off, "checking", "Working hours")["parts"];
    assert_eq!(parts[0]["value"], json!("false"));
    assert_eq!(
        (parts[1]["live"].clone(), parts[2]["live"].clone()),
        (json!(false), json!(false))
    );
    assert_eq!(parts[1]["kind"], json!("clock"));
    let on = answer(
        "hours-on",
        &json!({"working_hours": {"on": true, "from": "09:30"}}),
    );
    let parts = &setting(&on, "checking", "Working hours")["parts"];
    assert_eq!(parts[1]["live"], json!(true));
    assert_eq!(parts[1]["value"], json!("09:30"));
}

#[test]
fn the_tools_of_the_page_and_the_sections_with_a_screen_of_their_own_are_left_out() {
    let all = answer("left-out", &json!({}));
    let sections: Vec<&String> = all["sections"].as_object().unwrap().keys().collect();
    for gone in ["github", "jira", "usage", "claude", "phone", "repos"] {
        assert!(!sections.iter().any(|s| *s == gone), "{gone}: {sections:?}");
    }
    assert_eq!(setting(&all, "tickets", "Jira moves"), Value::Null);
    assert_eq!(setting(&all, "general", "Theme"), Value::Null);
    assert_ne!(setting(&all, "general", "Title"), Value::Null);
}

#[test]
fn the_ticket_switches_wait_for_jira() {
    let all = answer("jira-out", &json!({}));
    assert_eq!(setting(&all, "automation", "Plan by itself"), Value::Null);
    assert_ne!(setting(&all, "automation", "Private review"), Value::Null);
}
