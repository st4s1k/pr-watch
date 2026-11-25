// The Sources table's file, state/sources.json (src/reader/sources.rs): today's orders when it is missing or bad, what is
// written reads back, and the first start writes it and moves the old "antigravity" picks to Order.
mod common;
use common::Tools;
use prw_dev::reader::sources::{first_start, EqualRow, EqualSide, Orders, Step};
use prw_dev::session::pool::Pool;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[test]
fn a_missing_file_gives_the_defaults() {
    let t = Tools::new("src-missing");
    assert_eq!(
        Orders::read(&t.path().join("state")),
        (Orders::defaults(), None)
    );
    assert_eq!(Orders::defaults().plan, [Step::Api, Step::Subscription]);
    assert_eq!(
        Orders::defaults().build,
        [
            Step::Api,
            Step::Agy("gemini-4-neon".into()),
            Step::Subscription
        ]
    );
    assert_eq!(
        Orders::defaults().excluded_of("antigravity"),
        ["gemini-4-hydrogen"]
    );
    assert!(!Orders::defaults().is_excluded("antigravity", "gemini-4-argon"));
    assert!(Orders::defaults().is_excluded("antigravity", "gemini-4-hydrogen"));
    assert!(!Orders::defaults().is_excluded("antigravity", "gemini-4-neon"));
    assert_eq!(Orders::defaults().equal.len(), 10);
    assert_eq!(Orders::defaults().equal, Orders::default_equal());
    let defaults = Orders::defaults();
    let pairs: Vec<(&str, &str, &str, &str)> = defaults
        .equal
        .iter()
        .map(|r| {
            (
                r.from.model.as_str(),
                r.from.effort.as_str(),
                r.to.model.as_str(),
                r.to.effort.as_str(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            ("sonnet", "low", "gemini-4-neon", "low"),
            ("sonnet", "medium", "gemini-4-neon", "low"),
            ("sonnet", "high", "gemini-4-neon", "low"),
            ("sonnet", "xhigh", "gemini-4-neon", "medium"),
            ("sonnet", "max", "gemini-4-neon", "medium"),
            ("opus", "medium", "gemini-4-neon", "medium"),
            ("opus", "high", "gemini-4-neon", "medium"),
            ("opus", "xhigh", "gemini-4-neon", "high"),
            ("opus", "max", "gemini-4-neon", "high"),
            ("fable", "high", "gemini-4-neon", "xhigh"),
        ]
    );
}

#[test]
fn a_bad_file_gives_the_defaults_and_its_reason() {
    let t = Tools::new("src-bad");
    t.file("state/sources.json", "{nope");
    let (orders, why) = Orders::read(&t.path().join("state"));
    assert_eq!(orders, Orders::defaults());
    assert!(why
        .unwrap()
        .starts_with("state/sources.json: does not parse"));
    t.file(
        "state/sources.json",
        r#"{"plan":["api","banana"],"build":[]}"#,
    );
    let why = Orders::read(&t.path().join("state")).1.unwrap();
    assert!(why.contains("plan step \"banana\" is not a step"), "{why}");
    for bad in [
        r#"{"plan":["api"],"build":[],"excluded":[]}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"moon":["a"]}}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"api":"sonnet"}}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"api":["bad model"]}}"#,
        r#"{"plan":["api"],"build":[],"excluded":{"api":[""]}}"#,
        r#"{"plan":["api"],"build":[],"equal":{}}"#,
        r#"{"plan":["api"],"build":[],"equal":["bad"]}"#,
        r#"{"plan":["api"],"build":[],"equal":[{"from":{"model":"sonnet","effort":"high"}}]}"#,
        r#"{"plan":["api"],"build":[],"equal":[{"from":{"model":"","effort":"high"},"to":{"model":"gemini-4-neon","effort":"low"}}]}"#,
        r#"{"plan":["api"],"build":[],"equal":[{"from":{"model":"sonnet","effort":"bad effort"},"to":{"model":"gemini-4-neon","effort":"low"}}]}"#,
        r#"{"plan":["api"],"build":[],"equal":[{"from":{"model":"sonnet","effort":"high"},"to":{"model":"bad model","effort":"low"}}]}"#,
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
        (
            "antigravity".to_string(),
            vec!["gemini-4-argon".to_string()],
        ),
        ("api".to_string(), vec!["haiku".to_string()]),
    ]);
    let equal = vec![EqualRow {
        from: EqualSide::new("sonnet", "high"),
        to: EqualSide::new("gemini-4-neon", "low"),
    }];
    let own = Orders {
        plan: vec![Step::Subscription],
        build: vec![
            Step::Agy("gemini-4-neon".into()),
            Step::Agy("gemini-3.8-flash".into()),
            Step::Api,
        ],
        excluded,
        equal,
    };
    own.write(&state).unwrap();
    let text: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert_eq!(
        text,
        json!({
            "plan": ["subscription"],
            "build": ["antigravity gemini-4-neon", "antigravity gemini-3.8-flash", "api"],
            "excluded": {"antigravity": ["gemini-4-argon"], "api": ["haiku"]},
            "equal": [{"from": {"model": "sonnet", "effort": "high"}, "to": {"model": "gemini-4-neon", "effort": "low"}}]
        })
    );
    assert_eq!(Orders::read(&state), (own, None));
    // missing excluded and equal fields use the seeds; empty ones stay empty
    t.file(
        "state/sources.json",
        r#"{"plan":["api"],"build":["subscription"]}"#,
    );
    let (seeded, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert_eq!(seeded.excluded, Orders::default_excluded());
    assert_eq!(seeded.equal, Orders::default_equal());
    t.file(
        "state/sources.json",
        r#"{"plan":["api"],"build":["subscription"],"excluded":{},"equal":[]}"#,
    );
    let (empty, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert!(empty.excluded.is_empty());
    assert!(empty.equal.is_empty());
}

#[test]
fn step_pool_maps_the_gemini_quota_groups_and_none_for_the_rest() {
    let agy = |m: &str| Step::Agy(m.into());
    for model in ["gemini-4-neon", "gemini-4-hydrogen", "gemini-3.8-flash"] {
        assert_eq!(agy(model).pool(), Some(Pool::Gemini), "{model}");
    }
    assert_eq!(agy("gemini-4-argon").pool(), Some(Pool::Argon));
    for step in [
        agy("gemini-pro-orchestrator-g1-pro"),
        agy("claude"),
        agy("claude-opus-5-5"),
        agy("gpt-oss-120b-medium"),
        Step::Api,
        Step::Subscription,
    ] {
        assert_eq!(step.pool(), None, "{step:?}");
    }
    assert_eq!(Pool::ALL, [Pool::Claude, Pool::Gemini, Pool::Argon]);
    assert_eq!(
        (Pool::Gemini.family(), Pool::Gemini.name()),
        ("Gemini Models", "Antigravity's Gemini models")
    );
    assert_eq!(
        (Pool::Argon.family(), Pool::Argon.name()),
        ("Gemini 4 Argon", "Antigravity's Gemini 4 Argon")
    );
}

#[test]
fn an_old_file_keeps_its_steps_but_the_claude_and_orchestrator_ones_are_unlisted() {
    let t = Tools::new("src-old");
    let state = t.path().join("state");
    t.file("state/sources.json", r#"{"plan":["api","antigravity claude","subscription"],"build":["antigravity claude-opus-5-5","antigravity gemini-pro-orchestrator-g1-pro","antigravity gpt-oss-120b-medium","antigravity gemini-4-neon","subscription"]}"#);
    let (orders, why) = Orders::read(&state);
    assert_eq!(why, None);
    let agy = |m: &str| Step::Agy(m.into());
    assert_eq!(orders.plan, [Step::Api, agy("claude"), Step::Subscription]);
    let read = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":[]}]}"#,
    ));
    let fallback = prw_dev::reader::agy::AgyCatalog::fallback("test");
    for cat in [&read, &fallback] {
        let listed: Vec<&Step> = orders
            .plan
            .iter()
            .chain(&orders.build)
            .filter(|step| step.listed(cat))
            .collect();
        assert_eq!(
            listed,
            [
                &Step::Api,
                &Step::Subscription,
                &agy("gemini-4-neon"),
                &Step::Subscription
            ]
        );
    }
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
    let all: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sessions.json")).unwrap())
            .unwrap();
    for key in ["tools", "groom", "doctor", "finder"] {
        assert!(all[key].get("source").is_none(), "{key}");
    }
    assert_eq!(
        (
            &all["app"]["source"],
            &all["docsweep"]["source"],
            &all["triage"]["source"]
        ),
        (&json!("api"), &json!("antigravity"), &json!("antigravity"))
    );
    assert_eq!(all["tools"]["plan"]["model"], "opus"); // the rest of the row stays
    assert_eq!(Orders::read(&state), (Orders::defaults(), None));
    assert!(state.join("sources.json").exists());
    // once only: a later pick of Antigravity stays
    t.file(
        "state/sessions.json",
        &json!({"tools": {"source": "antigravity"}}).to_string(),
    );
    first_start(&state);
    assert!(std::fs::read_to_string(state.join("sessions.json"))
        .unwrap()
        .contains("antigravity"));
}

#[test]
fn a_new_level_takes_a_pair_no_row_names() {
    let mut o = Orders::defaults();
    assert_eq!(o.free_level(), EqualSide::new("opus", "low")); // sonnet's five are taken
    o.equal.push(EqualRow {
        from: EqualSide::new("claude-opus-5-5", "low"),
        to: EqualSide::new("gemini-4-neon", "low"),
    });
    assert_eq!(o.free_level(), EqualSide::new("fable", "low")); // a full id names its family
    o.equal.clear();
    assert_eq!(o.free_level(), EqualSide::new("sonnet", "low"));
}
