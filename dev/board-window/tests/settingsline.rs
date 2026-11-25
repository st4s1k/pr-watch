// The runners' session settings as the settings tool says them (src/session/settingsline.rs): the stage and the size pick the
// line, "by size" from the Plan or Build row of the By size table, "default" said only to a caller that passes none, a job's
// own line, a source only while its master switch is on (Antigravity's with no refusal wait ahead), the chain's first ready step for `--source`, a
// lane from before the split and a file keyed by ids or old names. Made-up file contents only. Ported from
// runner/ts/tests/settings.test.mjs and the state files' part of agy.test.mjs.
use jiff::Timestamp;
use prw_dev::session::masters::Masters;
use prw_dev::session::pool::Pool;
use prw_dev::session::settingsline::SettingsLine;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

const OFF: Masters = Masters {
    api: false,
    agy: false,
};
const ON: Masters = Masters {
    api: true,
    agy: true,
};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

fn said(args: &[&str], json: &Value) -> String {
    SettingsLine::line(&words(args), Some(json), OFF)
}

fn source(lane: &str, json: &Value, masters: Masters) -> String {
    SettingsLine::line(&words(&[lane, "--source"]), Some(json), masters)
}

/// A tools folder of its own with an empty state/
fn tools(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("settingsline-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("state")).unwrap();
    dir
}

fn seconds(stamp: &str) -> i64 {
    stamp.parse::<Timestamp>().unwrap().as_second()
}

#[test]
fn no_file_gives_the_defaults() {
    let none = |args: &[&str]| SettingsLine::line(&words(args), None, OFF);
    assert_eq!(none(&["", "--says-default"]), "sonnet medium off"); // nothing written: build, size unknown
    assert_eq!(none(&["", "--stage", "plan"]), "opus high off");
    assert_eq!(
        none(&["bugs", "--stage", "build", "--size", "S"]),
        "sonnet medium off"
    );
    assert_eq!(
        none(&["bugs", "--stage", "plan", "--size", "S"]),
        "opus medium off"
    );
    assert_eq!(
        none(&["", "--stage", "build", "--size", "XL"]),
        "sonnet xhigh off"
    );
    assert_eq!(none(&["--job", "doctor"]), "opus high off"); // a job with no key runs as before
    assert_eq!(none(&["--job", "docsweep"]), "sonnet medium off");
    assert_eq!(
        SettingsLine::line(&words(&["--job", "doctor", "--source"]), None, ON),
        "api"
    );
    // the file is read in its tools folder: none there, or no JSON, is the defaults; the API credit only while its switch is on
    let t = tools("defaults");
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--stage", "plan"])),
        "opus high off"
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
    assert_eq!(SettingsLine::at(&t, &words(&["tools", "--source"])), "api");
    // a value that cannot be read is its default
    let odd = json!({"tools": {"plan": {"model": "a b", "effort": 7}, "build": {"model": 3, "effort": "huge"}, "workflows": "yes", "source": "moon"}});
    assert_eq!(
        [
            said(&["tools", "--stage", "plan"], &odd),
            said(&["tools"], &odd),
            source("tools", &odd, ON)
        ],
        ["opus high off", "sonnet medium off", "api"]
    );
}

#[test]
fn a_lane_is_off_the_gate_only_when_plan_build_and_review_all_start_on_antigravity() {
    let t = tools("lane-on-agy");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    // Build lands on Neon, Plan has none: the plan session runs on the subscription, so the gate stays
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--stage", "build", "--source"])),
        "antigravity"
    );
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--stage", "plan", "--source"])),
        "subscription"
    );
    assert!(!SettingsLine::lane_off_subscription(&t, "tools"));
    // an order with Neon in the Plan too: every stage starts on Antigravity until Neon's pool rests
    let order = ["antigravity gemini-4-neon", "subscription"];
    fs::write(
        state.join("sources.json"),
        json!({"plan": order, "build": order, "excluded": {}}).to_string(),
    )
    .unwrap();
    assert!(SettingsLine::lane_off_subscription(&t, "tools"));
    let now = Timestamp::now();
    Pool::Gemini.rest(&state, now.as_second() + 3600, now);
    assert!(!SettingsLine::lane_off_subscription(&t, "tools"));
}

#[test]
fn a_lane_is_off_the_gate_when_the_first_source_that_runs_is_not_the_subscription() {
    // 2026-11-22: the Claude week 100 %, the Gemini week at 9 %, Argon at 100 %, the credit on from 16:03: every runner waited
    let t = tools("lane-off-subscription");
    let state = t.join("state");
    let order = [
        "api",
        "antigravity gemini-4-neon",
        "antigravity gemini-4-argon",
        "subscription",
    ];
    fs::write(
        state.join("sources.json"),
        json!({"plan": order, "build": order, "excluded": {}}).to_string(),
    )
    .unwrap();
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let now = Timestamp::now();
    Pool::Gemini.rest(&state, now.as_second() + 3600, now);
    assert!(
        SettingsLine::lane_off_subscription(&t, "tools"),
        "Argon runs: the Claude week is not asked"
    );
    fs::write(state.join("api-key.on"), "x").unwrap();
    assert!(
        SettingsLine::lane_off_subscription(&t, "tools"),
        "the credit is before Argon and runs: the Claude week is not asked"
    );
    let used = Timestamp::now() - Duration::from_secs(600);
    fs::write(
        state.join("api-credit.json"),
        json!({"used_up_at": used.to_string()}).to_string(),
    )
    .unwrap();
    Pool::Argon.rest(&state, now.as_second() + 3600, now);
    assert!(
        !SettingsLine::lane_off_subscription(&t, "tools"),
        "the credit is used up and every pool rests: only the subscription is left"
    );
}

#[test]
fn review_source_follows_the_plan_order_and_its_exclusions() {
    let t = tools("review-source-excluded");
    let state = t.join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    // the review follows the Plan order: Neon in it runs on Antigravity, Neon excluded there leaves the subscription
    let neon = json!({"plan": ["antigravity gemini-4-neon", "subscription"], "build": ["antigravity gemini-4-neon", "subscription"], "excluded": {}});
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
    let excluded = json!({"plan": ["antigravity gemini-4-neon", "subscription"], "build": ["antigravity gemini-4-neon", "subscription"], "excluded": {"antigravity": ["gemini-4-neon"]}});
    fs::write(state.join("sources.json"), excluded.to_string()).unwrap();
    assert_eq!(
        SettingsLine::at(&t, &words(&["tools", "--stage", "review", "--source"])),
        "subscription"
    );
    assert!(!SettingsLine::lane_off_subscription(&t, "tools"));
    // --size picks that size's review model, Fable's too: each maps to Neon
    fs::write(state.join("sources.json"), neon.to_string()).unwrap();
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
    assert_eq!(line_of("plan", "XL", Value::Null), "fable high off"); // no bySize: the defaults
    assert_eq!(line_of("build", "XL", Value::Null), "sonnet xhigh off");
    assert_eq!(
        line_of("plan", "XL", json!({"XL": "high"})),
        "fable high off"
    ); // an old flat map: the Plan row
    assert_eq!(
        line_of("build", "XL", json!({"XL": "high"})),
        "sonnet xhigh off"
    );
    assert_eq!(
        line_of("build", "S", json!({"build": {"S": "x"}})),
        "sonnet medium off"
    ); // a bad cell: its default
    assert_eq!(
        line_of("build", "L", json!({"build": {"L": "max"}})),
        "sonnet max off"
    );
    assert_eq!(
        line_of("plan", "L", json!({"build": {"L": "max"}})),
        "fable high off"
    ); // the other row as it is
    assert_eq!(line_of("plan", "", Value::Null), "opus high off"); // no size said: M's
    assert_eq!(line_of("build", "", Value::Null), "sonnet medium off");
    // a set effort stays; "default" is said only to a caller that passes none; another lane has its own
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
    assert_eq!(said(&[""], &x), "x xhigh off"); // a loop from before: claude takes no --effort default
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
    assert_eq!(job(&["--job", "docsweep"], &own, ON), "opus medium off"); // by-size is not a job effort: M's cell of Build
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
    // a job with no key falls back to the feature runner's line for the stage it borrowed
    let app = json!({"": {"plan": {"model": "haiku", "effort": "by-size"}, "build": {"model": "opus", "effort": "low"}, "source": "antigravity"}, "bySize": {"plan": {"M": "max"}}});
    assert_eq!(job(&["--job", "doctor"], &app, ON), "haiku max off");
    assert_eq!(job(&["--job", "docsweep"], &app, ON), "opus low off");
    assert_eq!(job(&["--job", "triage", "--source"], &app, ON), "api"); // a job with no key reads Order, not the lane's pick
    assert_eq!(job(&["--job", "nobody"], &app, ON), "opus low off"); // no job of that name: the lane's build line
    let cloud = json!({"": {"source": "moon", "cloud": true}, "groom": {"source": "cloud"}});
    assert_eq!(
        [
            job(&["--job", "doctor", "--source"], &cloud, ON),
            job(&["--job", "groom", "--source"], &cloud, ON)
        ],
        ["api", "subscription"]
    ); // no key reads Order, not the lane's old cloud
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
    // the cloud left the sources: a stored cloud, or the old cloud true, reads as the subscription
    let stored = json!({"tools": {"source": "cloud"}, "bugs": {"source": "api"}});
    assert_eq!(
        ["tools", "bugs"].map(|lane| source(lane, &stored, ON)),
        ["subscription", "api"]
    );
    let old =
        json!({"tools": {"cloud": true}, "bugs": {"cloud": "yes"}, "testfix": {"cloud": false}});
    assert_eq!(
        ["tools", "bugs", "testfix", ""].map(|lane| source(lane, &old, ON)),
        ["subscription", "api", "api", "api"]
    );

    // Antigravity counts while its switch is on and no wait of the pool is ahead; the Gemini pool rests apart from the Claude one
    let t = tools("source");
    let state = t.join("state");
    fs::write(state.join("sessions.json"), picks.to_string()).unwrap();
    let asked = words(&["tools", "--source"]);
    assert_eq!(SettingsLine::at(&t, &asked), "subscription");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    assert_eq!(SettingsLine::at(&t, &asked), "antigravity");
    let now = Timestamp::now();
    assert!(Pool::Gemini.rest(&state, now.as_second() + 3600, now)); // the first to say it
    assert!(!Pool::Gemini.rest(&state, now.as_second() + 60, now)); // a wait was ahead: the later one stays
    assert_eq!(
        fs::read_to_string(state.join("antigravity-gemini-until")).unwrap(),
        format!("{}\n", now.as_second() + 3600)
    );
    assert_eq!(
        [Pool::Gemini, Pool::Claude].map(|pool| pool.ready(&state, now)),
        [false, true]
    );
    assert_eq!(SettingsLine::at(&t, &asked), "subscription"); // Neon's pool rests and the Build order has no other
                                                              // the misses in a row are counted for each pool, and an answer or a rest ends the run
    assert_eq!(
        [
            Pool::Claude.missed(&state),
            Pool::Claude.missed(&state),
            Pool::Gemini.missed(&state)
        ],
        [1, 2, 1]
    );
    Pool::Claude.no_miss(&state);
    assert_eq!(Pool::Claude.missed(&state), 1);
    Pool::Claude.rest(&state, now.as_second() + 60, now);
    assert!(!state.join("antigravity-misses").exists());

    // a wait until Wed 11 Nov 02:17 ends at Sat 7 Nov 02:49 when the quota read shows Gemini Models at 100 % left; a spent pool keeps its wait
    let stale = tools("stale").join("state");
    fs::write(stale.join("antigravity.on"), "x").unwrap();
    let wait = |name: &str, written: &str| {
        fs::write(
            stale.join(name),
            format!("{}\n", seconds("2026-11-11T02:17:00Z")),
        )
        .unwrap();
        let file = fs::File::options()
            .write(true)
            .open(stale.join(name))
            .unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(seconds(written) as u64))
            .unwrap();
    };
    wait("antigravity-gemini-until", "2026-11-06T13:36:00Z");
    wait("antigravity-until", "2026-11-06T13:36:00Z");
    let out = "Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-13T16:41:42Z\nGemini Models\tWeekly Limit Remaining\t100%\t2026-11-14T00:54:15Z\n";
    fs::write(
        stale.join(".progress-quota.json"),
        json!({"at": seconds("2026-11-07T02:48:00Z"), "ok": true, "out": out}).to_string(),
    )
    .unwrap();
    let at_0249: Timestamp = "2026-11-07T02:49:00Z".parse().unwrap();
    assert_eq!(
        [
            Pool::Gemini.ready(&stale, at_0249),
            Pool::Claude.ready(&stale, at_0249)
        ],
        [true, false]
    );
    assert_eq!(
        [
            stale.join("antigravity-gemini-until").exists(),
            stale.join("antigravity-until").exists()
        ],
        [false, true]
    );
    // a wait written after the quota read stays, and so does one under an old read
    wait("antigravity-gemini-until", "2026-11-07T02:48:30Z");
    assert!(!Pool::Gemini.ready(&stale, at_0249));
    wait("antigravity-gemini-until", "2026-11-06T13:36:00Z");
    assert!(!Pool::Gemini.ready(&stale, "2026-11-07T03:08:00Z".parse().unwrap()));
    // the read is 20 minutes old by now
}

#[test]
fn argon_rests_and_counts_its_misses_apart_from_the_other_pools() {
    let t = tools("argon-rest");
    let state = t.join("state");
    let now = Timestamp::now();
    assert!(Pool::Argon.rest(&state, now.as_second() + 3600, now));
    assert_eq!(
        fs::read_to_string(state.join("antigravity-argon-until")).unwrap(),
        format!("{}\n", now.as_second() + 3600)
    );
    assert!(
        !state.join("antigravity-until").exists()
            && !state.join("antigravity-gemini-until").exists()
    );
    // the misses in a row are counted for Argon on their own
    assert_eq!(
        [
            Pool::Argon.missed(&state),
            Pool::Argon.missed(&state),
            Pool::Gemini.missed(&state),
            Pool::Claude.missed(&state)
        ],
        [1, 2, 1, 1]
    );
    assert_eq!(
        fs::read_to_string(state.join("antigravity-argon-misses")).unwrap(),
        "2\n"
    );
}

#[test]
fn an_old_file_and_the_ids_read_the_same() {
    // a lane from before the split: its model for the build, effort by size; "default" there is Sonnet
    let old = json!({"tools": {"model": "opus", "effort": "low", "workflows": true}, "bugs": {"model": "default", "effort": "max"}});
    assert_eq!(
        said(&["tools", "--stage", "build", "--size", "S"], &old),
        "opus medium on"
    );
    assert_eq!(said(&["tools", "--stage", "plan"], &old), "opus high on");
    assert_eq!(
        said(&["bugs", "--stage", "build"], &old),
        "sonnet medium off"
    );
    // sessions.json is read by the id or the old key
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
        ["opus high off", "opus high off", "opus high off"]
    );
    assert_eq!(review("S", &none), "opus high off"); // a size with no review: M's
    assert_eq!(
        said(&["tools", "--stage", "review"], &none),
        "opus high off"
    );
    // a saved cell wins, one cell at a time; another stage's row is as it was
    let saved = json!({"bySize": {"review": {"L": {"model": "opus", "effort": "xhigh"}, "XL": {"effort": "max"}}}});
    assert_eq!(
        [
            review("L", &saved),
            review("XL", &saved),
            review("M", &saved)
        ],
        ["opus xhigh off", "opus max off", "opus high off"]
    );
    assert_eq!(
        said(&["tools", "--stage", "build", "--size", "L"], &saved),
        "sonnet high off"
    );
    // a saved Sonnet or Haiku is not a review model: the cell's default
    let cheap = json!({"bySize": {"review": {"M": {"model": "sonnet"}, "L": {"model": "haiku"}}}});
    assert_eq!(
        [review("M", &cheap), review("L", &cheap)],
        ["opus high off", "opus high off"]
    );
}

#[test]
fn a_rest_ending_at_the_same_time_is_said_once_even_after_its_wait_was_cleared() {
    let state = tools("said-once").join("state");
    let now = Timestamp::now();
    let until = now.as_second() + 3600;
    assert!(Pool::Gemini.rest(&state, until, now));
    fs::remove_file(Pool::Gemini.wait_file(&state)).unwrap();
    assert!(!Pool::Gemini.rest(&state, until, now));
    fs::remove_file(Pool::Gemini.wait_file(&state)).unwrap();
    assert!(Pool::Gemini.rest(&state, until + 60, now));
}
