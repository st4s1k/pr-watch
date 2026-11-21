// The Sources table's file, state/sources.json (src/reader/sources.rs): today's orders when it is missing or bad, what is
// written reads back, and the first start writes it and moves the old "antigravity" picks to Order.
mod common;
use common::Tools;
use prw_dev::reader::sources::{first_start, Orders, Step};
use prw_dev::session::pool::Pool;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[test]
fn a_missing_file_gives_the_defaults() {
    let t = Tools::new("src-missing");
    assert_eq!(Orders::read(&t.path().join("state")), (Orders::defaults(), None));
    assert_eq!(Orders::defaults().plan, [Step::Api, Step::claude(), Step::Subscription]);
    assert_eq!(Orders::defaults().build, [Step::Api, Step::claude(), Step::Agy("gemini-4-neon".into()), Step::Subscription]);
    assert_eq!(Orders::defaults().excluded_of("antigravity"), ["gemini-4-argon", "gemini-4-hydrogen"]);
    assert!(Orders::defaults().is_excluded("antigravity", "gemini-4-argon"));
    assert!(Orders::defaults().is_excluded("antigravity", "gemini-4-hydrogen"));
    assert!(!Orders::defaults().is_excluded("antigravity", "gemini-4-neon"));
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
    for bad in [
        r#"{"plan":["api"],"build":[],"excluded":[]}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"moon":["a"]}}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"api":"sonnet"}}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"api":["bad model"]}}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"api":[""]}}"#,
    ] {
        t.file("state/sources.json", bad);
        let (orders, why) = Orders::read(&t.path().join("state"));
        assert_eq!(orders, Orders::defaults(), "{bad}");
        assert!(why.is_some(), "expected error for {bad}");
    }
}

#[test]
fn written_orders_read_back() {
    let t = Tools::new("src-back");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let excluded = BTreeMap::from([
        ("antigravity".to_string(), vec!["gemini-4-argon".to_string()]),
        ("api".to_string(), vec!["haiku".to_string()]),
    ]);
    let own = Orders {
        plan: vec![Step::Subscription],
        build: vec![Step::claude(), Step::Agy("gemini-3.8-flash".into()), Step::Api],
        excluded,
    };
    own.write(&state).unwrap();
    let text: Value = serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap()).unwrap();
    assert_eq!(
        text,
        json!({
            "plan": ["subscription"],
            "build": ["antigravity claude", "antigravity gemini-3.8-flash", "api"],
            "excluded": {"antigravity": ["gemini-4-argon"], "api": ["haiku"]}
        })
    );
    assert_eq!(Orders::read(&state), (own, None));
    // missing excluded field uses the seed; an empty excluded object stays empty
    t.file("state/sources.json", r#"{"plan":["api"],"build":["subscription"]}"#);
    let (seeded, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert_eq!(seeded.excluded, Orders::default_excluded());
    t.file("state/sources.json", r#"{"plan":["api"],"build":["subscription"],"excluded":{}}"#);
    let (empty, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert!(empty.excluded.is_empty());
}

#[test]
fn step_pool_maps_two_quota_groups_and_none_for_argon() {
    let agy = |m: &str| Step::Agy(m.into());
    for model in ["claude", "claude-opus-5-5", "claude-sonnet-5-5", "gpt-oss-120b-medium"] {
        assert_eq!(agy(model).pool(), Some(Pool::Claude), "{model}");
    }
    for model in ["gemini-4-neon", "gemini-4-hydrogen", "gemini-3.8-flash"] {
        assert_eq!(agy(model).pool(), Some(Pool::Gemini), "{model}");
    }
    for step in [agy("gemini-4-argon"), agy("gemini-pro-orchestrator-g1-pro"), Step::Api, Step::Subscription] {
        assert_eq!(step.pool(), None, "{step:?}");
    }
    assert_eq!(Pool::ALL, [Pool::Claude, Pool::Gemini]);
    assert_eq!((Pool::Gemini.family(), Pool::Gemini.name()), ("Gemini Models", "Antigravity's Gemini models"));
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
