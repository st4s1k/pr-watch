// The Tools lane read by the window from real files in a temp tools folder: state/tools-flight.json as whoever builds writes
// it, the item files of dev/queue/tools, the holds, and a temp git repo for the clone check. Four stages (Build and Check run
// with their minutes, Merge and Live are held), the queue with the item in flight first, a pause that takes minutes off, a
// failed check with its fix session, and a record that is no JSON shown red.
mod common;
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::flight::{By, Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::queue::{self, Prices};
use prw_dev::reader::runner::Runner;
use prw_dev::reader::sessions::Sessions;
use prw_dev::reader::shipping::StageState::{Done, Failed, Held, Running, Waits};
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::reader::{tools, Kept};
use common::{at, commit_files, session, Tools};
use serde_json::{json, Value};

/// A tools folder with two items in dev/queue/tools and this record
fn world(name: &str, record: Value) -> Tools {
    let t = Tools::new(name);
    t.item("tools", "the-tool", json!({"title": "The tool.", "size": "S", "kind": "behaviour"}));
    t.item("tools", "another-tool", json!({"title": "Another tool.", "size": "M", "kind": "feature"}));
    t.file("state/tools-flight.json", &record.to_string());
    t
}

/// The In flight of the Tools lane at 10:30
fn flight_of(t: &Tools, sessions: &Sessions, built: &[Built]) -> Result<InFlight, String> {
    let record = tools::record(&mut Kept::default(), &t.path().join("state"));
    tools::read(&mut Kept::default(), t.path(), &record, sessions, built, at("2026-10-30 10:30"))
}

fn item_of(t: &Tools) -> Flight {
    match flight_of(t, &Sessions::default(), &[]) {
        Ok(InFlight::Item(f)) => f,
        other => panic!("no item in flight: {other:?}"),
    }
}

fn words(s: &Stage) -> (prw_dev::reader::shipping::StageState, &str, &str, &str) {
    (s.state, s.value.as_str(), s.unit.as_str(), s.detail.as_str())
}

/// The Tools queue's titles, with the one marked as being built
fn queue_of(t: &Tools) -> Vec<(String, bool)> {
    let runners: Vec<(&'static str, Result<Runner, String>)> = vec![];
    let record = tools::record(&mut Kept::default(), &t.path().join("state"));
    let prices = Prices { built: &[], usual: &[], unit: None, tools_ran: None };
    let all = queue::read(&mut Kept::default(), t.path(), &runners, &record, &prices, at("2026-10-30 10:30").into());
    let tools = all.into_iter().find(|(k, _)| *k == "tools").unwrap().1;
    tools.rows.into_iter().map(|r| (r.title, r.building)).collect()
}

#[test]
fn a_vip_item_in_flight_is_vip() {
    let t = world("vip", json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00", "by": "runner"}));
    assert!(!item_of(&t).vip, "no mark");
    t.file("state/vip-tools.json", r#"[{"title": "The tool."}]"#);
    assert!(item_of(&t).vip, "its id is marked");
}

#[test]
fn a_record_at_build_shows_build_running_and_the_item_first_in_the_queue_marked() {
    let t = world("build", json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00", "note": "building again", "by": "runner"}));
    let f = item_of(&t);
    assert_eq!((f.item.as_str(), f.size, f.kind, f.by, f.since.as_str()), ("The tool", Some(Size::S), Some(Kind::Behaviour), Some(By::Runner), "10:00"));
    let names: Vec<_> = f.stages.iter().map(|s| s.name).collect();
    assert_eq!(names, [StageName::Build, StageName::Check, StageName::Merge, StageName::Live]);
    assert_eq!(words(&f.stages[0]), (Running, "30", "min", "building again"));
    assert_eq!(words(&f.stages[1]), (Waits, "–", "", "tests and the type check"));
    assert_eq!(words(&f.stages[2]), (Waits, "–", "", "onto main, pushed"));
    assert_eq!(words(&f.stages[3]), (Waits, "–", "", "after the runners' restart"));
    assert_eq!(queue_of(&t), [("The tool".to_string(), true), ("Another tool".to_string(), false)], "the item in flight first and marked");
}

#[test]
fn a_record_at_merge_shows_merge_held_with_no_counter_and_the_item_out_of_the_queue() {
    let record = json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "merge", "since": "2026-10-30T10:00:00",
        "at": {"build": "2026-10-30T10:00:00", "check": "2026-10-30T10:20:00", "merge": "2026-10-30T10:25:00"}});
    let t = world("merge", record);
    let f = item_of(&t);
    assert_eq!(words(&f.stages[0]), (Done, "20", "min", "built"));
    assert_eq!(words(&f.stages[1]), (Done, "5", "min", "passed"));
    assert_eq!(words(&f.stages[2]), (Held, "–", "", "onto main, pushed"), "held, not counting");
    assert_eq!(f.stages[3].state, Waits);
    assert_eq!(queue_of(&t), [("Another tool".to_string(), false)], "it waits to merge: it is no queue item any more");
    // at live the same
    t.file("state/tools-flight.json", &json!({"item": "The tool.", "stage": "live", "since": "2026-10-30T10:00:00", "at": {"live": "2026-10-30T10:25:00"}}).to_string());
    assert_eq!(words(&item_of(&t).stages[3]), (Held, "–", "", "after the runners' restart"));
    assert_eq!(queue_of(&t).len(), 1);
}

#[test]
fn a_pause_takes_its_minutes_off_and_a_paused_stage_stops_at_the_pause() {
    let held = json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:00:00", "held": {"build": 1200}});
    let t = world("held", held);
    assert_eq!(item_of(&t).stages[0].value, "10", "30 min of wall clock, 20 of them held by a pause");
    // paused now: it stops counting at the pause (the earlier of the top Pause and its own)
    t.file("state/tools-flight.json", &json!({"item": "The tool.", "stage": "build", "since": "2026-10-30T10:00:00"}).to_string());
    t.file("state/holds.json", &json!({"paused": {"all": "2026-10-30T10:20:00", "tools": "2026-10-30T10:15:00"}}).to_string());
    assert_eq!(item_of(&t).stages[0].value, "15");
}

#[test]
fn a_failed_check_says_what_when_and_for_how_long_a_fix_session_works() {
    let record = json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:00:00",
        "at": {"build": "2026-10-30T10:00:00", "check": "2026-10-30T10:05:00"}, "failed": {"what": "the type check", "at": "2026-10-30T10:10:00"}});
    let f = item_of(&world("failed", record));
    assert_eq!(words(&f.stages[1]), (Failed, "10:10", "", "the type check failed · a fix session works on it · 20 min"));
    assert_eq!(f.stages[0].state, Done);
}

#[test]
fn live_waits_for_the_runner_once_the_clone_has_main_and_keeps_its_note_before() {
    let record = json!({"item": "The tool.", "stage": "live", "since": "2026-10-30T10:00:00", "note": "waits: the runners restart"});
    let t = world("clone", record);
    let first = commit_files(&t, "First", &[("a.txt", "x")]);
    let second = commit_files(&t, "Second", &[("b.txt", "y")]);
    let repo = t.path().parent().unwrap();
    let git = |args: &[&str]| common::git(repo, &common::ago(0), args);
    git(&["checkout", "-q", "-B", "main", &first]);
    git(&["update-ref", "refs/remotes/origin/main", &first]);
    assert_eq!(item_of(&t).stages[3].detail, "waits for the runner", "origin/main is an ancestor of main: the clone has it");
    git(&["update-ref", "refs/remotes/origin/main", &second]);
    assert_eq!(item_of(&t).stages[3].detail, "waits: the runners restart", "main is behind origin/main: the note stays");
    // no main at all: git cannot say, which is an error, never a guess
    git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let why = flight_of(&t, &Sessions::default(), &[]).unwrap_err();
    assert!(why.contains("git merge-base of origin/main failed"), "{why}");
    // a note that does not start with waits: is never looked at
    t.file("state/tools-flight.json", &json!({"item": "The tool.", "stage": "live", "since": "2026-10-30T10:00:00", "note": "restarting"}).to_string());
    assert_eq!(item_of(&t).stages[3].detail, "restarting");
}

#[test]
fn by_hand_says_by_hand_and_has_no_cost() {
    let t = world("hand", json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00", "by": "hand"}));
    let built = [Built { units: 2.0, size: "S".into(), kind: "behaviour".into(), lane: "tools".into(), ready: "abc1234 The tool.".into(), ..Built::default() }];
    let hand = match flight_of(&t, &Sessions::default(), &built) {
        Ok(InFlight::Item(f)) => f,
        other => panic!("{other:?}"),
    };
    assert_eq!((hand.by, hand.units, hand.usual), (Some(By::Hand), None, None));
}

#[test]
fn what_the_build_cost_is_its_session_while_it_builds_then_the_finished_build_that_names_it() {
    let t = world("cost", json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": "build", "since": "2026-10-30T10:00:00"}));
    let mut running = Sessions::default();
    running.runner = vec![session("tools", "build", "401", 9, "")];
    let units = |sessions: &Sessions, built: &[Built]| match flight_of(&t, sessions, built) {
        Ok(InFlight::Item(f)) => (f.units, f.usual),
        other => panic!("{other:?}"),
    };
    let named = Built { units: 2.0, size: "S".into(), kind: "behaviour".into(), lane: "tools".into(), ready: "abc1234 The tool.".into(), ..Built::default() };
    let other = Built { units: 5.0, lane: "tools".into(), ready: "def5678 Another".into(), ..Built::default() };
    // building: its session's cost so far, and a build like it usually costs the middle of those that finished
    assert_eq!(units(&running, &[named.clone()]), (Some(0.59), Some(2.0)));
    // building with no session of its own (paused, between sessions): not known, never an earlier item's cost
    assert_eq!(units(&Sessions::default(), &[named.clone(), other.clone()]).0, None);
    // checked, merged or live: the build that finished and names its title, else the newest tools build, else none
    let record = |stage: &str| t.file("state/tools-flight.json", &json!({"item": "The tool.", "size": "S", "kind": "behaviour", "stage": stage, "since": "2026-10-30T10:00:00", "at": {"build": "2026-10-30T09:00:00", "check": "2026-10-30T10:00:00"}}).to_string());
    record("check");
    assert_eq!(units(&Sessions::default(), &[named.clone(), other.clone()]).0, Some(2.0), "the one that names its title");
    assert_eq!(units(&Sessions::default(), &[other]).0, Some(5.0), "else the newest tools build");
    assert_eq!(units(&Sessions::default(), &[]).0, None, "none to go by: not known, never 0");
}

#[test]
fn a_record_that_is_no_json_or_has_a_word_the_window_does_not_know_is_red() {
    let t = world("bad", json!({}));
    for (text, why) in [
        ("{ not json", "state/tools-flight.json is not JSON"),
        ("[1, 2]", "state/tools-flight.json is not a record"),
        (r#"{"item": "X", "stage": "baking"}"#, "stage \"baking\" is not build, check, merge, live or done"),
        (r#"{"item": "X", "size": "XXL"}"#, "size \"XXL\" is not S, M, L or XL"),
        (r#"{"item": "X", "kind": "two words"}"#, "kind \"two words\" is not a kind"),
        (r#"{"item": "X", "by": "robot"}"#, "by \"robot\" is neither runner nor hand"),
    ] {
        t.file("state/tools-flight.json", text);
        let err = flight_of(&t, &Sessions::default(), &[]).unwrap_err();
        assert!(err.contains(why), "{text}: {err}");
    }
    // the runner says nothing of a record it cannot read, and the queue stays as its folder has it
    t.file("state/tools-flight.json", "{ not json");
    assert_eq!(queue_of(&t).len(), 2);
}

#[test]
fn a_time_or_a_count_it_cannot_read_is_red_and_one_it_is_not_given_is_not_known() {
    let t = world("strict", json!({}));
    for (record, why) in [
        (json!({"item": "X", "since": "yesterday"}), "since \"yesterday\" is not a time"),
        (json!({"item": "X", "at": {"build": "2026-10-30T09:00:00", "check": 5}}), "at check 5 is not a time"),
        (json!({"item": "X", "held": {"build": "a lot"}}), "held build \"a lot\" is not a number of seconds"),
        (json!({"item": "X", "stage": "check", "failed": {"what": "tests", "at": "never"}}), "failed.at \"never\" is not a time"),
    ] {
        t.file("state/tools-flight.json", &record.to_string());
        let err = flight_of(&t, &Sessions::default(), &[]).unwrap_err();
        assert!(err.contains(why), "{record}: {err}");
    }
    // a count written as digits is read as the runner's own tools read it
    t.file("state/tools-flight.json", &json!({"item": "X", "since": "2026-10-30T10:00:00", "held": {"build": "1200"}}).to_string());
    assert_eq!(item_of(&t).stages[0].value, "10");
    // no time at all for the stage it is in: its minutes are not known, never 0
    t.file("state/tools-flight.json", &json!({"item": "X", "stage": "build"}).to_string());
    let f = item_of(&t);
    assert_eq!((f.stages[0].value.as_str(), f.stages[0].unit.as_str(), f.since.as_str()), ("–", "", ""));
}

#[test]
fn no_record_or_one_that_says_done_is_no_item_in_flight() {
    let t = world("none", json!({"item": "The tool.", "stage": "done"}));
    assert_eq!(flight_of(&t, &Sessions::default(), &[]), Ok(InFlight::Nothing));
    std::fs::remove_file(t.path().join("state/tools-flight.json")).unwrap();
    assert_eq!(flight_of(&t, &Sessions::default(), &[]), Ok(InFlight::Nothing));
    assert_eq!(queue_of(&t).len(), 2);
}

#[test]
fn the_tools_record_names_its_check_log_by_its_branch() {
    let t = world("branch", json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:00:00", "branch": "tools/oak-and-elm"}));
    assert_eq!(item_of(&t).check_logs, [("check".to_string(), "sessions/tools-check-oak-and-elm.log".to_string())]);
    let t = world("nobranch", json!({"item": "The tool.", "stage": "check", "since": "2026-10-30T10:00:00"}));
    assert!(item_of(&t).check_logs.is_empty());
}
