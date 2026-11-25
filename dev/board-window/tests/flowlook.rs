// The flow watch (src/watchdog/signal.rs, flowlook.rs) on made-up samples of PR Watch's moves and tables as prw prints them (made-up
// keys ABC-101.., repo shop): two signals (a refused move, a key past its state's time limit), one line each to the dev chat
// once, a signal closed when its key moves on, a failed prw read said once with its reason, a look at most every 10 min, the
// Mac's sleep no time in a state, Manual checks. They were runner/ts/tests/flow.test.mjs.
#[path = "common/watchkit.rs"]
mod watchkit;
use prw_dev::watchdog::flowlook::FlowLook;
use prw_dev::watchdog::moves::Move;
use prw_dev::watchdog::signal::Signal;
use prw_dev::watchdog::table::Table;
use prw_dev::watchdog::watch::Watch;
use serde_json::{json, Value};
use watchkit::*;

/// A move, `minutes` before `now`, as prw prints it
fn move_at(
    now: i64,
    minutes: i64,
    tbl: &str,
    key: &str,
    from: &str,
    to: &str,
    more: Value,
) -> Value {
    let mut m = json!({"id": 1, "at": at(now - minutes * 60).strftime("%Y-%m-%dT%H:%M:%SZ").to_string(), "tbl": tbl, "key": key, "event": "e", "from": from, "to": to,
        "by": "app", "version": 1, "refused": false, "why": ""});
    for (name, value) in more.as_object().unwrap() {
        m[name] = value.clone();
    }
    m
}

fn mv(minutes: i64, tbl: &str, key: &str, from: &str, to: &str, more: Value) -> Value {
    move_at(NOW, minutes, tbl, key, from, to, more)
}

fn moves(list: &[Value]) -> Value {
    json!({"version": 1, "moves": list})
}

/// What `prw tables --json` prints: a few tables with their states (made-up limits)
fn tables() -> Value {
    let state = |id: &str, word: &str, owner: &str, limit: Value| json!({"id": id, "word": word, "owner": owner, "limit": limit, "end": false});
    json!({"version": 1, "log": "/state/state-machine.log", "tables": [
        {"name": "step", "rows": [], "states": [state("finishing", "Finishing", "session", json!(120))]},
        {"name": "pr", "rows": [], "states": [state("conflicts", "Conflicts with main", "you", json!(3)), state("merged", "Merged", "none", Value::Null), state("in_review", "In review", "session", json!(10))]},
        {"name": "pass", "rows": [], "states": [state("waits", "Waits", "app", json!(5)), state("queued", "Queued", "app", Value::Null), state("ended", "Ended", "none", Value::Null)]},
        {"name": "review", "rows": [], "states": []},
    ]})
}

fn refused() -> Vec<Value> {
    vec![mv(
        20,
        "review",
        "shop#110@abc123",
        "ended",
        "running",
        json!({"by": "watchdog", "refused": true}),
    )]
}

/// A failing-check pass waits 30 min
fn pass_waits() -> Vec<Value> {
    vec![mv(
        30,
        "pass",
        "shop#262:failing-check",
        "queued",
        "waits",
        json!({"by": "watchdog"}),
    )]
}

/// A PR merged and the one above it conflicting, nobody rebased it
fn conflict() -> Vec<Value> {
    vec![
        mv(
            5,
            "pr",
            "shop#109",
            "open",
            "merged",
            json!({"by": "github"}),
        ),
        mv(
            5,
            "pr",
            "shop#110",
            "open",
            "conflicts",
            json!({"by": "github", "why": "shop#109 merged"}),
        ),
    ]
}

/// The same tickets, every move with a row and in time
fn quiet() -> Vec<Value> {
    vec![
        mv(
            30,
            "step",
            "ABC-101",
            "none",
            "started",
            json!({"by": "jira"}),
        ),
        mv(
            20,
            "pr",
            "shop#108",
            "open",
            "merged",
            json!({"by": "github"}),
        ),
        mv(
            19,
            "pr",
            "shop#112",
            "open",
            "rebased",
            json!({"by": "pr-watch"}),
        ),
        mv(
            17,
            "step",
            "ABC-101",
            "finishing",
            "done",
            json!({"by": "jira"}),
        ),
        mv(
            4,
            "pr",
            "shop#110",
            "open",
            "rebased",
            json!({"by": "pr-watch"}),
        ),
    ]
}

fn lines_with(sample: &[Value], tables: &Value, manual: bool) -> Vec<String> {
    Signal::all_of(
        &Move::all_of(&moves(sample)).unwrap(),
        &Table::all_of(tables).unwrap(),
        at(NOW),
        &[],
        manual,
    )
    .into_iter()
    .map(|s| s.line)
    .collect()
}

fn lines(sample: &[Value]) -> Vec<String> {
    lines_with(sample, &tables(), false)
}

/// A world that reads those moves and the sample tables
fn flow_world(sample: &[Value]) -> Made {
    Made {
        moves: Ok(moves(sample)),
        tables: Ok(tables()),
        ..world()
    }
}

fn signals(w: &Made) -> Vec<Value> {
    w.flow()["signals"].as_array().cloned().unwrap_or_default()
}

const LATE_30: &str = "Flow: shop#262:failing-check Waits 30 min (limit 5), owner app";
const CONFLICTS_5: &str = "Flow: shop#110 Conflicts with main 5 min (limit 3), owner you";
const REFUSED: &str = "Flow: shop#110@abc123 ended → running by watchdog (review)";

#[test]
fn each_sample_gives_its_signal() {
    let merged_no_finish = [
        mv(
            12,
            "pr",
            "shop#108",
            "open",
            "merged",
            json!({"by": "github"}),
        ),
        mv(
            11,
            "step",
            "ABC-101",
            "none",
            "done",
            json!({"by": "jira", "refused": true, "why": "shop#108 merged"}),
        ),
    ];
    assert_eq!(
        lines(&merged_no_finish),
        ["Flow: ABC-101 none → done by jira: shop#108 merged (step)"]
    );
    assert_eq!(lines(&pass_waits()), [LATE_30]);
    assert_eq!(lines(&conflict()), [CONFLICTS_5]);
    assert_eq!(lines(&refused()), [REFUSED]);
    let other = [mv(
        20,
        "finding",
        "shop#111/f2",
        "settled",
        "asked",
        json!({"by": "session", "refused": true}),
    )];
    assert_eq!(
        lines(&other),
        ["Flow: shop#111/f2 settled → asked by session (finding)"]
    );
}

#[test]
fn a_pr_in_review_with_its_pass_coming_is_not_late() {
    let review = mv(18, "pr", "shop#120", "open", "in_review", json!({}));
    let late = ["Flow: shop#120 In review 18 min (limit 10), owner session"];
    let pass =
        |minutes: i64, from: &str, to: &str| mv(minutes, "pass", "shop#120", from, to, json!({}));
    assert!(lines(&[review.clone(), pass(17, "none", "queued")]).is_empty());
    assert!(lines(&[review.clone(), pass(15, "queued", "running")]).is_empty());
    assert!(lines(&[review.clone(), pass(15, "running", "paused")]).is_empty());
    assert_eq!(lines(std::slice::from_ref(&review)), late);
    assert_eq!(lines(&[review, pass(16, "queued", "ended")]), late);
    assert!(
        lines(&[pass(17, "none", "queued")]).is_empty(),
        "a queued pass has no limit"
    );
}

#[test]
fn while_checks_are_manual_a_pr_state_is_never_late_and_other_tables_still_are() {
    assert!(lines_with(&conflict(), &tables(), true).is_empty());
    assert_eq!(lines_with(&conflict(), &tables(), false), [CONFLICTS_5]);
    assert_eq!(lines_with(&pass_waits(), &tables(), true), [LATE_30]);
    assert_eq!(lines_with(&refused(), &tables(), true), [REFUSED]);
}

#[test]
fn manual_raises_nothing_for_a_pr_state_and_when_it_ends_the_whole_time_in_the_state_counts() {
    let mut w = Made {
        manual: true,
        ..flow_world(&conflict())
    };
    FlowLook::run(&mut w);
    assert!(w.told.is_empty() && signals(&w).is_empty());
    w.now += 600;
    w.manual = false;
    FlowLook::run(&mut w);
    assert_eq!(
        w.told,
        ["Flow: shop#110 Conflicts with main 15 min (limit 3), owner you"]
    );
}

#[test]
fn a_quiet_flow_gives_none() {
    assert!(lines(&quiet()).is_empty());
    let mut w = flow_world(&quiet());
    FlowLook::run(&mut w);
    assert!(w.told.is_empty() && signals(&w).is_empty());
}

#[test]
fn what_prw_printed_that_is_no_list_gives_none_and_a_field_of_the_wrong_kind_is_left_out() {
    assert_eq!(Table::all_of(&json!({"version": 1})), None);
    assert_eq!(Move::all_of(&json!({"version": 1, "moves": "x"})), None);
    let mixed = json!({"moves": [null, {"at": "x"}, refused()[0]]});
    assert_eq!(
        Move::all_of(&mixed)
            .unwrap()
            .into_iter()
            .map(|m| m.key)
            .collect::<Vec<_>>(),
        ["shop#110@abc123"]
    );
    let bad = json!({"tables": [null, {"name": "pr", "states": [null, {"id": "a", "word": 1, "owner": 2, "limit": "x"}, {"id": "b", "limit": 3}]}, {"name": "step"}]});
    let pr = Table {
        name: "pr".into(),
        limits: [("b".to_string(), 3.0)].into(),
        ..Table::default()
    };
    assert_eq!(
        Table::all_of(&bad),
        Some(vec![
            pr,
            Table {
                name: "step".into(),
                ..Table::default()
            }
        ])
    );
    assert!(lines_with(&conflict(), &bad, false).is_empty());
}

#[test]
fn a_refused_move_is_no_state_its_key_is_in_and_an_old_one_is_no_signal() {
    assert_eq!(
        lines(&[mv(
            20,
            "pr",
            "shop#110",
            "open",
            "conflicts",
            json!({"refused": true})
        )]),
        ["Flow: shop#110 open → conflicts by app (pr)"]
    );
    assert!(lines(&[mv(
        30 * 24 * 60,
        "pr",
        "shop#50",
        "open",
        "conflicts",
        json!({})
    )])
    .is_empty());
    let moved_on = [
        refused()[0].clone(),
        mv(
            5,
            "review",
            "shop#110@abc123",
            "ended",
            "running",
            json!({}),
        ),
    ];
    assert!(lines(&moved_on).is_empty());
}

#[test]
fn a_signal_is_said_once() {
    let mut w = flow_world(&pass_waits());
    FlowLook::run(&mut w);
    assert_eq!(w.told, [LATE_30]);
    w.now += 600;
    FlowLook::run(&mut w);
    assert_eq!(w.told.len(), 1);
    let saved = signals(&w);
    assert_eq!(
        (
            &saved[0]["key"],
            &saved[0]["kind"],
            &saved[0]["state"],
            &saved[0]["said"]
        ),
        (
            &json!("shop#262:failing-check"),
            &json!("late"),
            &json!("waits"),
            &json!(true)
        )
    );
    assert_eq!(
        saved[0]["line"],
        "Flow: shop#262:failing-check Waits 40 min (limit 5), owner app"
    );
    assert_eq!(
        saved[0]["first"], "2027-01-15T08:00:00.000Z",
        "when it was first seen, as node wrote it"
    );
}

#[test]
fn moves_are_asked_from_yesterdays_utc_day() {
    let mut w = flow_world(&[]);
    FlowLook::run(&mut w);
    assert_eq!(w.sinces, ["2027-01-14"]);
}

#[test]
fn an_unreachable_chat_leaves_it_unsaid_and_a_failed_send_too() {
    let mut w = Made {
        tells: [Some("no live session named pr-watch-dev".to_string())].into(),
        ..flow_world(&refused())
    };
    FlowLook::run(&mut w);
    assert_eq!(signals(&w)[0]["said"], false);
    assert_eq!(
        w.said,
        ["watchdog: flow: pr-watch-dev not reached (no live session named pr-watch-dev)"]
    );
    w.now += 600;
    FlowLook::run(&mut w);
    assert_eq!(w.told, [REFUSED, REFUSED]);
    assert_eq!(signals(&w)[0]["said"], true);
    assert_eq!(w.said.len(), 1);
    let mut failed = Made {
        tells: [Some("exit 1".to_string())].into(),
        ..flow_world(&refused())
    };
    FlowLook::run(&mut failed);
    assert_eq!(signals(&failed)[0]["said"], false);
    assert_eq!(
        failed.said,
        ["watchdog: flow: pr-watch-dev not reached (exit 1)"]
    );
}

#[test]
fn a_key_that_moves_on_closes_its_signal() {
    let mut w = flow_world(&conflict());
    FlowLook::run(&mut w);
    assert_eq!(signals(&w)[0]["kind"], "late");
    w.now += 600;
    let mut more = conflict();
    more.push(move_at(
        w.now,
        9,
        "pr",
        "shop#110",
        "conflicts",
        "rebased",
        json!({"by": "pr-watch"}),
    ));
    w.moves = Ok(moves(&more));
    FlowLook::run(&mut w);
    assert!(signals(&w).is_empty());
    assert_eq!(w.told.len(), 1);
}

#[test]
fn at_most_once_per_10_min() {
    let mut w = flow_world(&[]);
    FlowLook::run(&mut w);
    assert_eq!(w.sinces.len(), 1);
    w.now += 300;
    w.moves = Ok(moves(&refused()));
    FlowLook::run(&mut w);
    assert_eq!(w.sinces.len(), 1);
    assert!(w.told.is_empty());
    w.now += 300;
    FlowLook::run(&mut w);
    assert_eq!((w.sinces.len(), w.told.len()), (2, 1));
}

#[test]
fn the_macs_sleep_is_no_time_in_a_state() {
    let mut w = flow_world(&pass_waits());
    w.set(
        ".mac-sleep",
        &format!("{} 0\n{NOW} {}\n", NOW - 1800, 28 * 60),
    );
    FlowLook::run(&mut w);
    assert!(w.told.is_empty() && signals(&w).is_empty());
}

#[test]
fn a_failed_prw_read_is_said_once_with_its_reason_the_open_signals_stay_said_and_the_next_good_read_clears_it(
) {
    let mut w = flow_world(&pass_waits());
    FlowLook::run(&mut w);
    assert_eq!(w.told.len(), 1);
    w.now += 600;
    w.tables = Err("prw tables failed (exit 2): boom".into());
    FlowLook::run(&mut w);
    w.now += 600;
    FlowLook::run(&mut w);
    assert_eq!(w.said, ["watchdog: flow: prw tables failed (exit 2): boom"]);
    assert_eq!(
        (&signals(&w)[0]["kind"], &signals(&w)[0]["said"]),
        (&json!("late"), &json!(true))
    );
    assert_eq!(w.flow()["failed"], "prw tables failed (exit 2): boom");
    w.now += 600;
    w.tables = Ok(tables());
    w.moves = Err("prw state moves printed no JSON".into());
    FlowLook::run(&mut w);
    assert_eq!(
        w.said.last().unwrap(),
        "watchdog: flow: prw state moves printed no JSON"
    );
    w.now += 600;
    w.moves = Ok(moves(&pass_waits()));
    FlowLook::run(&mut w);
    assert_eq!(w.flow()["failed"], "");
    assert_eq!(w.told.len(), 1);
}

#[test]
fn a_read_with_no_list_is_a_failed_read_too() {
    let mut w = Made {
        tables: Ok(json!({"version": 1})),
        ..world()
    };
    FlowLook::run(&mut w);
    assert_eq!(w.said, ["watchdog: flow: prw tables gave no tables list"]);
    let mut none = Made {
        moves: Ok(json!({"version": 1})),
        ..flow_world(&[])
    };
    FlowLook::run(&mut none);
    assert_eq!(
        none.said,
        ["watchdog: flow: prw state moves gave no moves list"]
    );
}

#[test]
fn the_file_keeps_its_names_and_ends_with_a_newline() {
    let mut w = flow_world(&refused());
    FlowLook::run(&mut w);
    let text = w.file("flow.json");
    assert!(
        text.starts_with(
            "{\n \"at\": 1800000000,\n \"failed\": \"\",\n \"signals\": [\n  {\n   \"first\": "
        ) && text.ends_with("}\n"),
        "{text}"
    );
    let names: Vec<String> = signals(&w)[0]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        names,
        ["first", "id", "key", "kind", "line", "said", "since", "state", "table"]
    );
    assert_eq!(
        signals(&w)[0]["id"],
        format!(
            "refused review shop#110@abc123 {}",
            signals(&w)[0]["since"].as_str().unwrap()
        )
    );
}

#[test]
fn the_watchdog_looks_at_the_flow_in_its_loop_and_tells_what_it_finds() {
    let mut w = Made {
        stop_at: 2,
        ..flow_world(&refused())
    };
    Watch::run(&mut w);
    assert_eq!(w.told, [REFUSED]);
}

#[test]
fn the_watchdog_survives_a_look_that_fails_and_says_so() {
    let mut w = Made {
        stop_at: 2,
        tables_fail: true,
        ..world()
    };
    Watch::run(&mut w);
    assert_eq!(w.said, ["watchdog: cut or flow look failed (boom)"]);
}
