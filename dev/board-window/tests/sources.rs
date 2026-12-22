mod unit;

use crate::common;
use common::Tools;
use prw_dev::cmds::switches::Switches;
use prw_dev::reader::sources::{default_equal, through_equal, Orders, Pool, Step, Way};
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
fn a_press_over_a_store_that_does_not_parse_is_refused_and_writes_nothing() {
    let t = Tools::new("press-broken");
    let state = t.path().join("state");
    t.file("state/sources-on.json", "{");
    t.file("state/api-key.on", "x");
    t.file("state/antigravity.on", "x");
    let why = Masters::set(&state, Step::Api, true)
        .unwrap_err()
        .to_string();
    assert!(why.starts_with("state/sources-on.json: does not parse"));
    assert_eq!(
        std::fs::read_to_string(state.join("sources-on.json")).unwrap(),
        "{"
    );
    assert!(state.join("api-key.on").exists());
    assert!(state.join("antigravity.on").exists());
}

#[test]
fn a_press_over_a_store_that_is_not_an_object_is_refused_and_writes_nothing() {
    let t = Tools::new("press-not-object");
    let state = t.path().join("state");
    t.file("state/sources-on.json", "[1]");
    let why = Masters::set(&state, Step::Subscription, false)
        .unwrap_err()
        .to_string();
    assert_eq!(why, "state/sources-on.json: is not an object");
    assert_eq!(
        std::fs::read_to_string(state.join("sources-on.json")).unwrap(),
        "[1]"
    );
}

#[test]
fn an_api_on_press_over_a_broken_store_starts_no_credit() {
    let t = Tools::new("press-broken-credit");
    let state = t.path().join("state");
    t.file("state/sources-on.json", "{");
    let words = ["api".to_string(), "on".to_string()];
    let why = Switches::source(t.path(), &words).unwrap_err().to_string();
    assert!(why.starts_with("state/sources-on.json: does not parse"));
    assert!(!state.join("api-credit.json").exists());
    assert_eq!(
        std::fs::read_to_string(state.join("sources-on.json")).unwrap(),
        "{"
    );
}

#[test]
fn a_press_over_a_good_store_keeps_the_other_switches() {
    let t = Tools::new("press-keeps");
    let state = t.path().join("state");
    t.file("state/sources-on.json", "{\"api\": true}");
    Masters::set(&state, Step::Subscription, false).unwrap();
    let stored: Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("sources-on.json")).unwrap())
            .unwrap();
    assert_eq!(stored["api"], true);
    assert_eq!(stored["subscription"], false);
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
