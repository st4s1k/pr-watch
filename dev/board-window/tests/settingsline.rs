use crate::common;

use common::keychain;
use jiff::Timestamp;
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::masters::Masters;
use prw_dev::session::pool::KeyRest;
use prw_dev::session::settingsline::SettingsLine;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const CLAUDE_SUB: Step = Step::Agy(Pool::Claude, Way::Subscription);
const GEMINI_SUB: Step = Step::Agy(Pool::Gemini, Way::Subscription);
const CLAUDE_API: Step = Step::Agy(Pool::Claude, Way::Api);
const GEMINI_API: Step = Step::Agy(Pool::Gemini, Way::Api);

const OFF: Masters = Masters {
    api: false,
    agy: false,
};
const ON: Masters = Masters {
    api: true,
    agy: true,
};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

fn said(args: &[&str], json: &Value) -> String {
    SettingsLine::line(&words(args), Some(json), OFF)
}

fn source(lane: &str, json: &Value, masters: Masters) -> String {
    SettingsLine::line(&words(&[lane, "--source"]), Some(json), masters)
}

fn tools(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("settingsline-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("state")).unwrap();
    keychain(&dir, true);
    dir
}

#[test]
fn no_file_gives_the_defaults() {
    let none = |args: &[&str]| SettingsLine::line(&words(args), None, OFF);
    assert_eq!(none(&["", "--says-default"]), "sonnet medium off");
    assert_eq!(none(&["", "--stage", "plan"]), "opus medium off");
    assert_eq!(
        none(&["bugs", "--stage", "build", "--size", "S"]),
        "sonnet low off"
    );
    assert_eq!(
        none(&["bugs", "--stage", "plan", "--size", "S"]),
        "sonnet medium off"
    );
    assert_eq!(
        none(&["", "--stage", "build", "--size", "XL"]),
        "opus high off"
    );
    assert_eq!(none(&["--job", "doctor"]), "opus medium off");
    assert_eq!(none(&["--job", "docsweep"]), "sonnet medium off");
    assert_eq!(
        SettingsLine::line(&words(&["--job", "doctor", "--source"]), None, ON),
        "antigravity",
        "the default order starts on Antigravity Claude subscription"
    );
    assert_eq!(
        SettingsLine::line(
            &words(&["--job", "doctor", "--source"]),
            None,
            Masters {
                api: true,
                agy: false
            }
        ),
        "subscription",
        "the subscription comes before the credit"
    );
    let t = tools("defaults");
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--stage", "plan"])),
        "opus medium off"
    );
    fs::write(t.join("state/sessions.json"), "not json").unwrap();
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools"])),
        "sonnet medium off"
    );
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--source"])),
        "subscription"
    );
    fs::write(t.join("state/api-key.on"), "x").unwrap();
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--source"])),
        "subscription",
        "the credit comes after the subscription"
    );
    let odd = json!({"tools": {"plan": {"model": "a b", "effort": 7}, "build": {"model": 3, "effort": "huge"}, "workflows": "yes", "source": "moon"}});
    assert_eq!(
        [
            said(&["tools", "--stage", "plan"], &odd),
            said(&["tools"], &odd),
            source("tools", &odd, ON)
        ],
        ["opus medium off", "sonnet medium off", "antigravity"]
    );
}

#[test]
fn a_lane_is_off_the_gate_only_when_plan_build_and_review_all_start_on_antigravity() {
    let t = tools("lane-on-agy");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    for stage in ["build", "plan"] {
        assert_eq!(
            SettingsLine::at(&t, &words(&["tools", "--stage", stage, "--source"])),
            "antigravity",
            "the default order starts on Antigravity Claude subscription"
        );
    }
    assert!(SettingsLine::lane_off_subscription(&t, "tools"));
    let order = ["subscription", "antigravity-claude-subscription"];
    fs::write(
        state.join("sources.json"),
        json!({"plan": order, "build": order, "excluded": {}}).to_string(),
    )
    .unwrap();
    assert!(!SettingsLine::lane_off_subscription(&t, "tools"));
    let order = ["antigravity-gemini-subscription", "subscription"];
    fs::write(
        state.join("sources.json"),
        json!({"plan": order, "build": order, "excluded": {}}).to_string(),
    )
    .unwrap();
    assert!(SettingsLine::lane_off_subscription(&t, "tools"));
    let now = Timestamp::now();
    KeyRest::rest(&state, GEMINI_API, now.as_second() + 3600, "", now);
    assert!(
        SettingsLine::lane_off_subscription(&t, "tools"),
        "the Gemini API rests, the Gemini subscription step does not"
    );
    KeyRest::rest(&state, CLAUDE_SUB, now.as_second() + 3600, "", now);
    assert!(
        SettingsLine::lane_off_subscription(&t, "tools"),
        "the Claude subscription rests, the Gemini subscription step does not"
    );
    KeyRest::rest(&state, GEMINI_SUB, now.as_second() + 3600, "", now);
    assert!(!SettingsLine::lane_off_subscription(&t, "tools"));
}

#[test]
fn with_no_gemini_key_a_lane_on_the_gemini_api_is_not_off_the_subscription() {
    let t = tools("lane-no-key");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let order = ["antigravity-gemini-api", "subscription"];
    fs::write(
        state.join("sources.json"),
        json!({"plan": order, "build": order, "excluded": {}}).to_string(),
    )
    .unwrap();
    assert!(SettingsLine::lane_off_subscription(&t, "tools"));
    keychain(&t, false);
    assert!(
        !SettingsLine::lane_off_subscription(&t, "tools"),
        "no key in the keychain: only the subscription is left"
    );
}

#[test]
fn a_lane_is_off_the_gate_when_the_first_source_that_runs_is_not_the_subscription() {
    let t = tools("lane-off-subscription");
    let state = t.join("state");
    let order = [
        "api",
        "antigravity-gemini-subscription",
        "antigravity-claude-subscription",
        "subscription",
    ];
    fs::write(
        state.join("sources.json"),
        json!({"plan": order, "build": order, "excluded": {}}).to_string(),
    )
    .unwrap();
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let now = Timestamp::now();
    KeyRest::rest(&state, GEMINI_SUB, now.as_second() + 3600, "", now);
    assert!(
        SettingsLine::lane_off_subscription(&t, "tools"),
        "the Claude subscription step still runs"
    );
    KeyRest::rest(&state, CLAUDE_SUB, now.as_second() + 3600, "", now);
    assert!(
        !SettingsLine::lane_off_subscription(&t, "tools"),
        "both Antigravity steps rest"
    );
    fs::write(state.join("api-key.on"), "x").unwrap();
    assert!(
        SettingsLine::lane_off_subscription(&t, "tools"),
        "the credit is first and runs: the Claude week is not asked"
    );
    let used = Timestamp::now() - Duration::from_secs(600);
    fs::write(
        state.join("api-credit.json"),
        json!({"used_up_at": used.to_string()}).to_string(),
    )
    .unwrap();
    assert!(
        !SettingsLine::lane_off_subscription(&t, "tools"),
        "the credit is used up and the key rests: only the subscription is left"
    );
}

#[test]
fn review_source_follows_the_plan_order() {
    let t = tools("review-source");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let neon = json!({"plan": ["antigravity gemini-4-neon", "subscription"], "build": ["antigravity gemini-4-neon", "subscription"]});
    fs::write(state.join("sources.json"), neon.to_string()).unwrap();
    let sessions = json!({
        "tools": {"plan": {"model": "sonnet"}, "build": {"model": "sonnet"}},
        "bySize": {"review": {"M": {"model": "opus"}, "L": {"model": "fable"}}}
    });
    fs::write(state.join("sessions.json"), sessions.to_string()).unwrap();
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--stage", "review", "--source"])),
        "antigravity"
    );
    assert!(SettingsLine::lane_off_subscription(&t, "tools"));
    for size in ["M", "L"] {
        assert_eq!(
            SettingsLine::at(
                &t,
                &words(&["tools", "--stage", "review", "--size", size, "--source"])
            ),
            "antigravity",
            "{size}"
        );
    }
}

#[test]
fn a_used_up_credit_runs_on_the_subscription_for_an_hour() {
    let t = tools("usedup-hour");
    fs::write(t.join("state/api-key.on"), "x").unwrap();
    fs::write(
        t.join("state/sessions.json"),
        r#"{"tools":{"source":"api"}}"#,
    )
    .unwrap();
    let used = |minutes: u64| {
        let at = Timestamp::now() - Duration::from_secs(minutes * 60);
        fs::write(
            t.join("state/api-credit.json"),
            json!({"used_up_at": at.to_string()}).to_string(),
        )
        .unwrap();
        SettingsLine::at(&t, &words(&["tools", "--source"]))
    };
    assert_eq!(used(10), "subscription");
    assert_eq!(used(61), "api");
}

#[test]
fn by_size_takes_the_stages_row_and_the_items_size() {
    let by = |sizes: Value| json!({"tools": {"plan": {"model": "opus", "effort": "by-size"}, "build": {"model": "sonnet", "effort": "by-size"}}, "bySize": sizes});
    let line_of = |stage: &str, size: &str, sizes: Value| {
        let sized = ["tools", "--stage", stage, "--size", size];
        said(
            if size.is_empty() {
                &sized[..3]
            } else {
                &sized[..]
            },
            &by(sizes),
        )
    };
    assert_eq!(line_of("plan", "XL", Value::Null), "opus high off");
    assert_eq!(line_of("build", "XL", Value::Null), "sonnet high off");
    assert_eq!(
        line_of("plan", "XL", json!({"XL": "high"})),
        "opus high off"
    );
    assert_eq!(
        line_of("build", "XL", json!({"XL": "high"})),
        "sonnet high off"
    );
    assert_eq!(
        line_of("build", "S", json!({"build": {"S": "x"}})),
        "sonnet low off"
    );
    assert_eq!(
        line_of("build", "L", json!({"build": {"L": "max"}})),
        "sonnet max off"
    );
    assert_eq!(
        line_of("plan", "L", json!({"build": {"L": "max"}})),
        "opus high off"
    );
    assert_eq!(line_of("plan", "", Value::Null), "opus medium off");
    assert_eq!(line_of("build", "", Value::Null), "sonnet medium off");
    let set = json!({"tools": {"plan": {"model": "opus", "effort": "xhigh"}, "build": {"model": "default", "effort": "by-size"}, "workflows": true}});
    assert_eq!(
        said(&["tools", "--stage", "plan", "--size", "S"], &set),
        "opus xhigh on"
    );
    assert_eq!(
        said(
            &["tools", "--stage", "build", "--size", "M", "--says-default"],
            &set
        ),
        "default medium on"
    );
    assert_eq!(said(&["", "--stage", "build"], &set), "sonnet medium off");
    let x = json!({"": {"build": {"model": "x", "effort": "default"}}});
    assert_eq!(said(&["", "--says-default"], &x), "x default off");
    assert_eq!(said(&[""], &x), "x xhigh off");
}

#[test]
fn a_job_has_its_own_line() {
    let own = json!({"groom": {"model": "sonnet", "effort": "low", "source": "subscription"}, "docsweep": {"model": "opus", "effort": "by-size", "source": "antigravity"}});
    let job = |args: &[&str], json: &Value, masters: Masters| {
        SettingsLine::line(&words(args), Some(json), masters)
    };
    assert_eq!(job(&["--job", "groom"], &own, ON), "sonnet low off");
    assert_eq!(
        job(&["--job", "groom", "--source"], &own, ON),
        "subscription"
    );
    assert_eq!(job(&["--job", "docsweep"], &own, ON), "opus medium off");
    assert_eq!(
        job(&["--job", "docsweep", "--source"], &own, ON),
        "antigravity"
    );
    assert_eq!(
        job(
            &["--job", "docsweep", "--source"],
            &own,
            Masters {
                api: true,
                agy: false
            }
        ),
        "subscription"
    );
    let app = json!({"": {"plan": {"model": "haiku", "effort": "by-size"}, "build": {"model": "opus", "effort": "low"}, "source": "antigravity"}, "bySize": {"plan": {"M": "max"}}});
    assert_eq!(job(&["--job", "doctor"], &app, ON), "haiku max off");
    assert_eq!(job(&["--job", "docsweep"], &app, ON), "opus low off");
    assert_eq!(
        job(&["--job", "triage", "--source"], &app, ON),
        "antigravity"
    );
    assert_eq!(job(&["--job", "nobody"], &app, ON), "opus low off");
    let cloud = json!({"": {"source": "moon", "cloud": true}, "groom": {"source": "cloud"}});
    assert_eq!(
        [
            job(&["--job", "doctor", "--source"], &cloud, ON),
            job(&["--job", "groom", "--source"], &cloud, ON)
        ],
        ["antigravity", "subscription"]
    );
}

#[test]
fn a_stored_gemini_value_reads_back_whole() {
    let own = json!({"docsweep": {"model": "gemini-3.8-flash", "effort": "low", "source": "antigravity"}});
    assert_eq!(
        SettingsLine::line(&words(&["--job", "docsweep"]), Some(&own), ON),
        "gemini-3.8-flash low off"
    );
    assert_eq!(
        SettingsLine::line(&words(&["--job", "docsweep", "--source"]), Some(&own), ON),
        "antigravity"
    );
}

#[test]
fn a_source_counts_only_while_its_switch_is_on() {
    let picks = json!({"tools": {"source": "antigravity"}, "bugs": {"source": "api"}, "testfix": {"source": "subscription"}});
    assert_eq!(
        ["bugs", "tools", "testfix"].map(|lane| source(lane, &picks, ON)),
        ["api", "antigravity", "subscription"]
    );
    assert_eq!(
        ["bugs", "tools", "testfix"].map(|lane| source(lane, &picks, OFF)),
        ["subscription", "subscription", "subscription"]
    );
    assert_eq!(
        [
            source(
                "bugs",
                &picks,
                Masters {
                    api: true,
                    agy: false
                }
            ),
            source(
                "tools",
                &picks,
                Masters {
                    api: true,
                    agy: false
                }
            )
        ],
        ["api", "subscription"]
    );
    let stored = json!({"tools": {"source": "cloud"}, "bugs": {"source": "api"}});
    assert_eq!(
        ["tools", "bugs"].map(|lane| source(lane, &stored, ON)),
        ["subscription", "api"]
    );
    let old =
        json!({"tools": {"cloud": true}, "bugs": {"cloud": "yes"}, "testfix": {"cloud": false}});
    assert_eq!(
        ["tools", "bugs", "testfix", ""].map(|lane| source(lane, &old, ON)),
        ["subscription", "antigravity", "antigravity", "antigravity"]
    );

    let t = tools("source");
    let state = t.join("state");
    fs::write(state.join("sessions.json"), picks.to_string()).unwrap();
    let asked = words(&["tools", "--source"]);
    assert_eq!(SettingsLine::at(&t, &asked), "subscription");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    assert_eq!(SettingsLine::at(&t, &asked), "antigravity");
    let now = Timestamp::now();
    assert!(KeyRest::rest(
        &state,
        CLAUDE_SUB,
        now.as_second() + 3600,
        "billing",
        now
    ));
    assert!(!KeyRest::rest(
        &state,
        CLAUDE_SUB,
        now.as_second() + 60,
        "rate limit",
        now
    ));
    assert_eq!(
        fs::read_to_string(state.join("antigravity-claude-subscription-why")).unwrap(),
        "billing\n"
    );
    assert_eq!(
        SettingsLine::at(&t, &asked),
        "antigravity",
        "the Gemini steps still run"
    );
    for step in [GEMINI_SUB, GEMINI_API, CLAUDE_API] {
        KeyRest::rest(&state, step, now.as_second() + 3600, "", now);
    }
    assert_eq!(SettingsLine::at(&t, &asked), "subscription");
}

#[test]
fn each_source_has_its_own_rest_its_own_files_and_its_own_misses() {
    let t = tools("rest-per-source");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let now = Timestamp::now();
    assert!(KeyRest::rest(
        &state,
        GEMINI_API,
        now.as_second() + 3600,
        "billing",
        now
    ));
    assert!(!KeyRest::rest(
        &state,
        GEMINI_API,
        now.as_second() + 60,
        "rate limit",
        now
    ));
    assert_eq!(
        fs::read_to_string(state.join("antigravity-gemini-api-why")).unwrap(),
        "billing\n"
    );
    assert_eq!(
        fs::read_to_string(state.join("antigravity-gemini-api-until")).unwrap(),
        format!("{}\n", now.as_second() + 3600)
    );
    assert!(!KeyRest::ready(&state, GEMINI_API, now));
    for other in [CLAUDE_SUB, GEMINI_SUB, CLAUDE_API] {
        assert!(KeyRest::ready(&state, other, now), "{}", other.word());
    }
    assert_eq!(
        KeyRest::earliest(&state, &[CLAUDE_SUB, GEMINI_API], now),
        Some(now.as_second() + 3600)
    );
    assert_eq!(
        KeyRest::earliest(&state, &[CLAUDE_SUB, GEMINI_SUB], now),
        None
    );
    assert_eq!(
        KeyRest::earliest(&state, &[Step::Subscription, Step::Api], now),
        None,
        "only an Antigravity step has a rest"
    );

    assert_eq!(
        [
            KeyRest::missed(&state, GEMINI_SUB),
            KeyRest::missed(&state, GEMINI_SUB)
        ],
        [1, 2]
    );
    assert_eq!(KeyRest::missed(&state, GEMINI_API), 1, "its own count");
    KeyRest::no_miss(&state, GEMINI_SUB);
    assert_eq!(KeyRest::missed(&state, GEMINI_SUB), 1);
    assert_eq!(KeyRest::missed(&state, GEMINI_API), 2);
    KeyRest::rest(&state, GEMINI_SUB, now.as_second() + 60, "", now);
    assert!(!state
        .join("antigravity-gemini-subscription-misses")
        .exists());
    assert!(
        state.join("antigravity-gemini-api-misses").exists(),
        "a rest clears only its own source's misses"
    );
}

#[test]
fn the_old_rest_files_hold_no_source_back() {
    let t = tools("old-rest-files");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let now = Timestamp::now();
    for old in [
        "antigravity-key-until",
        "antigravity-until",
        "antigravity-argon-until",
        "antigravity-flash-until",
        "antigravity-gemini-until",
    ] {
        fs::write(state.join(old), format!("{}\n", now.as_second() + 3600)).unwrap();
    }
    for step in [CLAUDE_SUB, GEMINI_SUB, CLAUDE_API, GEMINI_API] {
        assert!(KeyRest::ready(&state, step, now), "{}", step.word());
    }
}

#[test]
fn an_old_file_and_the_ids_read_the_same() {
    let old = json!({"tools": {"model": "opus", "effort": "low", "workflows": true}, "bugs": {"model": "default", "effort": "max"}});
    assert_eq!(
        said(&["tools", "--stage", "build", "--size", "S"], &old),
        "opus low on"
    );
    assert_eq!(said(&["tools", "--stage", "plan"], &old), "opus medium on");
    assert_eq!(
        said(&["bugs", "--stage", "build"], &old),
        "sonnet medium off"
    );
    let lane = json!({"build": {"model": "x", "effort": "low"}});
    assert_eq!(said(&["testfix"], &json!({"testfix": lane})), "x low off");
    assert_eq!(said(&["testfix"], &json!({"tests": lane})), "x low off");
    assert_eq!(
        [
            said(&[""], &json!({"app": lane})),
            said(&[""], &json!({"": lane})),
            said(&[], &json!({"app": lane}))
        ],
        ["x low off", "x low off", "x low off"]
    );
}

#[test]
fn the_groom_runs_on_fable_high_till_set() {
    let none = Value::Null;
    assert_eq!(said(&["--job", "groom"], &none), "fable high off");
    let set = json!({"groom": {"model": "opus"}});
    assert_eq!(said(&["--job", "groom"], &set), "opus high off");
}

#[test]
fn the_review_row_gives_its_model_and_effort() {
    let review =
        |size: &str, json: &Value| said(&["tools", "--stage", "review", "--size", size], json);
    let none = Value::Null;
    assert_eq!(
        [review("M", &none), review("L", &none), review("XL", &none)],
        ["opus medium off", "opus high off", "fable high off"]
    );
    assert_eq!(review("S", &none), "opus medium off");
    assert_eq!(
        said(&["tools", "--stage", "review"], &none),
        "opus medium off"
    );
    let saved = json!({"bySize": {"review": {"L": {"model": "opus", "effort": "xhigh"}, "XL": {"effort": "max"}}}});
    assert_eq!(
        [
            review("L", &saved),
            review("XL", &saved),
            review("M", &saved)
        ],
        ["opus xhigh off", "fable max off", "opus medium off"]
    );
    assert_eq!(
        said(&["tools", "--stage", "build", "--size", "L"], &saved),
        "sonnet high off"
    );
    let cheap = json!({"bySize": {"review": {"M": {"model": "sonnet"}, "L": {"model": "haiku"}}}});
    assert_eq!(
        [review("M", &cheap), review("L", &cheap)],
        ["opus medium off", "opus high off"]
    );
}

#[test]
fn by_size_model_follows_the_size_or_the_pinned_model() {
    let cell = |model: &str, effort: &str| json!({"model": model, "effort": effort});
    let mut all = json!({
        "tools": {"plan": {"model": "by-size", "effort": "by-size"}, "build": {"model": "sonnet", "effort": "by-size"}},
        "bySize": {
            "plan": {"S": cell("p-s", "low"), "M": cell("p-m", "medium"), "L": cell("p-l", "high"), "XL": cell("p-xl", "max")},
            "build": {"S": cell("b-s", "max"), "M": cell("b-m", "high"), "L": cell("b-l", "medium"), "XL": cell("b-xl", "low")}
        }
    });
    let line = |stage: &str, size: &str, all: &Value| {
        said(&["tools", "--stage", stage, "--size", size], all)
    };
    let cells = [
        ("S", "p-s low off", "max", "b-s"),
        ("M", "p-m medium off", "high", "b-m"),
        ("L", "p-l high off", "medium", "b-l"),
        ("XL", "p-xl max off", "low", "b-xl"),
    ];
    for (size, plan, effort, _) in cells {
        assert_eq!(line("plan", size, &all), plan, "{size}");
        assert_eq!(
            line("build", size, &all),
            format!("sonnet {effort} off"),
            "{size}"
        );
    }
    all["tools"]["build"]["model"] = json!("by-size");
    for (size, _, effort, model) in cells {
        assert_eq!(
            line("build", size, &all),
            format!("{model} {effort} off"),
            "{size}"
        );
    }
}

#[test]
fn a_table_word_picks_the_table_of_its_source() {
    let cell = |model: &str, effort: &str| json!({"model": model, "effort": effort});
    let all = json!({
        "tools": {"plan": {"model": "by-size", "effort": "by-size"}, "build": {"model": "by-size", "effort": "by-size"}},
        "bySize": {
            "subscription": {"build": {"M": cell("sonnet", "medium")}},
            "antigravity-claude-subscription": {"build": {"M": cell("claude-opus-5-5", "high")}},
            "antigravity-gemini-subscription": {"build": {"M": cell("gemini-4-neon", "xhigh")}}
        }
    });
    let line = |table: &[&str]| {
        let mut args = vec!["tools", "--stage", "build", "--size", "M"];
        args.extend(table);
        said(&args, &all)
    };
    assert_eq!(
        line(&[]),
        "sonnet medium off",
        "no word is the Subscription table"
    );
    assert_eq!(line(&["--table", "subscription"]), "sonnet medium off");
    assert_eq!(
        line(&["--table", CLAUDE_SUB.word()]),
        "claude-opus-5-5 high off"
    );
    assert_eq!(
        line(&["--table", GEMINI_SUB.word()]),
        "gemini-4-neon xhigh off"
    );
    assert_eq!(
        line(&["--table", GEMINI_API.word()]),
        "gemini-4-neon low off",
        "the Gemini API table keeps its defaults, the Claude table through the equal levels"
    );
    assert_eq!(
        line(&["--table", CLAUDE_API.word()]),
        "sonnet medium off",
        "a source with no saved cell takes its defaults"
    );
    assert_eq!(line(&["--table", "banana"]), "sonnet medium off");
}

#[test]
fn a_pinned_lane_model_pins_the_four_claude_sources_and_not_the_gemini_ones() {
    let cell = |model: &str, effort: &str| json!({"model": model, "effort": effort});
    let all = json!({
        "tools": {"build": {"model": "opus", "effort": "max"}, "plan": {"model": "opus", "effort": "max"}},
        "bySize": {
            "antigravity-gemini-subscription": {"build": {"M": cell("gemini-4-neon", "xhigh")}, "review": {"M": cell("gemini-4-neon", "xhigh")}},
            "antigravity-claude-subscription": {"build": {"M": cell("claude-sonnet-5-5", "low")}}
        }
    });
    let line = |stage: &str, table: &str| {
        said(
            &["tools", "--stage", stage, "--size", "M", "--table", table],
            &all,
        )
    };
    for step in [Step::Subscription, Step::Api, CLAUDE_SUB, CLAUDE_API] {
        assert_eq!(
            line("build", step.word()),
            "opus max off",
            "{}",
            step.word()
        );
    }
    for step in [GEMINI_SUB, GEMINI_API] {
        let said = line("build", step.word());
        assert!(
            said.starts_with("gemini-4-neon ") && !said.contains("opus"),
            "{}: {said}",
            step.word()
        );
    }
    assert_eq!(line("build", GEMINI_SUB.word()), "gemini-4-neon xhigh off");
    assert_eq!(
        line("review", Step::Subscription.word()),
        "opus medium off",
        "the lane's pin never reaches the review"
    );
    assert_eq!(line("review", GEMINI_SUB.word()), "gemini-4-neon xhigh off");
}

#[test]
fn a_job_retry_and_queue_proposal_read_per_source_cells_with_defaults() {
    let empty = Value::Null;
    assert_eq!(said(&["--job", "retry"], &empty), "opus high off");
    assert_eq!(said(&["--job", "queue-add"], &empty), "sonnet low off");
    assert_eq!(
        said(&["--job", "groom", "--table", GEMINI_SUB.word()], &empty),
        "gemini-4-neon medium off"
    );
    assert_eq!(
        said(&["--job", "docsweep", "--table", GEMINI_API.word()], &empty),
        "gemini-4-neon low off"
    );
    assert_eq!(
        said(&["--job", "retry", "--table", GEMINI_SUB.word()], &empty),
        "gemini-4-neon medium off"
    );
    assert_eq!(
        said(
            &["--job", "queue-add", "--table", GEMINI_SUB.word()],
            &empty
        ),
        "gemini-4-neon medium off"
    );
    let saved = json!({
        "groom": {
            "model": "opus",
            "effort": "medium",
            "sources": {
                "antigravity-gemini-subscription": {"model": "gemini-4-neon", "effort": "high"}
            }
        },
        "retry": {
            "sources": {
                "subscription": {"model": "sonnet", "effort": "medium"},
                "antigravity-gemini-subscription": {"model": "gemini-4-neon", "effort": "xhigh"}
            }
        },
        "queue-add": {
            "sources": {
                "subscription": {"model": "haiku", "effort": "low"}
            }
        }
    });
    assert_eq!(
        said(
            &["--job", "groom", "--table", Step::Subscription.word()],
            &saved
        ),
        "opus medium off"
    );
    assert_eq!(
        said(&["--job", "groom", "--table", GEMINI_SUB.word()], &saved),
        "gemini-4-neon high off"
    );
    assert_eq!(
        said(
            &["--job", "retry", "--table", Step::Subscription.word()],
            &saved
        ),
        "sonnet medium off"
    );
    assert_eq!(
        said(&["--job", "retry", "--table", GEMINI_SUB.word()], &saved),
        "gemini-4-neon xhigh off"
    );
    assert_eq!(
        said(
            &["--job", "queue-add", "--table", Step::Subscription.word()],
            &saved
        ),
        "haiku low off"
    );
}
