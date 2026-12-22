use prw_answers::updates::UpdateStatus;
use prw_types::clock;
use serde_json::{json, Value};

use crate::panel::Panel;

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn quiet() -> Value {
    json!({
        "configured": true, "loading": false, "repos": [], "myPrs": [],
        "watcher": {"off": null, "paused": null, "interval": 60, "checking": false, "lastEnd": "2026-11-23T11:58:40Z",
            "lastFinished": "2026-11-23T11:58:40Z", "notify": true, "pauseNote": null, "elsewhere": false, "steps": {}},
        "health": {"level": "green", "kind": "ok", "text": "OK", "detail": ""},
        "errors": {"open": 0, "worst": null}, "autoReview": {"enabled": true}, "autoRebase": {"on": false},
        "mineReview": {"on": true}, "update": {"version": "v1.261.16", "behind": 0}, "configProblem": null, "github": null,
    })
}

fn bar(answer: &Value) -> Value {
    let update = UpdateStatus::from_json(&answer["update"]);
    serde_json::to_value(Panel::of_typed(answer, &update, now(), true)).unwrap()
}

fn step(key: &str, name: &str, state: &str, seconds: f64, summary: &str) -> Value {
    json!({"key": key, "name": name, "state": state, "seconds": seconds, "summary": summary, "lines": [], "atOnce": null})
}

fn round(ended: Option<&str>, steps: &[Value]) -> Value {
    json!({"startedAt": "2026-11-23T11:58:02Z", "endedAt": ended, "steps": steps})
}

#[test]
fn the_version_is_the_one_this_copy_runs() {
    assert_eq!(bar(&quiet())["version"], "v1.261.16");
    let mut none = quiet();
    none["update"] = Value::Null;
    assert_eq!(bar(&none)["version"], "");
}

#[test]
fn a_pause_from_before_leaves_a_note_that_offers_the_old_interval_while_manual() {
    assert!(bar(&quiet())["pauseNote"].is_null(), "no pause: no note");
    let mut paused = quiet();
    paused["watcher"]["pauseNote"] = json!({"interval": 300});
    paused["watcher"]["manual"] = json!(true);
    let note = &bar(&paused)["pauseNote"];
    assert_eq!(
        note["text"],
        "Pause is now Manual: press Check now, or pick 5 min to check by itself again."
    );
    assert_eq!(
        note["back"],
        json!({"seconds": 300, "text": "Back to 5 min"})
    );

    paused["watcher"]["manual"] = json!(false);
    assert!(
        bar(&paused)["pauseNote"]["back"].is_null(),
        "the interval is back already: only OK"
    );
    paused["watcher"]["manual"] = json!(true);
    paused["watcher"]["pauseNote"] = json!({"interval": 7});
    assert!(bar(&paused)["pauseNote"]["back"].is_null(), "a preset only");
}

#[test]
fn the_banner_is_one_line_for_the_worst_thing() {
    assert!(bar(&quiet())["banner"].is_null());

    let mut typo = quiet();
    typo["configProblem"] = json!({"text": "config.json line 4: expected a comma", "hasBackup": true, "path": "/x/config.json"});
    typo["watcher"]["elsewhere"] = json!({"where": "from the other copy"});
    let banner = &bar(&typo)["banner"];
    assert_eq!(
        banner["text"],
        "config.json line 4: expected a comma · using the last good settings until it reads again."
    );
    assert_eq!(banner["detail"], "Undo last save is there");
    assert_eq!(banner["button"], "settings");
    assert_eq!(banner["tone"], "red", "a typo outranks the other copy");

    typo["configProblem"] = Value::Null;
    let banner = &bar(&typo)["banner"];
    assert_eq!(
        banner["text"],
        "The watcher runs from the other copy, with its settings, not this copy."
    );
    assert_eq!(
        (banner["button"].as_str(), banner["tone"].as_str()),
        (Some("take"), Some("amber"))
    );
}

#[test]
fn github_that_cannot_be_reached_is_amber_and_a_login_that_is_gone_is_red() {
    let mut offline = quiet();
    offline["github"] = json!({"kind": "offline", "hosts": ["github.acme.test"], "since": "2026-11-23T11:30:00Z",
        "every": true, "repos": [], "detail": "dial tcp: no route", "asOf": null});
    let banner = bar(&offline)["banner"].clone();
    assert_eq!(
        banner["text"],
        format!(
            "Can't reach github.acme.test from this Mac since {} · check the VPN or the network",
            clock::when(clock::parse("2026-11-23T11:30:00Z").unwrap(), now())
        )
    );
    assert_eq!(
        (banner["tone"].as_str(), banner["detail"].as_str()),
        (Some("amber"), Some("dial tcp: no route"))
    );
    assert!(banner["button"].is_null());

    let mut auth = quiet();
    auth["github"] = json!({"kind": "auth", "every": false, "repos": ["api", "web"], "detail": ""});
    let banner = &bar(&auth)["banner"];
    assert_eq!(banner["text"], "GitHub is not signed in for api, web");
    assert_eq!(banner["tone"], "red");
}

#[test]
fn rate_and_pause_banners_show_when_checks_go_on_in_amber() {
    let mut rate = quiet();
    rate["github"] = json!({
        "kind": "rate", "every": false, "repos": ["orders"], "detail": "",
        "until": "2026-11-23T14:41:00Z", "asOf": "2026-11-23T11:58:00Z"
    });
    let banner = bar(&rate)["banner"].clone();
    assert_eq!(
        banner["text"],
        "GitHub's rate limit used up for orders · checks go on at 14:41 · cards as of 11:58"
    );
    assert_eq!(banner["tone"], "amber");

    let mut rate_no_time = quiet();
    rate_no_time["github"] = json!({
        "kind": "rate", "every": false, "repos": ["orders"], "detail": "", "asOf": null
    });
    assert_eq!(
        bar(&rate_no_time)["banner"]["text"],
        "GitHub's rate limit used up for orders · the checks go on once it resets"
    );

    let mut pause = quiet();
    pause["github"] = json!({
        "kind": "pause", "every": false, "repos": ["orders"], "detail": "",
        "until": "2026-11-23T14:41:00Z", "asOf": "2026-11-23T11:58:00Z"
    });
    let banner = bar(&pause)["banner"].clone();
    assert_eq!(
        banner["text"],
        "GitHub asks for a pause for orders · checks go on at 14:41 · cards as of 11:58"
    );
    assert!(!banner["text"].as_str().unwrap().contains("used up"));
    assert_eq!(banner["tone"], "amber");
}

#[test]
fn the_check_says_its_last_round_its_steps_and_when_the_next_is() {
    let mut done = quiet();
    done["watcher"]["steps"] = round(
        Some("2026-11-23T11:58:40Z"),
        &[
            step("github", "Read GitHub", "done", 11.0, "9 repos, 19 PRs"),
            step("act", "Act on each PR", "done", 5.0, ""),
        ],
    );
    let check = &bar(&done)["check"];
    let (start, end) = (
        clock::parse("2026-11-23T11:58:02Z").unwrap(),
        clock::parse("2026-11-23T11:58:40Z").unwrap(),
    );
    assert_eq!(check["head"][0], "Last check");
    assert_eq!(
        check["head"][1],
        format!(
            "{} – {} · 38 s",
            clock::local_time(start),
            clock::local_time(end)
        )
    );
    assert_eq!(check["steps"][0]["name"], "Read GitHub");
    assert_eq!(check["steps"][0]["summary"], "9 repos, 19 PRs");
    assert_eq!(
        check["foot"],
        format!(
            "Next check {} · 1 min between checks",
            clock::local_time(end + 60)
        )
    );
}

#[test]
fn a_check_that_runs_says_so_and_manual_says_only_check_now_checks() {
    let mut running = quiet();
    running["watcher"]["checking"] = json!(true);
    running["watcher"]["steps"] = round(None, &[step("github", "Read GitHub", "running", 0.0, "")]);
    let check = &bar(&running)["check"];
    assert_eq!(check["head"][0], "This check");
    assert!(
        check["head"][1]
            .as_str()
            .unwrap()
            .ends_with("· 118 s so far"),
        "{check}"
    );

    let mut manual = quiet();
    manual["watcher"]["interval"] = json!(0);
    manual["watcher"]["steps"] = round(
        Some("2026-11-23T11:58:40Z"),
        &[step("github", "Read GitHub", "done", 11.0, "")],
    );
    assert_eq!(
        bar(&manual)["check"]["foot"],
        "Manual: only Check now checks"
    );

    let never = bar(&quiet());
    assert_eq!(never["check"]["head"], json!(["No check yet", ""]));
    assert_eq!(never["check"]["steps"], json!([]));
}

#[test]
fn each_repo_line_of_the_read_step_carries_its_bar_on_the_time_axis() {
    let mut done = quiet();
    let mut read = step("github", "Read GitHub", "done", 3.0, "2 repos, 2 PRs");
    read["lines"] = json!([{"text": "api: 1 PR · 2.0 s", "amber": false}, {"text": "web: 1 PR · 1.0 s", "amber": false}]);
    read["repos"] = json!([
        {"name": "api", "start": clock::stamp_ms(1_000), "end": clock::stamp_ms(3_000), "slow": false},
        {"name": "web", "start": clock::stamp_ms(3_000), "end": clock::stamp_ms(5_000), "slow": true},
    ]);
    done["watcher"]["steps"] = round(Some("2026-11-23T11:58:40Z"), &[read]);
    let lines = &bar(&done)["check"]["steps"][0]["lines"];
    assert_eq!(
        lines[0]["bar"],
        json!({"from": 0.0, "to": 0.5, "slow": false})
    );
    assert_eq!(
        lines[1]["bar"],
        json!({"from": 0.5, "to": 1.0, "slow": true})
    );
}

#[test]
fn provider_note_says_the_new_provider_is_signed_in_and_names_the_default() {
    let mut with_note = quiet();
    with_note["providerNote"] = json!({"other": "Antigravity", "default": "Claude Code"});
    assert_eq!(
        bar(&with_note)["providerNote"],
        json!({"text": "Antigravity is signed in too. New sessions still run on Claude Code."})
    );
    assert!(bar(&quiet())["providerNote"].is_null());
}

#[test]
fn cli_source_forwards_label_and_hover_and_defaults_empty() {
    assert_eq!(
        bar(&quiet())["cliSource"],
        json!({"label": "", "hover": []})
    );
    let mut with_source = quiet();
    with_source["cliSource"] = json!({
        "label": "Claude Code + Antigravity",
        "hover": ["Review: Antigravity, gemini-4-neon", "Fix: Claude Code, default model"],
    });
    assert_eq!(
        bar(&with_source)["cliSource"],
        json!({
            "label": "Claude Code + Antigravity",
            "hover": ["Review: Antigravity, gemini-4-neon", "Fix: Claude Code, default model"],
        })
    );
}

fn unreachable(interval: i64, paused: Value) -> Value {
    let mut down = quiet();
    down["watcher"]["interval"] = json!(interval);
    down["watcher"]["paused"] = paused;
    down
}

fn next_try(at: Option<&str>) -> Value {
    json!({"since": "2026-11-23T11:50:00Z", "text": "x", "waitingFor": ["GitHub"], "next": at})
}

#[test]
fn while_github_cannot_be_reached_the_next_check_is_the_next_try() {
    let down = unreachable(300, next_try(Some("2026-11-23T12:07:00Z")));
    assert_eq!(
        bar(&down)["check"]["foot"],
        "Next check 12:07 · 5 min between checks"
    );

    let up = unreachable(300, Value::Null);
    assert_eq!(
        bar(&up)["check"]["foot"],
        "Next check 12:03 · 5 min between checks"
    );
}

#[test]
fn after_hours_the_foot_shows_the_next_try_only_while_paused() {
    let mut night = unreachable(60, next_try(Some("2026-11-23T12:07:00Z")));
    night["watcher"]["afterHours"] =
        json!({"every": 3600, "next": "2026-11-23T12:58:00Z", "from": "08:00"});
    assert_eq!(
        bar(&night)["check"]["foot"],
        "Next check 12:07 · 1 h between checks"
    );

    night["watcher"]["paused"] = Value::Null;
    assert_eq!(
        bar(&night)["check"]["foot"],
        "Next check 12:58 · 1 h between checks"
    );
}

#[test]
fn in_manual_a_pause_names_no_next_check() {
    assert_eq!(
        bar(&unreachable(0, next_try(None)))["check"]["foot"],
        "Manual: only Check now checks"
    );
}
