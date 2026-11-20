// The Sources table's file, state/sources.json (src/reader/sources.rs): today's orders when it is missing or bad, what is
// written reads back, and the first start writes it and moves the old "antigravity" picks to Order.
mod common;
use common::Tools;
use prw_dev::reader::sources::{first_start, Orders, Step};
use serde_json::{json, Value};

#[test]
fn a_missing_file_gives_the_defaults() {
    let t = Tools::new("src-missing");
    assert_eq!(Orders::read(&t.path().join("state")), (Orders::defaults(), None));
    assert_eq!(Orders::defaults().plan, [Step::Api, Step::claude(), Step::Subscription]);
}

#[test]
fn a_bad_file_gives_the_defaults_and_its_reason() {
    let t = Tools::new("src-bad");
    t.file("state/sources.json", "{nope");
    let (orders, why) = Orders::read(&t.path().join("state"));
    assert_eq!(orders, Orders::defaults());
    assert!(why.unwrap().starts_with("state/sources.json: does not parse"));
    t.file("state/sources.json", r#"{"plan":["api","banana"],"build":[]}"#);
    let why = Orders::read(&t.path().join("state")).1.unwrap();
    assert!(why.contains("plan step \"banana\" is not a step"), "{why}");
}

#[test]
fn written_orders_read_back() {
    let t = Tools::new("src-back");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let own = Orders { plan: vec![Step::Subscription], build: vec![Step::claude(), Step::Agy("gemini-3.8-flash".into()), Step::Api] };
    own.write(&state).unwrap();
    let text: Value = serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap()).unwrap();
    assert_eq!(text, json!({"plan": ["subscription"], "build": ["antigravity claude", "antigravity gemini-3.8-flash", "api"]}));
    assert_eq!(Orders::read(&state), (own, None));
}

#[test]
fn the_first_start_writes_the_defaults_and_moves_old_picks_to_order() {
    let t = Tools::new("src-first");
    t.file("state/sessions.json", &json!({
        "tools": {"source": "antigravity", "plan": {"model": "opus"}},
        "app": {"source": "api"},
        "groom": {"source": "antigravity"}, "doctor": {"source": "antigravity"}, "finder": {"source": "antigravity"},
        "docsweep": {"source": "antigravity"}, "triage": {"source": "antigravity"},
    }).to_string());
    let state = t.path().join("state");
    first_start(&state);
    let all: Value = serde_json::from_str(&std::fs::read_to_string(state.join("sessions.json")).unwrap()).unwrap();
    for key in ["tools", "groom", "doctor", "finder"] {
        assert!(all[key].get("source").is_none(), "{key}");
    }
    assert_eq!((&all["app"]["source"], &all["docsweep"]["source"], &all["triage"]["source"]), (&json!("api"), &json!("antigravity"), &json!("antigravity")));
    assert_eq!(all["tools"]["plan"]["model"], "opus"); // the rest of the row stays
    assert_eq!(Orders::read(&state), (Orders::defaults(), None));
    assert!(state.join("sources.json").exists());
    // once only: a later pick of Antigravity stays
    t.file("state/sessions.json", &json!({"tools": {"source": "antigravity"}}).to_string());
    first_start(&state);
    assert!(std::fs::read_to_string(state.join("sessions.json")).unwrap().contains("antigravity"));
}
