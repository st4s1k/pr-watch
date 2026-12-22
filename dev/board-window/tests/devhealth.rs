use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, Zoned};
use prw_dev::control::health::{AgyTelemetry, Facts, Problem};
use prw_dev::control::holds::Holds;
use prw_dev::control::serving::Serving;
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const TOOLS: &str = "pr-watch-tools-runner";
const OFF: &str = "switched off: start turns it on";

fn now() -> Zoned {
    date(2026, 10, 28)
        .at(14, 0, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}
fn ago(minutes: i64) -> Zoned {
    now() - SignedDuration::from_mins(minutes)
}
fn stamp(minutes: i64) -> Timestamp {
    ago(minutes).timestamp()
}
fn hm(minutes: i64) -> String {
    ago(minutes).strftime("%H:%M").to_string()
}
fn at(minutes: i64, words: &str) -> String {
    format!("{} {words}", ago(minutes).strftime("%Y-%m-%d %H:%M"))
}
fn iso_seconds(minutes: i64) -> String {
    ago(minutes).strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

fn lane() -> Value {
    json!({"queue": {"count": 0}, "runner": {"running": true}, "building": null})
}
fn board() -> Value {
    let mut b = lane();
    b["bugs"] = lane();
    b["testfix"] = lane();
    b["refactor"] = lane();
    b["tools"] =
        json!({"queue": {"count": 0}, "runner": {"running": true, "item": ""}, "flight": null});
    b
}

fn world() -> Facts {
    let tmux = [
        "watchdog",
        "health",
        "queue",
        "bugs",
        "testfix",
        "tools-runner",
        "refactor",
        "tests",
        "errors",
        "refactor-2",
    ];
    Facts {
        now: now(),
        watchdog_look: Some(stamp(1)),
        up: tmux.iter().map(|n| format!("pr-watch-{n}")).collect(),
        holds: Holds::parse(""),
        stopped: false,
        restarts: BTreeSet::new(),
        lines: vec![],
        last_look: Some(stamp(60)),
        health: json!({"green": true, "at": iso_seconds(1), "failing": [], "red_since": null}),
        logs_day: "2026-10-28".into(),
        folders: ["app", "bugs", "refactor", "tests", "tools"]
            .iter()
            .map(|id| (id.to_string(), 0))
            .collect::<BTreeMap<_, _>>(),
        sessions: r#"{"refactor":{"workers":2}}"#.into(),
        board: board(),
        builds_mounted: true,
        builds_free_gb: Some(50.0),
        free_gb: 100.0,
        compiler_gone: None,
        parked: vec![],
        clone_behind: false,
        agy_telemetry: AgyTelemetry::Off,
        sources_out: None,
        serve: Serving::Answers(vec![]),
        standings: BTreeMap::new(),
    }
}
fn without(mut f: Facts, name: &str) -> Facts {
    f.up.remove(name);
    f
}
fn holding(mut f: Facts, holds: &str) -> Facts {
    f.holds = Holds::parse(holds);
    f
}
fn lines(rule: fn(&Facts) -> Vec<Problem>, f: &Facts) -> Vec<String> {
    rule(f).into_iter().map(|p| p.line).collect()
}
fn none() -> Vec<String> {
    vec![]
}

#[test]
fn a_fine_world_is_green_and_a_red_one_exits_1() {
    assert_eq!(world().answer(false), ("dev: green".to_string(), 0));
    assert_eq!(
        world().answer(true),
        (r#"{"green":true,"problems":[]}"#.to_string(), 0)
    );
    let mut red = without(world(), TOOLS);
    red.watchdog_look = Some(stamp(11));
    assert_eq!(
        red.problems().len(),
        3,
        "the watchdog, the tools runner gone, and the board showing it running"
    );
    let (text, code) = red.answer(false);
    let (json, json_code) = red.answer(true);
    assert_eq!((code, json_code), (1, 1));
    let out: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(out["green"], false);
    let said: Vec<&str> = out["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["line"].as_str().unwrap())
        .collect();
    assert_eq!(said, text.split('\n').collect::<Vec<_>>());
    let keys: Vec<usize> = ["\"rule\"", "\"what\"", "\"since\"", "\"owner\"", "\"line\""]
        .iter()
        .map(|k| json.find(k).unwrap())
        .collect();
    assert!(
        keys.windows(2).all(|w| w[0] < w[1]),
        "the keys come in node's order: {json}"
    );
    assert!(
        json.starts_with(r#"{"green":false,"problems":[{"rule":"watchdog""#),
        "{json}"
    );
}

#[test]
fn the_watchdog_gone_or_no_look_in_10_min() {
    let mut late = world();
    late.watchdog_look = Some(stamp(11));
    assert_eq!(
        lines(Facts::watchdog_looks, &late),
        [format!(
            "watchdog: no look in 10 min since {} · dev session",
            hm(11)
        )]
    );
    late.watchdog_look = Some(stamp(9));
    assert_eq!(lines(Facts::watchdog_looks, &late), none());
    assert_eq!(
        lines(
            Facts::watchdog_looks,
            &without(world(), "pr-watch-watchdog")
        ),
        ["watchdog: its session is gone · dev session"]
    );
    let mut never = world();
    never.watchdog_look = None;
    assert_eq!(
        lines(Facts::watchdog_looks, &never),
        ["watchdog: no look in 10 min · dev session"]
    );
    let mut stopped = without(world(), "pr-watch-watchdog");
    stopped.stopped = true;
    assert_eq!(lines(Facts::watchdog_looks, &stopped), none());
    let off = holding(
        without(world(), "pr-watch-watchdog"),
        &json!({"waiting": {"watchdog": OFF}}).to_string(),
    );
    assert_eq!(
        lines(Facts::watchdog_looks, &off),
        none(),
        "the maintainer's own switch-off: no problem"
    );
}

#[test]
fn a_lane_gone_is_a_problem_unless_you_stopped_it() {
    let gone = || without(world(), TOOLS);
    assert_eq!(
        lines(Facts::lanes_run, &gone()),
        ["the tools runner is not running · watchdog"]
    );
    for holds in [
        r#"{"stopped": {"tools": {"at": "2026-10-28T13:00:00", "why": ""}}}"#,
        r#"{"paused": {"tools": "2026-10-28T13:00:00"}}"#,
        r#"{"paused": {"all": "2026-10-28T13:00:00"}}"#,
        &json!({"waiting": {"tools": OFF}}).to_string(),
    ] {
        assert_eq!(
            lines(Facts::lanes_run, &holding(gone(), holds)),
            none(),
            "{holds}"
        );
    }
    let mut marked = gone();
    marked.restarts.insert(TOOLS.into());
    assert_eq!(lines(Facts::lanes_run, &marked), none(), "a restart mark");
    let mut stopped = gone();
    stopped.stopped = true;
    assert_eq!(lines(Facts::lanes_run, &stopped), none(), "STOPPED");
    let with_stop = |log: Vec<String>, stop: prw_dev::standing::Stop, minutes: i64| {
        let mut f = Facts {
            lines: log,
            ..gone()
        };
        let mut s = prw_dev::standing::Standing::new(
            "tools",
            "tools",
            prw_dev::standing::Stage::Idle,
            stamp(minutes).as_second(),
        );
        s.set_stop(stop, stamp(minutes).as_second());
        f.standings.insert("standing-tools.json".into(), s);
        f
    };
    assert_eq!(
        lines(
            Facts::lanes_run,
            &with_stop(
                vec![at(30, "[tools] the queue is empty")],
                prw_dev::standing::Stop::EmptyQueue,
                30,
            )
        ),
        none()
    );
    assert_eq!(
        lines(
            Facts::lanes_run,
            &with_stop(
                vec![at(30, "[tools] stopped (STOP file)")],
                prw_dev::standing::Stop::ByYou,
                30,
            )
        ),
        none()
    );
    let after = vec![
        at(40, "[tools] stopped (STOP file)"),
        at(30, "[tools] groomed: 5 → 3"),
        at(20, "queued: X (by hand)"),
    ];
    assert_eq!(
        lines(
            Facts::lanes_run,
            &with_stop(after.clone(), prw_dev::standing::Stop::ByYou, 40)
        ),
        none(),
        "lines after the stop"
    );
    let mut restarted = with_stop(
        [
            after,
            vec![
                at(10, "[tools] started: tools"),
                at(10, "[tools] start: Y."),
            ],
        ]
        .concat(),
        prw_dev::standing::Stop::ByYou,
        40,
    );
    restarted.standings.insert(
        "standing-tools.json".into(),
        prw_dev::standing::Standing::new(
            "tools",
            "tools",
            prw_dev::standing::Stage::Build,
            stamp(10).as_second(),
        ),
    );
    assert_eq!(
        lines(Facts::lanes_run, &restarted).len(),
        1,
        "started again, then gone"
    );
    let failed = with_stop(
        vec![at(30, "[tools] stopping: the loop failed in node (x)")],
        prw_dev::standing::Stop::Error,
        30,
    );
    assert_eq!(
        lines(Facts::lanes_run, &failed),
        [format!(
            "the tools runner is not running since {} · watchdog",
            hm(30)
        )]
    );
    let by_rule = Facts {
        holds: Holds::parse(
            r#"{"waiting": {"tools": "paused by the usage gate; looking again in 30 min"}}"#,
        ),
        ..gone()
    };
    assert_eq!(
        lines(Facts::lanes_run, &by_rule),
        ["the tools runner is not running · watchdog"],
        "a wait left by a rule is no stop of yours"
    );
    let errors = holding(
        without(world(), "pr-watch-errors"),
        r#"{"paused": {"all": "2026-10-28T13:00:00"}}"#,
    );
    assert_eq!(
        lines(Facts::lanes_run, &errors),
        ["the errors loop is not running · watchdog"],
        "a Pause never holds a loop"
    );
    let second = without(world(), "pr-watch-refactor-2");
    assert_eq!(
        lines(Facts::lanes_run, &second),
        ["worker 2 of the Refactor runner is not running · watchdog"]
    );
    assert_eq!(
        lines(
            Facts::lanes_run,
            &Facts {
                sessions: String::new(),
                ..second
            }
        ),
        none(),
        "it counts only with 2 workers"
    );
    let mut third = Facts {
        sessions: r#"{"bugs":{"workers":3}}"#.into(),
        ..world()
    };
    third.up.insert("pr-watch-bugs-2".into());
    assert_eq!(
        lines(Facts::lanes_run, &third),
        ["worker 3 of the bug runner is not running · watchdog"]
    );
}

#[test]
fn left_for_the_maintainer_after_the_last_look() {
    let left = at(20, "watchdog: the runner Build stuck 1 h (usually 13 min): left for the maintainer (the 4th in 12 h)");
    let parked = at(
        10,
        "queue folder: tools: Some item: queued → parked (plan wrong) by the runner",
    );
    let with = |log: Vec<String>| Facts {
        lines: log,
        parked: vec![("tools".into(), "Some item".into())],
        ..world()
    };
    assert_eq!(
        lines(Facts::left_for_you, &with(vec![left.clone(), parked.clone()])),
        [
            format!("watchdog: the runner Build stuck 1 h (usually 13 min): left for the maintainer (the 4th in 12 h) since {} · maintainer", hm(20)),
            format!("queue folder: tools: Some item: queued → parked (plan wrong) by the runner since {} · maintainer", hm(10)),
        ]
    );
    let seen = Facts {
        last_look: Some(stamp(5)),
        ..with(vec![left.clone(), parked.clone()])
    };
    assert_eq!(
        lines(Facts::left_for_you, &seen),
        [format!("queue folder: tools: Some item: queued → parked (plan wrong) by the runner since {} · maintainer", hm(10))],
        "the log line goes after the last look, the parked item stays"
    );
    assert_eq!(
        lines(
            Facts::left_for_you,
            &with(vec![
                left.replace("left for", "fine for"),
                parked.replace("runner", "hand")
            ])
        ),
        none()
    );
    let long = at(1, &format!("{}left for the maintainer", "x ".repeat(100)));
    assert_eq!(with(vec![long]).left_for_you()[0].what.chars().count(), 223);
    let unseen = Facts {
        last_look: None,
        ..with(vec![left])
    };
    assert_eq!(
        unseen.left_for_you()[0].since,
        hm(20),
        "no look kept: the last 2 h"
    );
    assert_eq!(
        lines(
            Facts::left_for_you,
            &Facts {
                last_look: None,
                ..with(vec![at(130, "left for the maintainer")])
            }
        ),
        none()
    );
}

#[test]
fn left_for_the_maintainer_clears_after_lane_recovery() {
    let stuck = at(
        40,
        "watchdog: the tools runner Push stuck 15 min: left for the maintainer (the 4th in 12 h)",
    );
    for recovery in [
        at(20, "[tools] pushed abc1234"),
        at(20, "[tools] start: Next item"),
        at(20, "[tools] READY abc1234 Next item"),
        at(
            20,
            "watchdog: the tools runner Push unstuck (it ran 20 min): pushed",
        ),
    ] {
        let f = Facts {
            lines: vec![stuck.clone(), recovery],
            ..world()
        };
        assert_eq!(lines(Facts::left_for_you, &f), none());
    }
    let other_lane = Facts {
        lines: vec![stuck.clone(), at(20, "[bugs] pushed abc1234")],
        ..world()
    };
    assert_eq!(
        lines(Facts::left_for_you, &other_lane),
        [format!(
            "watchdog: the tools runner Push stuck 15 min: left for the maintainer (the 4th in 12 h) since {} · maintainer",
            hm(40)
        )]
    );
}

#[test]
fn left_for_the_maintainer_deduplicates_repeated_stuck_lines() {
    let first = at(
        45,
        "watchdog: the tools runner Push stuck 15 min: left for the maintainer (the 4th in 12 h)",
    );
    let second = at(
        31,
        "watchdog: the tools runner Push stuck 29 min: left for the maintainer (the 4th in 12 h)",
    );
    let f = Facts {
        lines: vec![first, second],
        ..world()
    };
    assert_eq!(
        lines(Facts::left_for_you, &f),
        [format!(
            "watchdog: the tools runner Push stuck 29 min: left for the maintainer (the 4th in 12 h) since {} · maintainer",
            hm(31)
        )]
    );
}

#[test]
fn left_for_the_maintainer_unrecovered_stays() {
    let stuck = at(
        25,
        "watchdog: the bug runner Build stuck 1 h (usually 13 min): left for the maintainer (the 4th in 12 h)",
    );
    let f = Facts {
        lines: vec![stuck],
        ..world()
    };
    assert_eq!(
        lines(Facts::left_for_you, &f),
        [format!(
            "watchdog: the bug runner Build stuck 1 h (usually 13 min): left for the maintainer (the 4th in 12 h) since {} · maintainer",
            hm(25)
        )]
    );
}

#[test]
fn the_clone_waiting_is_left_for_you() {
    let found = Facts {
        lines: vec![at(
            5,
            "  the clone takes it later: your edits to dev/x.rs in the clone",
        )],
        clone_behind: true,
        ..world()
    }
    .left_for_you();
    assert_eq!(found.len(), 1);
}

#[test]
fn a_refactor_park_that_waits_for_the_maintainer_is_left_for_you() {
    let parked = at(10, "queue folder: refactor: Errors: x: queued → parked (waits for the maintainer: a or b?) by the runner");
    let found = Facts {
        lines: vec![parked],
        parked: vec![("refactor".into(), "Errors: x".into())],
        ..world()
    }
    .left_for_you();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].owner, "maintainer");
}

#[test]
fn the_board_agrees_with_folders_tmux_and_log() {
    assert_eq!(lines(Facts::board_agrees, &world()), none());
    let tools = |over: Value| {
        let mut f = world();
        for (k, v) in over.as_object().unwrap() {
            f.board["tools"][k] = v.clone();
        }
        f
    };
    let mut off = tools(json!({"queue": {"count": 31}}));
    off.folders.insert("tools".into(), 32);
    assert_eq!(
        lines(Facts::board_agrees, &off),
        ["board: the tools runner shows 31 waiting, its folder holds 32 · tools"]
    );
    assert_eq!(
        lines(Facts::board_agrees, &without(world(), TOOLS)),
        ["board: the tools runner shows running, its session is not running · tools"]
    );
    assert_eq!(
        lines(
            Facts::board_agrees,
            &tools(json!({"runner": {"running": false}}))
        ),
        ["board: the tools runner shows not running, its session is running · tools"]
    );
    let mut flying = tools(json!({"queue": {"count": 31}, "flight": {}}));
    flying.folders.insert("tools".into(), 32);
    assert_eq!(lines(Facts::board_agrees, &flying), none());
    flying.board["tools"]["flight"] = Value::Null;
    assert_eq!(lines(Facts::board_agrees, &flying).len(), 1);
    let mut restarting = without(world(), TOOLS);
    restarting.restarts.insert(TOOLS.into());
    assert_eq!(
        lines(Facts::board_agrees, &restarting),
        none(),
        "a restart that waits counts as running"
    );
    let started = vec![
        at(50, "[tools] start: First one."),
        at(40, "[tools] start: Second one."),
    ];
    let building = |item: &str| Facts {
        lines: started.clone(),
        ..tools(json!({"runner": {"running": true, "item": item}}))
    };
    assert_eq!(lines(Facts::board_agrees, &building("Second one")), none());
    assert_eq!(
        lines(Facts::board_agrees, &building("First one")),
        ["board: the tools runner shows building \"First one\", the log's last start is \"Second one\" · tools"]
    );
    let mut bug = Facts {
        lines: vec![at(5, "[bugs] start: A bug.")],
        ..world()
    };
    bug.board["bugs"]["building"] = json!({"item": "A bug"});
    assert_eq!(lines(Facts::board_agrees, &bug), none());
    let mut feature = Facts {
        lines: vec![at(5, "start: An item (while the item before is tested)")],
        ..world()
    };
    feature.board["building"] = json!({"item": "An item"});
    assert_eq!(lines(Facts::board_agrees, &feature), none());
    feature.lines = vec![at(5, "start: An item")];
    assert_eq!(
        lines(Facts::board_agrees, &feature),
        none(),
        "without the words after it too"
    );
    let mut missing = world();
    missing.board["bugs"] = Value::Null;
    assert_eq!(
        lines(Facts::board_agrees, &missing),
        ["board: the bug runner is missing · tools"]
    );
    let mut unknown = world();
    unknown.board["queue"]["count"] = Value::Null;
    assert_eq!(
        lines(Facts::board_agrees, &unknown),
        ["board: the runner shows unknown waiting, its folder holds 0 · tools"]
    );
}

#[test]
fn the_health_check_red_over_30_min_and_the_log_cleanup() {
    let red = |minutes: i64| Facts {
        health: json!({"green": false, "at": iso_seconds(1), "failing": ["GitHub", "Claude's login"], "red_since": iso_seconds(minutes)}),
        ..world()
    };
    assert_eq!(
        lines(Facts::health_green, &red(31)),
        [format!(
            "runners' health check red since {}: GitHub, Claude's login · maintainer",
            hm(31)
        )]
    );
    assert_eq!(lines(Facts::health_green, &red(29)), none());
    assert_eq!(
        lines(
            Facts::health_green,
            &Facts {
                stopped: true,
                ..red(31)
            }
        ),
        none(),
        "the loop ended with the rest"
    );
    assert_eq!(
        lines(
            Facts::health_green,
            &Facts {
                health: json!({}),
                ..world()
            }
        ),
        ["runners' health check: health.json unreadable · watchdog"]
    );
    let day = |logs_day: &str| Facts {
        logs_day: logs_day.into(),
        ..world()
    };
    assert_eq!(
        lines(Facts::logs_clean, &day("2026-10-27")),
        none(),
        "a day old is fine"
    );
    assert_eq!(
        lines(Facts::logs_clean, &day("2026-10-26")),
        ["log cleanup stopped: last ran 2026-10-26 · tools"]
    );
    assert_eq!(
        lines(Facts::logs_clean, &day("")),
        ["log cleanup never ran: state/.logs-day is missing · tools"]
    );
    assert_eq!(
        lines(Facts::logs_clean, &without(day(""), "pr-watch-health")),
        none(),
        "no loop, no cleanup to wait for"
    );
    assert_eq!(
        lines(
            Facts::logs_clean,
            &Facts {
                stopped: true,
                ..day("")
            }
        ),
        none()
    );
}

#[test]
fn a_builds_volume_not_mounted_is_one_line() {
    assert_eq!(lines(Facts::builds_disk, &world()), none());
    let off = Facts {
        builds_mounted: false,
        ..world()
    };
    assert_eq!(lines(Facts::builds_disk, &off), ["builds volume prw-work not mounted: cargo builds on the main disk (prw-dev run setup builds) · dev session"]);
    assert_eq!(off.problems().len(), 1);
}

#[test]
fn a_builds_disk_under_10_gb_free_shows_for_dev_session() {
    let low = Facts {
        builds_free_gb: Some(2.0),
        ..world()
    };
    assert_eq!(
        lines(Facts::builds_disk, &low),
        ["builds disk low: 2 GB free · dev session"]
    );
    let ok = Facts {
        builds_free_gb: Some(50.0),
        ..world()
    };
    assert_eq!(lines(Facts::builds_disk, &ok), none());
}

#[test]
fn a_main_disk_under_20_gb_free_is_one_line() {
    assert_eq!(lines(Facts::disk_room, &world()), none());
    let low = Facts {
        free_gb: 3.2,
        ..world()
    };
    assert_eq!(
        lines(Facts::disk_room, &low),
        ["main disk has 3 GB free, under 20 GB · dev session"]
    );
}

#[test]
fn a_parked_line_for_an_item_no_longer_parked_is_not_found() {
    let line = at(
        10,
        "queue folder: tools: Some item: queued → parked (plan wrong) by the runner",
    );
    let mut f = Facts {
        lines: vec![line],
        parked: vec![("tools".into(), "Some item.".into())],
        ..world()
    };
    assert_eq!(f.left_for_you().len(), 1);
    f.parked = vec![];
    assert_eq!(f.left_for_you().len(), 0);
}

#[test]
fn a_clone_line_goes_when_the_clone_has_main() {
    let line = at(
        5,
        "  the clone takes it later: your edits to dev/x.rs in the clone",
    );
    let mut f = Facts {
        lines: vec![line],
        clone_behind: true,
        ..world()
    };
    assert_eq!(f.left_for_you().len(), 1);
    f.clone_behind = false;
    assert_eq!(f.left_for_you().len(), 0);
}

fn tools_workers(down: &[&str]) -> Facts {
    let mut f = Facts {
        sessions: r#"{"tools":{"workers":3}}"#.into(),
        ..world()
    };
    f.up.insert(format!("{TOOLS}-2"));
    f.up.insert(format!("{TOOLS}-3"));
    for n in down {
        f.up.remove(&format!("{TOOLS}-{n}"));
    }
    f
}

#[test]
fn a_worker_held_by_a_restart_reads_amber() {
    let mut f = tools_workers(&["2", "3"]);
    f.restarts.insert(format!("{TOOLS}-2"));
    f.restarts.insert(format!("{TOOLS}-3"));
    let found: Vec<Problem> = f
        .lanes_run()
        .into_iter()
        .filter(|p| p.rule == "workers")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].what, "Tools: 1 of 3 workers running");
    assert!(found[0].clears);
}

#[test]
fn the_same_worker_with_no_hold_gives_only_its_lane_row() {
    let f = tools_workers(&["2", "3"]);
    assert!(f.lanes_run().iter().all(|p| p.rule != "workers"));
}

#[test]
fn a_parked_line_older_than_the_last_look_still_holds_while_parked() {
    let line = at(
        90,
        "queue folder: tools: Some item: queued → parked (plan wrong) by the runner",
    );
    let f = Facts {
        lines: vec![line],
        parked: vec![("tools".into(), "Some item.".into())],
        ..world()
    };
    assert_eq!(f.left_for_you().len(), 1);
}

#[test]
fn two_park_lines_for_one_item_give_one_row() {
    let park = |m, why: &str| {
        at(
            m,
            &format!("queue folder: tools: Some item: queued → parked ({why}) by the runner"),
        )
    };
    let f = Facts {
        lines: vec![
            park(10, "the fix session says"),
            park(20, "the check failed"),
        ],
        parked: vec![("tools".into(), "Some item.".into())],
        ..world()
    };
    let rows = f.left_for_you();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].what.contains("the check failed"));
}

#[test]
fn two_clone_lines_give_one_row() {
    let f = Facts {
        lines: vec![
            at(
                5,
                "  the clone takes it later: your edits to dev/x.rs in the clone",
            ),
            at(9, "  the clone takes it later: the clone has commits"),
        ],
        clone_behind: true,
        ..world()
    };
    assert_eq!(f.left_for_you().len(), 1);
}

#[test]
fn agy_telemetry_not_off_is_a_maintainer_problem() {
    let mut f = world();
    assert_eq!(lines(Facts::agy_telemetry, &f), none());
    f.agy_telemetry = AgyTelemetry::NotOff;
    let found = f.agy_telemetry();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].owner, "maintainer");
    assert!(
        found[0].what.contains("telemetryEnabled"),
        "{}",
        found[0].what
    );
    assert!(f.problems().iter().any(|p| p.rule == "telemetry"));

    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devhealth-agy-telemetry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let agy = dir.join(".gemini/antigravity-cli");
    std::fs::create_dir_all(&agy).unwrap();
    assert_eq!(AgyTelemetry::read(&dir), AgyTelemetry::NotOff);
    std::fs::write(agy.join("settings.json"), r#"{"telemetryEnabled": true}"#).unwrap();
    assert_eq!(AgyTelemetry::read(&dir), AgyTelemetry::NotOff);
    std::fs::write(agy.join("settings.json"), "{}").unwrap();
    assert_eq!(AgyTelemetry::read(&dir), AgyTelemetry::NotOff);
    std::fs::write(agy.join("settings.json"), r#"{"telemetryEnabled": false}"#).unwrap();
    assert_eq!(AgyTelemetry::read(&dir), AgyTelemetry::Off);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn full_agy_pool_asks_nothing_while_another_source_runs() {
    let mut f = world();
    assert_eq!(lines(Facts::sources_run, &f), none());

    let today_back = date(2026, 10, 28)
        .at(17, 2, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
        .timestamp();
    f.sources_out = Some(today_back);
    let found = f.sources_run();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].rule, "usage");
    assert_eq!(found[0].owner, "maintainer");
    assert_eq!(found[0].what, "no source can run, back at 17:02");
    assert!(f.problems().iter().any(|p| p.rule == "usage"));

    let later_day = date(2026, 10, 30)
        .at(17, 2, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
        .timestamp();
    f.sources_out = Some(later_day);
    let found = f.sources_run();
    assert_eq!(found[0].what, "no source can run, back Fri 30 Oct 17:02");

    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devhealth-agy-pools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = jiff::Timestamp::from_second(1_760_000_000).unwrap();
    let claude_back = jiff::Timestamp::from_second(1_760_100_000).unwrap();
    let gemini_back = jiff::Timestamp::from_second(1_760_003_600).unwrap();
    prw_dev::reader::quota::write_file(
        &dir,
        &prw_dev::reader::quota::Quota {
            at: 1_759_999_900,
            limits: vec![prw_dev::reader::quota::Limit {
                family: "Claude 4.5".into(),
                span: prw_dev::reader::quota::Span::FiveHours,
                left: Some(0.0),
                refill: claude_back.to_string(),
            }],
            error: None,
        },
    );
    assert!(Facts::read_sources_out(&dir, now).is_none());
    std::fs::write(dir.join("antigravity.on"), "").unwrap();
    assert!(Facts::read_sources_out(&dir, now).is_none());

    prw_dev::reader::quota::write_file(
        &dir,
        &prw_dev::reader::quota::Quota {
            at: 1_759_999_900,
            limits: vec![
                prw_dev::reader::quota::Limit {
                    family: "Claude 4.5".into(),
                    span: prw_dev::reader::quota::Span::FiveHours,
                    left: Some(0.0),
                    refill: claude_back.to_string(),
                },
                prw_dev::reader::quota::Limit {
                    family: "Gemini 3".into(),
                    span: prw_dev::reader::quota::Span::FiveHours,
                    left: Some(0.0),
                    refill: gemini_back.to_string(),
                },
            ],
            error: None,
        },
    );
    assert_eq!(Facts::read_sources_out(&dir, now), Some(gemini_back));

    std::fs::write(dir.join("api-key.on"), "").unwrap();
    assert!(Facts::read_sources_out(&dir, now).is_none());

    let api_used_at = jiff::Timestamp::from_second(1_759_999_000).unwrap();
    std::fs::write(
        dir.join("api-credit.json"),
        format!(r#"{{"used_up_at":"{api_used_at}"}}"#),
    )
    .unwrap();
    assert_eq!(
        Facts::read_sources_out(&dir, now),
        Some(jiff::Timestamp::from_second(1_759_999_000 + 3600).unwrap())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn dev_serve() -> Vec<Proc> {
    ps_lines("7 1 05:00 /Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)")
}

#[test]
fn serve_is_found_in_every_edition_and_missing_from_an_empty_list() {
    assert!(Serving::runs(&dev_serve()));
    assert!(Serving::runs(&ps_lines(
        "7 1 05:00 /Applications/PR Watch.app/Contents/MacOS/PR Watch"
    )));
    assert!(Serving::runs(&ps_lines(
        "7 1 05:00 /Applications/PR Watch Plus.app/Contents/MacOS/PR Watch Plus"
    )));
    assert!(!Serving::runs(&ps_lines(
        "7 1 05:00 /Applications/PR Watch Plus.app/Contents/MacOS/PR Watch PlusHelper"
    )));
    assert!(!Serving::runs(&ps_lines(
        "7 1 05:00 /Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)Helper"
    )));
    let silent = Facts {
        serve: Serving::read(Some(&[]), &StateDir::new("/nowhere")),
        ..world()
    };
    let said = ["prw serve: does not answer · dev session"];
    assert_eq!(lines(Facts::serve_answers, &silent), said);
    let later = Facts {
        now: now() + SignedDuration::from_mins(10),
        ..silent
    };
    assert_eq!(lines(Facts::serve_answers, &later), said);
}

#[test]
fn only_an_error_still_seen_and_failing_over_an_hour_is_a_problem() {
    let utc = |minutes: i64| stamp(minutes).strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
    let error = |detail: &str, seen: i64, failing: i64, recovered: Value| {
        json!({"detail": detail, "message": "m", "lastSeen": utc(seen),
               "failingSince": utc(failing), "recoveredAt": recovered})
    };
    let f = Facts {
        serve: Serving::Answers(vec![
            error("old\nand seen", 5, 90, Value::Null),
            error("recovered", 5, 90, json!(utc(1))),
            error("young", 5, 30, Value::Null),
            error("stale", 45, 90, Value::Null),
        ]),
        ..world()
    };
    assert_eq!(
        lines(Facts::app_errors, &f),
        ["app error still failing: old and seen · dev session"]
    );
}

#[test]
fn acknowledged_app_error_is_ignored() {
    let utc = |minutes: i64| stamp(minutes).strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
    let f = Facts {
        serve: Serving::Answers(vec![
            json!({
                "detail": "acked",
                "message": "m",
                "lastSeen": utc(5),
                "failingSince": utc(90),
                "recoveredAt": Value::Null,
                "acknowledged": true,
            }),
            json!({
                "detail": "unacked",
                "message": "m",
                "lastSeen": utc(5),
                "failingSince": utc(90),
                "recoveredAt": Value::Null,
                "acknowledged": false,
            }),
        ]),
        ..world()
    };
    assert_eq!(
        lines(Facts::app_errors, &f),
        ["app error still failing: unacked · dev session"]
    );
}

#[test]
fn errors_are_read_directly_from_the_database_without_http() {
    let dir = std::env::temp_dir().join(format!("prw-serving-db-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    let conn = prw_store::store::Store::open_app(&state).unwrap();
    drop(conn);
    assert_eq!(
        Serving::read(Some(&dev_serve()), &state),
        Serving::Answers(vec![])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_app_lock_that_cannot_be_opened_is_unread_not_silent() {
    let dir = std::env::temp_dir().join(format!("prw-serving-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    std::fs::create_dir_all(state.app_lock()).unwrap();

    let serving = Serving::read(None, &state);

    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(serving, Serving::Unread);
}

#[test]
fn a_stopped_worker_line_clears_when_the_worker_runs_or_is_gone() {
    let line = at(
        20,
        "watchdog: worker 2 of the tools runner stopped with no word of its own: left for the maintainer (the 4th in 12 h)",
    );
    let facts = |sessions: &str, up: &[&str]| {
        let mut f = Facts {
            lines: vec![line.clone()],
            ..world()
        };
        f.sessions = sessions.into();
        f.up = up.iter().map(ToString::to_string).collect();
        f.left_for_you().len()
    };
    assert_eq!(facts(r#"{"tools":{"workers":1}}"#, &[]), 0);
    let two = r#"{"tools":{"workers":2}}"#;
    assert_eq!(facts(two, &["pr-watch-tools-runner-2"]), 0);
    assert_eq!(facts(two, &["pr-watch-tools-runner"]), 1);
}

#[test]
fn a_compiler_wrapper_that_is_gone_is_one_line() {
    assert_eq!(lines(Facts::compiler_wrapper, &world()), none());
    let gone = Facts {
        compiler_gone: Some("/h/.pr-watch-dev/bin/prw-cargo-slot".into()),
        ..world()
    };
    assert_eq!(
        lines(Facts::compiler_wrapper, &gone),
        ["every build fails: cargo's compiler wrapper /h/.pr-watch-dev/bin/prw-cargo-slot is gone (prw-dev run setup board) · dev session"]
    );
    assert_eq!(gone.problems().len(), 1);
}
