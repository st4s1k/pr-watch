// /progress as a Rust command (the item "/progress is a Rust command", part 14): `prw-dev progress <tools> [flags]` on
// three saved state folders (tests/progress/: a normal day, builds waiting for room, a paused lane with parked items) prints
// the lines node printed on them, kept as files; and the look it keeps, its flags and what it says when it cannot read.
// The binary runs on a copy of each folder with ps, tmux, the clock and Claude's home stood in (common/progress.rs).
mod common;
use common::Case;
use std::fs;

#[test]
fn each_case_prints_nodes_lines() {
    for name in ["day", "room", "parked"] {
        let case = Case::new(name);
        assert_eq!(case.lines(&["--peek"]), case.expected(), "{name}");
    }
}

#[test]
fn peek_leaves_the_look() {
    let parked = Case::new("parked"); // it keeps a look: 10:30
    parked.lines(&["--peek"]);
    assert_eq!(
        fs::read_to_string(parked.path().join("state/.progress-seen")).unwrap(),
        "2026-10-31T10:30\n"
    );
    let day = Case::new("day"); // it keeps none
    day.lines(&["--peek"]);
    assert!(!day.path().join("state/.progress-seen").exists());
}

#[test]
fn without_peek_the_look_moves() {
    let day = Case::new("day");
    day.lines(&[]);
    assert_eq!(
        fs::read_to_string(day.path().join("state/.progress-seen")).unwrap(),
        "2026-10-31T16:08"
    );
    let parked = Case::new("parked");
    parked.lines(&[]);
    assert_eq!(
        fs::read_to_string(parked.path().join("state/.progress-seen")).unwrap(),
        "2026-10-31T11:30"
    );
}

/// The first lines of what it printed: the header, a blank line and Released's lines
fn released(case: &Case, args: &[&str]) -> Vec<String> {
    case.lines(args)
        .lines()
        .skip(2)
        .take_while(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

#[test]
fn since_and_all_change_released() {
    let day = Case::new("day");
    assert_eq!(
        released(&day, &["--peek"])[0],
        "Released today: 5 (v1.105.9 to v1.106.3); the last three:"
    );
    let since = released(&day, &["--peek", "--since", "2026-10-31T15:00"]);
    assert_eq!(since[0], "Released since 15:00: 3 (v1.106.1 to v1.106.3):");
    assert_eq!(since.len(), 4, "three releases, three lines");
    assert_eq!(
        released(&day, &["--peek", "--all"])[0],
        "Released since 04:08: 5 (v1.105.9 to v1.106.3); the last three:"
    );
    let yesterday = released(&day, &["--peek", "--since", "2026-10-30T20:00"]);
    assert_eq!(
        yesterday[0],
        "Released since yesterday 20:00: 6 (v1.105.8 to v1.106.3); the last three:"
    );
}

#[test]
fn a_long_title_is_cut() {
    let case = Case::new("parked");
    let lines = case.lines(&["--peek"]);
    assert!(
        lines.lines().all(|l| l.chars().count() <= 100),
        "a line is at most 100 columns"
    );
    let long = lines
        .lines()
        .find(|l| l.contains("the week chart keeps a day"))
        .expect("the long title's line");
    assert!(long.ends_with("…\":"), "its title is cut with …: {long}");
    let proof = lines
        .lines()
        .find(|l| l.contains("It failed twice"))
        .expect("its proof");
    assert!(proof.ends_with('…'), "its proof is cut too: {proof}");
}

#[test]
fn no_usage_line_says_unknown_usage() {
    let case = Case::new("day").with_no_plan(); // no login, and no calibration to estimate from
    fs::remove_file(case.path().join("usage/usage-calibration.json")).unwrap();
    let lines = case.lines(&["--peek"]);
    assert!(
        lines.contains("\nUsage\n  unknown usage: no calibration"),
        "{lines}"
    );
    assert!(
        lines.starts_with("PR Watch dev · 16:08\n"),
        "the rest goes on"
    );
}

#[test]
fn a_typo_says_how_and_reads_nothing() {
    let case = Case::new("day");
    let out = case.run(&["--peak", "stray"]);
    assert_eq!(out.status.code(), Some(2));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.starts_with("usage: prw-dev run progress [--since ISO|--all] [--peek] [--json]"),
        "{said}"
    );
    assert!(out.stdout.is_empty(), "nothing is printed");
    assert!(
        !case.path().join("state/.progress-seen").exists(),
        "no look is kept"
    );
    let kept = |c: &Case| fs::read_to_string(c.path().join("state/.progress-usage")).ok();
    assert_eq!(
        kept(&case),
        kept(&Case::new("day")),
        "nothing is read, nothing fetched or asked"
    );
}

#[test]
fn a_failed_fetch_is_said() {
    let case = Case::new("day");
    common::git(
        case.path().parent().unwrap(),
        "2026-10-31T16:00:00",
        &["remote", "add", "origin", "/no/such/repo"],
    ); // it cannot be fetched
    let out = case.run(&["--peek"]);
    assert!(
        String::from_utf8_lossy(&out.stderr).starts_with("git fetch failed: git: exit 128"),
        "said on stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        case.expected(),
        "the lines go on"
    );
}

/// What `--json` prints: the names the health check and the error watch read
fn json(name: &str) -> serde_json::Value {
    let out = Case::new(name).run(&["--json", "--peek"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON")
}

#[test]
fn json_has_the_names_the_runner_reads() {
    let d = json("room");
    assert_eq!(
        (
            d["runner"]["running"].clone(),
            d["runner"]["stopped"].clone(),
            d["building"].clone()
        ),
        (
            true.into(),
            serde_json::Value::Null,
            serde_json::Value::Null
        )
    );
    assert_eq!(d["queue"], serde_json::json!({"count": 2}));
    let bugs = &d["bugs"];
    assert_eq!(
        bugs["building"],
        serde_json::json!({"item": "Fix the stage line's circles"})
    );
    assert_eq!(
        d["tools"]["runner"],
        serde_json::json!({"running": false, "state": "off", "item": "", "stopped": null})
    );
    assert!(d["tools"]["flight"].is_null());
    for gone in [
        "now",
        "usage",
        "api_credit",
        "antigravity_on",
        "antigravity_until",
        "settings",
        "sessions",
    ] {
        assert!(
            d.get(gone).is_none(),
            "{gone} is read from the typed read, never from here"
        );
    }
    let day = json("day");
    assert_eq!(
        day["bugs"]["runner"],
        serde_json::json!({"running": true, "stopped": null})
    );
    assert_eq!(day["bugs"]["queue"]["count"], 12);
    assert_eq!(
        (
            day["testfix"]["queue"]["count"].clone(),
            day["refactor"]["queue"]["count"].clone(),
            day["queue"]["count"].clone()
        ),
        (3.into(), 2.into(), 10.into())
    ); // the dev health check reads these
    assert_eq!(day["tools"]["queue"]["count"], 4);
    assert_eq!(day["tools"]["runner"]["item"], "The groom runs once a day");
    assert_eq!(day["tools"]["flight"]["stage"], "build");
}

#[test]
fn the_room_case_gives_each_runner_its_figures() {
    let want: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(common::source("room").join("room.json")).unwrap(),
    )
    .unwrap();
    let d = Case::new("room").read(); // the typed read the gate takes, made in this process
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        let (figures, claim) = prw_dev::loops::gate::GateAsk::room(
            &d,
            lane,
            &serde_json::json!({}),
            jiff::Timestamp::now(),
        );
        assert_eq!(serde_json::json!(figures), want[lane]["args"], "{lane}"); // the figures node's gate gave on it, kept as a file
        let claim = claim.map_or(
            serde_json::Value::Null,
            |c| serde_json::json!({"title": c.title, "cost": c.cost}),
        );
        assert_eq!(claim, want[lane]["claim"], "{lane}");
    }
}

#[test]
fn json_has_what_is_not_applied_and_what_is_stuck() {
    let d = json("parked");
    assert_eq!(
        d["not_applied"][0],
        serde_json::json!({"time": "2026-10-31 09:15", "lane": "", "text": "not queued: a title with no size tag"})
    );
    assert_eq!(d["not_applied"][1]["lane"], "bugs");
    assert!(
        d["stuck"].as_array().is_some_and(|rows| rows
            .iter()
            .all(|r| r["key"].is_string() && r["tone"].is_string() && r["what"].is_string())),
        "{}",
        d["stuck"]
    );
}

#[test]
fn the_watchdog_off_is_a_stuck_row_for_the_error_watch_only_while_the_runner_runs() {
    let rows = |case: Case| {
        let out = case.run(&["--json", "--peek"]);
        let d: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
        d["stuck"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["key"].as_str().unwrap().to_string(),
                    r["tone"].as_str().unwrap().to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    let off = ("watchdog-off".to_string(), "warning".to_string());
    assert_eq!(
        rows(Case::new("room").with_ps(|l| !l.contains("prw-dev run watch"))),
        std::slice::from_ref(&off)
    );
    assert!(!rows(Case::new("room")).contains(&off), "it runs");
    // no runner runs: no alarm for the watchdog (the runners are the news)
    assert!(!rows(
        Case::new("room")
            .with_ps(|l| !l.contains("prw-dev run watch") && !l.contains("prw-dev run loop"))
    )
    .contains(&off));
}

#[test]
fn the_tools_item_spent_is_its_session_s_cost_and_all_of_its_cost_in_its_check_with_no_session() {
    let spent = |stage: &str| {
        let case = Case::new("room"); // two finished builds: an item is expected to cost 0.9
        case.tools.item(
            "tools",
            "tools-one",
            serde_json::json!({"title": "The tools item."}),
        );
        case.tools.file(
            "state/tools-flight.json",
            &serde_json::json!({"item": "The tools item", "stage": stage}).to_string(),
        );
        let row = prw_dev::read::queue(&case.read(), "tools").rows.remove(0);
        (row.title, row.building, row.cost, row.spent)
    };
    assert_eq!(
        spent("check"),
        ("The tools item".to_string(), true, Some(0.9), Some(0.9)),
        "all of it"
    );
    assert_eq!(
        spent("build"),
        ("The tools item".to_string(), true, Some(0.9), Some(0.0)),
        "no session: nothing yet"
    );
}

#[test]
fn a_lane_with_a_start_and_no_end_builds_and_a_pause_of_another_day_says_its_day() {
    // the state of 2026-11-03 13:15: the Refactor lane started an item at 12:50 and has no flight file; two lanes were paused the day before
    let lines = Case::new("lanes").lines(&["--peek"]);
    assert!(
        lines.contains(
            "\n  Refactor Parity check, part 2: settle the unsure lines · 90 of ~12 min\n"
        ),
        "{lines}"
    );
    assert!(
        lines.contains("the bug runner by you since 10-30 12:30: it goes on at Resume"),
        "{lines}"
    );
    assert!(
        lines.contains("the runner by you since 10-30 12:30: it goes on at Resume"),
        "{lines}"
    );
}

// The runners' own red errors from the real read (errors/runner.rs takes these names): the items two runners could not
// queue in the parked case. A failed test is a stuck row too, but it is a test result, not a runner's error. It was node's
// "the runners' own errors from the board's read" in errorwatch.test.mjs
#[test]
fn the_error_watch_finds_the_runners_own_errors_in_the_parked_case() {
    let found = prw_dev::errors::runner::RunnerErrors::of(&json("parked"), &jiff::Zoned::now());
    let said: Vec<serde_json::Value> = found
        .iter()
        .map(|r| serde_json::json!([r["severity"], r["source"], r["message"]]))
        .collect();
    assert_eq!(
        said,
        [
            serde_json::json!(["error", "Runner", "not queued: a title with no size tag"]),
            serde_json::json!([
                "error",
                "Bug runner",
                "not queued: a bug that is already queued"
            ]),
        ]
    );
    assert!(found
        .iter()
        .all(|r| r["id"].as_str().unwrap().starts_with("runner-")
            && r["lane"] == "tools"
            && r["failingSince"].is_string()));
}
