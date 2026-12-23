use crate::common;
use common::{ago, at, commit_at, commit_files, git, plan_ended, session, Tools};
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::flight::{By, Flight, InFlight};
use prw_dev::reader::itemcosts::{Costs, Spent};
use prw_dev::reader::items::{Kind, Priority, Size};
use prw_dev::reader::laststep::LastStep;
use prw_dev::reader::queue::{self, Prices};
use prw_dev::reader::runner::Runner;
use prw_dev::reader::sessions::Sessions;
use prw_dev::reader::shipping::StageState::{Done, Failed, Held, Running, Waits};
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::reader::{tools, Kept};
use prw_dev::standing::SCHEMA_VERSION;
use prw_dev::Error;
use serde_json::{json, Value};

fn ts(stamp: &str) -> i64 {
    at(stamp).as_second()
}

fn world(name: &str, record: &Value) -> Tools {
    let t = Tools::new(name);
    t.item(
        "tools",
        "the-tool",
        json!({"title": "The tool.", "size": "S", "kind": "behaviour"}),
    );
    t.item(
        "tools",
        "another-tool",
        json!({"title": "Another tool.", "size": "M", "kind": "feature"}),
    );
    t.file("state/standing-tools.json", &record.to_string());
    t
}

fn standing_val(record: &Value) -> Value {
    let stage_word = record["stage"].as_str().unwrap_or("build");
    let stage = match stage_word {
        "check" => "check",
        "merge" => "merge",
        "live" => "live",
        "done" => "idle",
        _ => "build",
    };
    let since = record["since"]
        .as_str()
        .map(|s| s.replace('T', " "))
        .map_or(0, |s| ts(&s[..16]));
    let mut at_stages = serde_json::Map::new();
    if let Some(obj) = record.get("at").and_then(Value::as_object) {
        for (k, v) in obj {
            at_stages.insert(k.clone(), v.clone());
        }
    }
    let mut held = serde_json::Map::new();
    if let Some(obj) = record.get("held").and_then(Value::as_object) {
        for (k, v) in obj {
            held.insert(k.clone(), v.clone());
        }
    }
    let failed = record.get("failed").filter(|v| v.is_object()).cloned();
    let mut tools = json!({
        "size": record["size"].as_str().unwrap_or(""),
        "kind": record["kind"].as_str().unwrap_or(""),
        "by": record["by"].as_str().unwrap_or(""),
        "note": record["note"].as_str().unwrap_or(""),
        "link": record["link"].as_str().unwrap_or(""),
        "branch": record["branch"].as_str().unwrap_or(""),
        "at_stages": at_stages,
        "held": held,
    });
    if let Some(f) = failed {
        tools["failed"] = f;
    }
    json!({
        "version": SCHEMA_VERSION,
        "lane": "tools",
        "worker": "tools",
        "item": record["item"].as_str().unwrap_or(""),
        "stage": stage,
        "since": since,
        "pid": 0,
        "at": since,
        "tools": tools,
    })
}

fn flight_of(t: &Tools, sessions: &Sessions, built: &[Built]) -> Result<InFlight, String> {
    flight_with(t, sessions, built, &[])
}

fn flight_with(
    t: &Tools,
    sessions: &Sessions,
    built: &[Built],
    log: &[&str],
) -> Result<InFlight, String> {
    let record = tools::record(
        &mut Kept::default(),
        &t.path().join("state"),
        "standing-tools.json",
    );
    let lines: Vec<String> = log.iter().map(std::string::ToString::to_string).collect();
    tools::read(
        &mut Kept::default(),
        t.path(),
        &record,
        sessions,
        &Spent {
            built,
            items: &Costs::default(),
        },
        &lines,
        at("2026-10-30 10:30"),
    )
    .map_err(|why| why.to_string())
}

fn parts_row(t: &Tools, log: &[&str]) -> Option<String> {
    match flight_with(t, &Sessions::default(), &[], log) {
        Ok(InFlight::Item(f)) => f.parts.map(|p| p.line()),
        other => panic!("no item in flight: {other:?}"),
    }
}

fn item_of(t: &Tools) -> Flight {
    match flight_of(t, &Sessions::default(), &[]) {
        Ok(InFlight::Item(f)) => *f,
        other => panic!("no item in flight: {other:?}"),
    }
}

fn words(s: &Stage) -> (prw_dev::reader::shipping::StageState, &str, &str, &str) {
    (
        s.state,
        s.value.as_str(),
        s.unit.as_str(),
        s.detail.as_str(),
    )
}

fn queue_of(t: &Tools) -> Vec<(String, bool)> {
    let runners: Vec<(&'static str, Result<Runner, Error>)> = vec![];
    let record = tools::record(
        &mut Kept::default(),
        &t.path().join("state"),
        "standing-tools.json",
    );
    let prices = Prices {
        built: &[],
        items: &Costs::default(),
        usual: &[],
        unit: None,
        tools_ran: None,
        tools_spent: None,
        settings: None,
        log: &[],
    };
    let all = queue::read(
        &mut Kept::default(),
        t.path(),
        &runners,
        &record,
        &prices,
        at("2026-10-30 10:30"),
    );
    let tools = all.into_iter().find(|(k, _)| *k == "tools").unwrap().1;
    tools
        .rows
        .into_iter()
        .map(|r| (r.title, r.building))
        .collect()
}

#[test]
fn a_high_item_in_flight_is_high() {
    let t = world(
        "high",
        &standing_val(
            &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00", "by": "runner"}),
        ),
    );
    assert_eq!(item_of(&t).priority, Priority::Medium);
    t.priority("tools", "the-tool", "high");
    assert_eq!(item_of(&t).priority, Priority::High);
}

#[test]
fn a_record_at_build_shows_build_running_and_the_item_first_in_the_queue_marked() {
    let t = world(
        "build",
        &standing_val(
            &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00", "note": "building again", "by": "runner"}),
        ),
    );
    let f = item_of(&t);
    assert_eq!(
        (f.item.as_str(), f.size, f.kind, f.by, f.since.as_str()),
        (
            "The tool",
            Some(Size::S),
            Some(Kind::Behaviour),
            Some(By::Runner),
            "10:00"
        )
    );
    let names: Vec<_> = f.stages.iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        [
            StageName::Build,
            StageName::Check,
            StageName::Merge,
            StageName::Live
        ]
    );
    assert_eq!(
        words(&f.stages[0]),
        (Running, "30", "min", "building again")
    );
    assert_eq!(
        words(&f.stages[1]),
        (Waits, "–", "", "tests and the type check")
    );
    assert_eq!(words(&f.stages[2]), (Waits, "–", "", "onto main, pushed"));
    assert_eq!(
        words(&f.stages[3]),
        (Waits, "–", "", "after the runners' restart")
    );
    assert_eq!(
        queue_of(&t),
        [
            ("The tool".to_string(), true),
            ("Another tool".to_string(), false)
        ],
        "the item in flight first and marked"
    );
}

#[test]
fn a_record_at_merge_shows_merge_held_with_no_counter_and_the_item_out_of_the_queue() {
    let record = standing_val(
        &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "merge", "since": "2026-10-30T10:00:00",
        "at": {"build": "2026-10-30T10:00:00", "check": "2026-10-30T10:20:00", "merge": "2026-10-30T10:25:00"}}),
    );
    let t = world("merge", &record);
    let f = item_of(&t);
    assert_eq!(words(&f.stages[0]), (Done, "20", "min", "built"));
    assert_eq!(words(&f.stages[1]), (Done, "5", "min", "passed"));
    assert_eq!(
        words(&f.stages[2]),
        (Held, "–", "", "onto main, pushed"),
        "held, not counting"
    );
    assert_eq!(f.stages[3].state, Waits);
    assert_eq!(
        queue_of(&t),
        [("Another tool".to_string(), false)],
        "it waits to merge: it is no queue item any more"
    );
    t.file(
        "state/standing-tools.json",
        &standing_val(&json!({"item": "The tool.", "stage": "live", "since": "2026-10-30T10:00:00", "at": {"live": "2026-10-30T10:25:00"}})).to_string(),
    );
    assert_eq!(
        words(&item_of(&t).stages[3]),
        (Held, "–", "", "after the runners' restart")
    );
    assert_eq!(queue_of(&t).len(), 1);
}

#[test]
fn times_of_the_part_before_do_not_end_this_build() {
    let record = standing_val(
        &json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:04:00",
        "at": {"build": "2026-10-30T10:04:00", "check": "2026-10-30T09:40:00", "merge": "2026-10-30T09:48:00", "live": "2026-10-30T09:48:00"}}),
    );
    let f = item_of(&world("part", &record));
    assert_eq!(
        words(&f.stages[0]),
        (Running, "26", "min", "being built"),
        "its real minutes, never 0"
    );
    assert_eq!(
        f.since, "10:04",
        "the head's time is the one Build counts from"
    );
}

fn hand_since(t: &Tools, stage: &str) -> String {
    t.file(
        "state/standing-tools.json",
        &standing_val(
            &json!({"item": "The tool.", "stage": stage, "since": "2026-10-30T10:04:00"}),
        )
        .to_string(),
    );
    t.file("queue/items/the-tool.md", "Built in 3 parts: (1) the ash; (2) the elm; (3) the oak.\nPart 1 built 2026-10-29: the ash.\n");
    parts_of(t)
}

fn parts_of(t: &Tools) -> String {
    match flight_with(t, &Sessions::default(), &[], &[]) {
        Ok(InFlight::Item(f)) => f.parts.expect("a parts row").since,
        other => panic!("no item in flight: {other:?}"),
    }
}

#[test]
fn a_part_is_in_hand_since_only_while_it_builds() {
    let t = world("hand-since", &json!({}));
    assert_eq!(hand_since(&t, "build"), "10:04");
    assert_eq!(hand_since(&t, "check"), "");
    assert_eq!(hand_since(&t, "merge"), "");
    assert_eq!(hand_since(&t, "live"), "");
}

#[test]
fn an_item_built_in_parts_has_a_parts_row_with_its_pushes_of_today() {
    let t = world(
        "parts",
        &standing_val(
            &json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:04:00"}),
        ),
    );
    assert_eq!(parts_row(&t, &[]), None, "an item with no parts has no row");
    t.file("queue/items/the-tool.md", "Built in 8 parts.\nPart 1 built 2026-10-27: the ash.\nPart 2 built 2026-10-28: the elm.\nPart 3 built 2026-10-29: the oak.\n");
    let repo = t.path().parent().unwrap();
    let times = [ago(50), ago(40), ago(30)];
    let sha: Vec<String> = (1..=3)
        .map(|n| {
            commit_at(
                &t,
                &times[n - 1],
                &format!("The tool, part {n}: the part"),
                &[(&format!("p{n}.txt"), "x")],
            )[..7]
                .to_string()
        })
        .collect();
    git(
        repo,
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    let hm = |n: usize| times[n][11..16].to_string();
    let log = [
        "2026-10-29 23:10 start: The tool.".to_string(),
        format!("2026-10-29 23:50   pushed {} to main", sha[0]),
        "2026-10-30 08:00 start: Another tool.".to_string(),
        "2026-10-30 08:30   pushed bbbbbbb to main".to_string(),
        "2026-10-30 09:00 start: The tool.".to_string(),
        format!("2026-10-30 09:20   pushed {} to main", sha[1]),
        "2026-10-30 09:21   pushed the queue to origin".to_string(),
        "2026-10-30 09:30 start: The tool.".to_string(),
        format!("2026-10-30 09:48   pushed {} to main", sha[2]),
        format!("2026-10-30 09:49   pushed {} to main", sha[2]),
    ];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    assert_eq!(
        parts_row(&t, &log).as_deref(),
        Some(
            format!(
                "Parts 4-8 of 8 · last push {} {} · 2 pushes today",
                hm(2),
                sha[2]
            )
            .as_str()
        )
    );
    assert_eq!(
        parts_row(&t, &log[..7]).as_deref(),
        Some(
            format!(
                "Parts 4-8 of 8 · last push {} {} · 1 push today",
                hm(1),
                sha[1]
            )
            .as_str()
        )
    );
    assert_eq!(parts_row(&t, &log[..5]).as_deref(), Some("Parts 4-8 of 8"));
    t.file(
        "queue/items/the-tool.md",
        "Built in 10 parts.\nPart 3 built 2026-10-29: the oak.\n",
    );
    assert_eq!(parts_row(&t, &[]).as_deref(), Some("Parts 4-10 of 10"));
    t.file(
        "queue/items/the-tool.md",
        "Part 1 built 2026-10-29: the oak.\n",
    );
    assert_eq!(parts_row(&t, &[]).as_deref(), Some("Part 2"));
}

#[test]
fn build_says_its_sessions_last_step_and_how_long_ago_it_came() {
    let t = world(
        "step",
        &standing_val(
            &json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:04:00", "note": "building"}),
        ),
    );
    let step_of = |sessions: &Sessions| match flight_of(&t, sessions, &[]) {
        Ok(InFlight::Item(f)) => f.step,
        other => panic!("{other:?}"),
    };
    let mut running = Sessions {
        runner: vec![session("tools", "build", "401", 26, "10:29")],
        ..Sessions::default()
    };
    assert_eq!(
        step_of(&running),
        None,
        "a session with no step yet: the note stays"
    );
    running.runner[0].step_words = "read items.rs".into();
    running.runner[0].step_at = Some(at("2026-10-30 10:30").as_second() - 20);
    assert_eq!(
        step_of(&running),
        Some(LastStep {
            words: "read items.rs".into(),
            age: 20
        })
    );
    running.runner[0].step_at = Some(at("2026-10-30 10:23").as_second());
    assert_eq!(
        step_of(&running).map(|s| s.line()),
        Some(("quiet 7 min · read items.rs".to_string(), true))
    );
    t.file(
        "state/holds.json",
        &json!({"paused": {"tools": "2026-10-30T10:25:00"}}).to_string(),
    );
    assert_eq!(step_of(&running).map(|s| s.age), Some(120));
    running.runner[0].lane = "bugs".into();
    assert_eq!(step_of(&running), None);
    t.file(
        "state/standing-tools.json",
        &standing_val(
            &json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:20:00"}),
        )
        .to_string(),
    );
    running.runner[0].lane = "tools".into();
    assert_eq!(step_of(&running), None);
}

#[test]
fn a_pause_takes_its_minutes_off_and_a_paused_stage_stops_at_the_pause() {
    let held = standing_val(
        &json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:00:00", "held": {"build": 1200}}),
    );
    let t = world("held", &held);
    assert_eq!(
        item_of(&t).stages[0].value,
        "10",
        "30 min of wall clock, 20 of them held by a pause"
    );
    t.file(
        "state/standing-tools.json",
        &standing_val(
            &json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:00:00"}),
        )
        .to_string(),
    );
    t.file(
        "state/holds.json",
        &json!({"paused": {"all": "2026-10-30T10:20:00", "tools": "2026-10-30T10:15:00"}})
            .to_string(),
    );
    assert_eq!(item_of(&t).stages[0].value, "15");
}

#[test]
fn a_failed_check_says_what_when_and_for_how_long_a_fix_session_works() {
    let record = standing_val(
        &json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:00:00",
        "at": {"build": "2026-10-30T10:00:00", "check": "2026-10-30T10:05:00"}, "failed": {"what": "the type check", "at": "2026-10-30T10:10:00"}}),
    );
    let f = item_of(&world("failed", &record));
    assert_eq!(
        words(&f.stages[1]),
        (
            Failed,
            "10:10",
            "",
            "the type check failed · a fix session works on it · 20 min"
        )
    );
    assert_eq!(f.stages[0].state, Done);
}

#[test]
fn live_waits_for_the_runner_once_the_clone_has_main_and_keeps_its_note_before() {
    let record = standing_val(
        &json!({"item": "The tool.", "stage": "live", "since": "2026-10-30T10:00:00", "note": "waits: the runners restart"}),
    );
    let t = world("clone", &record);
    let first = commit_files(&t, "First", &[("a.txt", "x")]);
    let second = commit_files(&t, "Second", &[("b.txt", "y")]);
    let repo = t.path().parent().unwrap();
    let git = |args: &[&str]| common::git(repo, &common::ago(0), args);
    git(&["checkout", "-q", "-B", "main", &first]);
    git(&["update-ref", "refs/remotes/origin/main", &first]);
    assert_eq!(
        item_of(&t).stages[3].detail,
        "waits for the runner",
        "origin/main is an ancestor of main: the clone has it"
    );
    git(&["update-ref", "refs/remotes/origin/main", &second]);
    assert_eq!(
        item_of(&t).stages[3].detail,
        "waits: the runners restart",
        "main is behind origin/main: the note stays"
    );
    git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let why = flight_of(&t, &Sessions::default(), &[]).unwrap_err();
    assert!(
        why.contains("git merge-base of origin/main failed"),
        "{why}"
    );
    t.file(
        "state/standing-tools.json",
        &standing_val(&json!({"item": "The tool.", "stage": "live", "since": "2026-10-30T10:00:00", "note": "restarting"})).to_string(),
    );
    assert_eq!(item_of(&t).stages[3].detail, "restarting");
}

#[test]
fn by_hand_says_by_hand_and_has_no_cost() {
    let t = world(
        "hand",
        &standing_val(
            &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00", "by": "hand"}),
        ),
    );
    let built = [Built {
        units: 2.0,
        size: "S".into(),
        kind: "behaviour".into(),
        lane: "tools".into(),
        ready: "abc1234 The tool.".into(),
        ..Built::default()
    }];
    let hand = match flight_of(&t, &Sessions::default(), &built) {
        Ok(InFlight::Item(f)) => *f,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        (hand.by, hand.units, hand.usual),
        (Some(By::Hand), None, None)
    );
}

#[test]
fn what_the_build_cost_is_its_session_while_it_builds_then_the_finished_build_that_names_it() {
    let t = world(
        "cost",
        &standing_val(
            &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00"}),
        ),
    );
    let running = Sessions {
        runner: vec![session("tools", "build", "401", 9, "")],
        ..Sessions::default()
    };
    let units = |sessions: &Sessions, built: &[Built]| match flight_of(&t, sessions, built) {
        Ok(InFlight::Item(f)) => (f.units, f.usual),
        other => panic!("{other:?}"),
    };
    let named = Built {
        units: 2.0,
        size: "S".into(),
        kind: "behaviour".into(),
        lane: "tools".into(),
        ready: "abc1234 The tool.".into(),
        ..Built::default()
    };
    let other = Built {
        units: 5.0,
        lane: "tools".into(),
        ready: "def5678 Another".into(),
        ..Built::default()
    };
    assert_eq!(
        units(&running, std::slice::from_ref(&named)),
        (Some(0.59), Some(2.0))
    );
    assert_eq!(
        units(&Sessions::default(), &[named.clone(), other.clone()]).0,
        None
    );
    let record = |stage: &str| {
        t.file(
            "state/standing-tools.json",
            &standing_val(&json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": stage, "since": "2026-10-30T10:00:00", "at": {"build": "2026-10-30T09:00:00", "check": "2026-10-30T10:00:00"}})).to_string(),
        );
    };
    record("check");
    assert_eq!(
        units(&Sessions::default(), &[named.clone(), other.clone()]).0,
        Some(2.0),
        "the one that names its title"
    );
    assert_eq!(
        units(&Sessions::default(), &[other]).0,
        Some(5.0),
        "else the newest tools build"
    );
    assert_eq!(
        units(&Sessions::default(), &[]).0,
        None,
        "none to go by: not known, never 0"
    );
}

#[test]
fn a_record_that_is_no_json_or_has_a_word_the_window_does_not_know_is_red() {
    let t = world("bad", &json!({}));
    for (text, why) in [
        ("{ not json", "state/standing-tools.json is not JSON"),
        ("[1, 2]", "state/standing-tools.json is not a record"),
        (
            r#"{"version": 1, "item": "X", "stage": "baking"}"#,
            "state/standing-tools.json is not standing",
        ),
        (
            r#"{"version": 1, "item": "X", "stage": "build", "tools": {"size": "XXL"}}"#,
            "size \"XXL\" is not S, M, L or XL",
        ),
        (
            r#"{"version": 1, "item": "X", "stage": "build", "tools": {"kind": "two words"}}"#,
            "kind \"two words\" is not a kind",
        ),
        (
            r#"{"version": 1, "item": "X", "stage": "build", "tools": {"by": "robot"}}"#,
            "by \"robot\" is neither runner nor hand",
        ),
    ] {
        t.file("state/standing-tools.json", text);
        let err = flight_of(&t, &Sessions::default(), &[]).unwrap_err();
        assert!(err.contains(why), "{text}: {err}");
    }
    t.file("state/standing-tools.json", "{ not json");
    assert_eq!(queue_of(&t).len(), 2);
}

#[test]
fn a_time_or_a_count_it_cannot_read_is_red_and_one_it_is_not_given_is_not_known() {
    let t = world("strict", &json!({}));
    for (record, why) in [
        (
            &json!({"version": 1, "item": "X", "stage": "build", "tools": {"at_stages": {"build": "2026-10-30T09:00:00", "check": "yesterday"}}}),
            "at check yesterday is not a time",
        ),
        (
            &json!({"version": 1, "item": "X", "stage": "check", "tools": {"failed": {"what": "tests", "at": "never"}}}),
            "failed.at never is not a time",
        ),
    ] {
        t.file("state/standing-tools.json", &record.to_string());
        let err = flight_of(&t, &Sessions::default(), &[]).unwrap_err();
        assert!(err.contains(why), "{record}: {err}");
    }
    t.file(
        "state/standing-tools.json",
        &json!({"version": 1, "lane": "tools", "worker": "tools", "item": "X", "stage": "build", "since": ts("2026-10-30 10:00"), "pid": 0, "at": ts("2026-10-30 10:00"), "tools": {"held": {"build": 1200}}})
            .to_string(),
    );
    assert_eq!(item_of(&t).stages[0].value, "10");
    t.file(
        "state/standing-tools.json",
        &json!({"version": 1, "lane": "tools", "worker": "tools", "item": "X", "stage": "build", "since": 0, "pid": 0, "at": 0}).to_string(),
    );
    let f = item_of(&t);
    assert_eq!(
        (
            f.stages[0].value.as_str(),
            f.stages[0].unit.as_str(),
            f.since.as_str()
        ),
        ("–", "", "")
    );
}

#[test]
fn no_record_or_one_that_says_done_is_no_item_in_flight() {
    let t = world(
        "none",
        &json!({"version": 1, "lane": "tools", "worker": "tools", "item": "The tool.", "stage": "idle", "since": 0, "pid": 0, "at": 0}),
    );
    assert_eq!(
        flight_of(&t, &Sessions::default(), &[]),
        Ok(InFlight::Nothing)
    );
    std::fs::remove_file(t.path().join("state/standing-tools.json")).unwrap();
    assert_eq!(
        flight_of(&t, &Sessions::default(), &[]),
        Ok(InFlight::Nothing)
    );
    assert_eq!(queue_of(&t).len(), 2);
}

#[test]
fn the_tools_record_names_its_check_log_by_its_branch() {
    let t = world(
        "branch",
        &standing_val(
            &json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:00:00", "branch": "tools/oak-and-elm"}),
        ),
    );
    assert_eq!(
        item_of(&t).check_logs,
        [(
            "check".to_string(),
            "sessions/tools-check-oak-and-elm.log".to_string()
        )]
    );
    let t = world(
        "nobranch",
        &standing_val(
            &json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:00:00"}),
        ),
    );
    assert_eq!(item_of(&t).check_logs, []);
}

#[test]
fn the_build_stage_after_the_build_names_the_session_of_the_build_that_names_its_title() {
    let t = world(
        "sid",
        &standing_val(
            &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "check", "since": "2026-10-30T10:00:00", "at": {"build": "2026-10-30T09:00:00", "check": "2026-10-30T10:00:00"}}),
        ),
    );
    let build = |built: &[Built]| match flight_of(&t, &Sessions::default(), built) {
        Ok(InFlight::Item(f)) => f.stages[0].session.clone(),
        other => panic!("{other:?}"),
    };
    let named = Built {
        units: 2.0,
        lane: "tools".into(),
        ready: "abc1234 The tool.".into(),
        sid: "sid-tool".into(),
        ..Built::default()
    };
    let other = Built {
        units: 5.0,
        lane: "tools".into(),
        ready: "def5678 Another".into(),
        sid: "sid-other".into(),
        ..Built::default()
    };
    assert_eq!(build(&[named.clone(), other.clone()]), "sid-tool");
    assert_eq!(
        build(&[other]),
        "",
        "another item's session is never offered"
    );
    assert_eq!(build(&[]), "");
}

fn at_build(t_name: &str, item: &str, size: &str, stage: &str) -> Tools {
    world(
        t_name,
        &standing_val(
            &json!({"item": item, "size": size, "stage": stage, "since": "2026-10-30T10:00:00", "by": "runner"}),
        ),
    )
}

fn names(f: &Flight) -> Vec<StageName> {
    f.stages.iter().map(|s| s.name).collect()
}

const WITH_PLAN: [StageName; 5] = [
    StageName::Plan,
    StageName::Build,
    StageName::Check,
    StageName::Merge,
    StageName::Live,
];

#[test]
fn a_plan_session_running_shows_plan_running_and_build_waiting() {
    let t = at_build("plan-runs", "Another tool.", "M", "build");
    let sessions = Sessions {
        runner: vec![session("tools", "plan", "201", 4, "")],
        ..Sessions::default()
    };
    let f = match flight_of(&t, &sessions, &[]) {
        Ok(InFlight::Item(f)) => *f,
        other => panic!("{other:?}"),
    };
    assert_eq!(names(&f), WITH_PLAN);
    assert_eq!(
        (f.stages[0].state, f.stages[0].value.as_str()),
        (Running, "4")
    );
    assert_eq!(words(&f.stages[1]), (Waits, "–", "", "after the plan"));
}

#[test]
fn an_ended_plan_is_done_with_its_minutes_and_build_runs() {
    let t = at_build("plan-ended", "Another tool.", "M", "build");
    plan_ended(&t, "tools", "Another tool.");
    let f = item_of(&t);
    assert_eq!(
        words(&f.stages[0]),
        (Done, "12", "min", "10:00 – 10:12 · Opus 5.5 medium")
    );
    assert_eq!(f.stages[0].session, "sid-plan");
    assert_eq!(f.stages[1].state, Running);
}

#[test]
fn a_part_that_reuses_the_plan_shows_reused_and_no_session() {
    let t = at_build("plan-reused", "Another tool.", "M", "build");
    let f = match flight_with(
        &t,
        &Sessions::default(),
        &[],
        &["  part 2 reuses the plan a.md"],
    ) {
        Ok(InFlight::Item(f)) => *f,
        other => panic!("{other:?}"),
    };
    assert_eq!(words(&f.stages[0]), (Done, "✓", "", "reused the plan"));
    assert_eq!(f.stages[0].session, "");
}

#[test]
fn an_item_of_size_s_has_no_plan_step() {
    let t = at_build("plan-none", "The tool.", "S", "build");
    let f = match flight_with(
        &t,
        &Sessions::default(),
        &[],
        &["  part 2 reuses the plan a.md"],
    ) {
        Ok(InFlight::Item(f)) => *f,
        other => panic!("{other:?}"),
    };
    assert_eq!(names(&f), WITH_PLAN[1..]);
}

#[test]
fn a_planned_item_at_check_keeps_plan_done() {
    let t = at_build("plan-check", "Another tool.", "M", "check");
    plan_ended(&t, "tools", "Another tool.");
    let f = item_of(&t);
    assert_eq!(names(&f), WITH_PLAN);
    assert_eq!(f.stages[0].state, Done);
}

#[test]
fn a_plan_answers_size_is_looked_up_only_once() {
    let t = at_build("plan-size-kept", "Another tool.", "M", "build");
    plan_ended(&t, "tools", "Another tool.");
    let sessions = Sessions {
        runner: vec![session("tools", "plan", "201", 4, "")],
        ..Sessions::default()
    };
    let expected = || match flight_of(&t, &sessions, &[]) {
        Ok(InFlight::Item(f)) => f.stages[0].unit.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(expected(), "of ~12 min");
    std::fs::remove_file(t.path().join("queue/tools/another-tool.json")).unwrap();
    assert_eq!(expected(), "of ~12 min");
}

#[test]
fn an_unreadable_standing_file_is_red_not_none() {
    let t = Tools::new("tools-standing-unread");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    assert!(
        tools::record(&mut Kept::default(), &state, "standing-tools.json")
            .unwrap()
            .is_none()
    );
    std::fs::write(state.join("standing-tools.json"), [0xff, 0xfe]).unwrap();
    let why = tools::record(&mut Kept::default(), &state, "standing-tools.json")
        .unwrap_err()
        .to_string();
    assert_eq!(why, "state/standing-tools.json cannot be read");
}
