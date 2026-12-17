use crate::common;
use common::Tools;
use prw_dev::reader::sources::{
    default_equal, first_start, through_equal, Orders, Pool, Step, Way,
};
use prw_dev::session::masters::Masters;
use serde_json::{json, Value};

const SIX: [&str; 6] = [
    "antigravity-claude-subscription",
    "antigravity-gemini-subscription",
    "subscription",
    "api",
    "antigravity-claude-api",
    "antigravity-gemini-api",
];

fn six() -> Vec<Step> {
    vec![
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Agy(Pool::Gemini, Way::Subscription),
        Step::Subscription,
        Step::Api,
        Step::Agy(Pool::Claude, Way::Api),
        Step::Agy(Pool::Gemini, Way::Api),
    ]
}

#[test]
fn each_step_writes_and_parses_its_word() {
    for (step, word) in six().into_iter().zip(SIX) {
        assert_eq!(step.text(), word);
        assert_eq!(step.word(), word);
        assert_eq!(Step::parse(word), Some(step));
    }
}

#[test]
fn an_old_antigravity_step_parses_as_the_subscription_of_its_pool() {
    assert_eq!(
        Step::parse("antigravity gemini-4-neon"),
        Some(Step::Agy(Pool::Gemini, Way::Subscription))
    );
    assert_eq!(
        Step::parse("antigravity claude-opus-5-5"),
        Some(Step::Agy(Pool::Claude, Way::Subscription))
    );
    for word in [
        "antigravity",
        "antigravity ",
        "banana",
        "antigravity-moon-api",
        "",
    ] {
        assert_eq!(Step::parse(word), None, "{word:?}");
    }
}

#[test]
fn the_six_steps_name_their_labels_and_one_source() {
    let labels: Vec<&str> = six().iter().map(Step::label).collect();
    assert_eq!(
        labels,
        [
            "Antigravity Claude subscription",
            "Antigravity Gemini subscription",
            "Claude subscription",
            "Claude API credit",
            "Antigravity Claude API",
            "Antigravity Gemini API"
        ]
    );
    let sources: Vec<&str> = six().iter().map(Step::source).collect();
    assert_eq!(
        sources,
        [
            "antigravity",
            "antigravity",
            "subscription",
            "api",
            "antigravity",
            "antigravity"
        ]
    );
}

#[test]
fn the_defaults_are_the_six_steps_for_plan_and_build() {
    assert_eq!(Orders::defaults().plan, six());
    assert_eq!(Orders::defaults().build, six());
}

#[test]
fn a_saved_old_order_moves_to_the_six_once_and_a_custom_new_one_stays() {
    let t = Tools::new("src-migrate");
    let state = t.path().join("state");
    t.file(
        "state/sources.json",
        r#"{"plan":["api"],"build":["antigravity gemini-4-neon","subscription","api"],"excluded":{"api":["haiku"]},"equal":[{"from":{"model":"sonnet","effort":"medium"},"to":{"model":"gemini-4-neon","effort":"medium"}}]}"#,
    );
    first_start(&state);
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert_eq!(saved["order_version"], 2);
    assert_eq!(saved["plan"], json!(SIX));
    assert_eq!(saved["build"], json!(SIX));
    assert!(saved.get("excluded").is_none());
    let (orders, why) = Orders::read(&state);
    assert_eq!((orders.plan, orders.build, why), (six(), six(), None));
    let again = std::fs::read_to_string(state.join("sources.json")).unwrap();
    first_start(&state);
    assert_eq!(
        std::fs::read_to_string(state.join("sources.json")).unwrap(),
        again
    );
    t.file(
        "state/sources.json",
        r#"{"order_version":2,"plan":["subscription"],"build":["api","subscription"]}"#,
    );
    first_start(&state);
    let (own, _) = Orders::read(&state);
    assert_eq!(own.plan, [Step::Subscription]);
    assert_eq!(own.build, [Step::Api, Step::Subscription]);
}

#[test]
fn the_old_by_size_table_becomes_six_and_the_gemini_ones_go_through_the_saved_levels() {
    let t = Tools::new("src-tables");
    let state = t.path().join("state");
    t.file(
        "state/sources.json",
        r#"{"plan":["api"],"build":["subscription"],"equal":[{"from":{"model":"opus","effort":"high"},"to":{"model":"gemini-4-hydrogen","effort":"high"}}]}"#,
    );
    t.file(
        "state/sessions.json",
        r#"{"bySize":{"plan":{"M":{"model":"opus","effort":"high"},"L":{"model":"opus","effort":"medium"}},"build":{"S":{"model":"sonnet","effort":"high"}},"review":{"M":{"model":"opus","effort":"xhigh"}}},"app":{"source":"api"}}"#,
    );
    first_start(&state);
    let read = |name: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(state.join(name)).unwrap()).unwrap()
    };
    let saved = read("sessions.json");
    let tables = saved["bySize"].as_object().unwrap();
    assert_eq!(tables.len(), 6);
    let cell = |model: &str, effort: &str| json!({"model": model, "effort": effort});
    for word in [
        "subscription",
        "api",
        "antigravity-claude-subscription",
        "antigravity-claude-api",
    ] {
        assert_eq!(
            saved["bySize"][word]["plan"]["M"],
            cell("opus", "high"),
            "{word}"
        );
        assert_eq!(saved["bySize"][word]["build"]["S"], cell("sonnet", "high"));
        assert_eq!(saved["bySize"][word]["review"]["M"], cell("opus", "xhigh"));
    }
    for word in ["antigravity-gemini-subscription", "antigravity-gemini-api"] {
        assert_eq!(
            saved["bySize"][word]["plan"]["M"],
            cell("gemini-4-hydrogen", "high"),
            "{word}: an entry matched"
        );
        assert_eq!(
            saved["bySize"][word]["plan"]["L"],
            cell("gemini-4-neon", "medium"),
            "{word}: none matched, Neon at the cell's effort"
        );
        assert_eq!(
            saved["bySize"][word]["build"]["S"],
            cell("gemini-4-neon", "high")
        );
    }
    assert_eq!(saved["app"], json!({"source": "api"}));
    assert!(read("sources.json").get("equal").is_none());
    let again = std::fs::read_to_string(state.join("sessions.json")).unwrap();
    first_start(&state);
    assert_eq!(
        std::fs::read_to_string(state.join("sessions.json")).unwrap(),
        again
    );
}

#[test]
fn a_missing_file_gives_the_defaults() {
    let t = Tools::new("src-missing");
    assert_eq!(
        Orders::read(&t.path().join("state")),
        (Orders::defaults(), None)
    );
    let defaults = default_equal();
    let pairs: Vec<(&str, &str, &str, &str)> = defaults
        .iter()
        .map(|row| {
            (
                row.from_model.as_str(),
                row.from_effort.as_str(),
                row.to_model.as_str(),
                row.to_effort.as_str(),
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
}

#[test]
fn written_orders_read_back() {
    let t = Tools::new("src-back");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let own = Orders {
        plan: vec![Step::Subscription],
        build: vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Agy(Pool::Gemini, Way::Api),
            Step::Api,
        ],
        mirror: false,
        gate_fallback: false,
        pinned: None,
    };
    own.write(&state).unwrap();
    let text: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert_eq!(
        text,
        json!({
            "plan": ["subscription"],
            "order_version": 2,
            "build": ["antigravity-gemini-subscription", "antigravity-gemini-api", "api"],
            "mirror": false,
            "gate_fallback": false
        })
    );
    assert_eq!(Orders::read(&state), (own, None));
    t.file(
        "state/sources.json",
        r#"{"plan":["api"],"build":["subscription"],"excluded":{"antigravity":["gemini-4-argon"]}}"#,
    );
    let (ignored, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert_eq!(ignored.plan, [Step::Api]);
    assert_eq!(ignored.build, [Step::Subscription]);
    assert!(!ignored.gate_fallback);
    ignored.write(&state).unwrap();
    let rewritten: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert!(rewritten.get("excluded").is_none());
}

#[test]
fn gate_fallback_defaults_to_false_and_reads_back() {
    let t = Tools::new("src-gate-fallback");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    assert!(!Orders::defaults().gate_fallback);
    t.file(
        "state/sources.json",
        r#"{"plan":["subscription"],"build":["subscription"]}"#,
    );
    let (missing, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert!(!missing.gate_fallback);

    let mut on = Orders::defaults();
    on.gate_fallback = true;
    on.write(&state).unwrap();
    let (back, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert!(back.gate_fallback);
}

#[test]
fn a_saved_order_with_old_antigravity_words_reads_them_without_the_model() {
    let t = Tools::new("src-old");
    let state = t.path().join("state");
    t.file("state/sources.json", r#"{"plan":["api","antigravity claude","subscription"],"build":["antigravity claude-opus-5-5","antigravity gemini-pro-orchestrator-g1-pro","antigravity gemini-4-neon","subscription"]}"#);
    let (orders, why) = Orders::read(&state);
    assert_eq!(why, None);
    let (claude, gemini) = (
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Agy(Pool::Gemini, Way::Subscription),
    );
    assert_eq!(orders.plan, [Step::Api, gemini, Step::Subscription]);
    assert_eq!(orders.build, [claude, gemini, gemini, Step::Subscription]);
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
    assert_eq!(all["tools"]["plan"]["model"], "opus");
    assert_eq!(Orders::read(&state), (Orders::defaults(), None));
    assert!(state.join("sources.json").exists());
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
fn the_first_start_deletes_the_state_files_nothing_reads_any_more() {
    let t = Tools::new("src-stale");
    let state = t.path().join("state");
    let stale = [
        "antigravity-key",
        "antigravity-key-until",
        "antigravity-key-why",
        "antigravity-key-misses",
        "antigravity-until",
        "antigravity-argon-until",
        "antigravity-flash-until",
        "antigravity-gemini-until",
        "antigravity-gemini-misses",
        "antigravity-gemini-said",
    ];
    let kept = [
        "antigravity.on",
        "antigravity-gemini-api-until",
        "antigravity-claude-subscription-why",
    ];
    for name in stale.iter().chain(&kept) {
        t.file(&format!("state/{name}"), "1\n");
    }
    first_start(&state);
    for name in stale {
        assert!(!state.join(name).exists(), "{name}");
    }
    for name in kept {
        assert!(state.join(name).exists(), "{name}");
    }
}

#[test]
fn an_old_level_is_found_by_its_alias_and_effort_else_neon_at_the_same_effort() {
    let rows = default_equal();
    let found = |model: &str, effort: &str| through_equal(&rows, model, effort);
    assert_eq!(
        found("opus", "high"),
        ("gemini-4-neon".into(), "medium".into())
    );
    assert_eq!(
        found("claude-opus-5-5", "high"),
        ("gemini-4-neon".into(), "medium".into())
    );
    assert_eq!(
        found("sonnet", "xhigh"),
        ("gemini-4-neon".into(), "medium".into())
    );
    assert_eq!(
        found("haiku", "low"),
        ("gemini-4-neon".into(), "low".into())
    );
    assert_eq!(
        found("fable", "low"),
        ("gemini-4-neon".into(), "low".into())
    );
    assert_eq!(
        found("opus", "medium"),
        ("gemini-4-neon".into(), "medium".into())
    );
}

#[test]
fn two_flags_read_as_six_switches_and_a_press_moves_them() {
    let t = Tools::new("six-switches");
    let state = t.path().join("state");
    t.file("state/api-key.on", "x");
    t.file("state/antigravity.on", "x");
    let want = Masters::SUBSCRIPTION
        .with(Step::Api, true)
        .with(Step::Agy(Pool::Claude, Way::Subscription), true)
        .with(Step::Agy(Pool::Gemini, Way::Subscription), true)
        .with(Step::Agy(Pool::Gemini, Way::Api), true);
    assert_eq!(Masters::of(&state), want);
    assert!(!Masters::of(&state).is_on(Step::Agy(Pool::Claude, Way::Api)));
    Masters::set(&state, Step::Subscription, true).unwrap();
    assert!(!state.join("api-key.on").exists());
    assert!(!state.join("antigravity.on").exists());
    let stored: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources-on.json")).unwrap())
            .unwrap();
    assert_eq!(stored.as_object().unwrap().len(), 6);
    assert_eq!(stored["api"], true);
    assert_eq!(stored["antigravity-claude-api"], false);
    assert_eq!(Masters::of(&state), want);
    assert_eq!(Masters::read(&state).1, None);
}

#[test]
fn a_store_that_does_not_parse_reads_as_the_subscription_and_says_so() {
    let (masters, why) = Masters::of_text(Some("{"), (true, true));
    assert_eq!(masters, Masters::SUBSCRIPTION);
    assert!(why
        .unwrap()
        .starts_with("state/sources-on.json: does not parse"));
    let (masters, why) = Masters::of_text(Some("{\"api\": true}"), (false, false));
    assert_eq!(masters, Masters::SUBSCRIPTION.with(Step::Api, true));
    assert_eq!(why, None);
}

#[test]
fn mirror_on_gives_the_plan_list_for_build() {
    let mut orders = Orders::defaults();
    orders.plan = vec![Step::Subscription];
    orders.build = vec![Step::Api, Step::Subscription];
    assert!(orders.mirror);
    assert_eq!(orders.of("build"), [Step::Subscription]);
    assert_eq!(orders.of("plan"), [Step::Subscription]);
    orders.mirror = false;
    assert_eq!(orders.of("build"), [Step::Api, Step::Subscription]);
    assert_eq!(orders.build, [Step::Api, Step::Subscription]);
}

#[test]
fn a_file_with_no_mirror_key_reads_as_on() {
    let t = Tools::new("src-mirror");
    let state = t.path().join("state");
    t.file(
        "state/sources.json",
        r#"{"order_version":2,"plan":["api"],"build":["subscription"]}"#,
    );
    let (orders, why) = Orders::read(&state);
    assert_eq!(why, None);
    assert!(orders.mirror);
    assert_eq!(orders.of("build"), [Step::Api]);
    let mut off = orders;
    off.mirror = false;
    off.write(&state).unwrap();
    let (back, _) = Orders::read(&state);
    assert!(!back.mirror);
    assert_eq!(back.of("build"), [Step::Subscription]);
}

#[test]
fn pinned_is_omitted_when_auto_and_round_trips_when_set() {
    let t = Tools::new("src-pinned");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let mut orders = Orders::defaults();
    assert_eq!(orders.pinned, None);
    orders.write(&state).unwrap();
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert!(raw.get("pinned").is_none());

    orders.pinned = Some(Step::Subscription);
    orders.write(&state).unwrap();
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert_eq!(raw["pinned"], "subscription");
    assert_eq!(Orders::read(&state), (orders.clone(), None));

    orders.pinned = None;
    orders.write(&state).unwrap();
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources.json")).unwrap())
            .unwrap();
    assert!(raw.get("pinned").is_none());
    assert_eq!(Orders::read(&state), (orders, None));

    t.file(
        "state/sources.json",
        r#"{"plan":["subscription"],"build":["subscription"],"pinned":"banana"}"#,
    );
    let why = Orders::read(&state).1.unwrap();
    assert!(why.contains("pinned \"banana\" is not a step"), "{why}");
}
