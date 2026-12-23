use crate::common;
use common::{Lanes, Tools, LOOPS};
use jiff::Timestamp;
use prw_dev::reader::doctors::{self, Down, Full};
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::holds::{At, By, Holds, Pause, Stop};
use prw_dev::reader::lanes;
use prw_dev::reader::procs::ps_lines;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::reader::stuck::{self, Seen, StuckRow, Tone};
use prw_dev::reader::watchdog::Watchdog;
use prw_dev::reader::{Kept, Moment};
use prw_dev::Error;
use serde_json::json;

const ONLY_QUEUE: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

fn dog(running: bool, full: Vec<Full>) -> Watchdog {
    Watchdog {
        running: Ok(running),
        doctors: 0,
        full,
        each: vec![],
        last: String::new(),
    }
}

fn rows_of(
    w: &Lanes,
    said: &[&str],
    queued: &[(&'static str, usize)],
    dog: &Watchdog,
    stop: bool,
) -> Vec<StuckRow> {
    rows_held(w, said, queued, dog, stop, &Holds::default())
}

fn rows_held(
    w: &Lanes,
    said: &[&str],
    queued: &[(&'static str, usize)],
    dog: &Watchdog,
    stop: bool,
    held: &Holds,
) -> Vec<StuckRow> {
    let log = w.log(said);
    let own = lanes::split(&log)
        .into_iter()
        .find(|(k, _)| *k == "queue")
        .unwrap()
        .1;
    let runners = w.runners(said);
    stuck::rows(&Seen {
        runners: &runners,
        queued,
        lines: &own,
        own_failed: &[],
        dog,
        stop,
        held,
    })
}

fn whats(rows: &[StuckRow]) -> Vec<(&str, Tone)> {
    rows.iter().map(|r| (r.what.as_str(), r.tone)).collect()
}

#[test]
fn a_stop_line_gives_a_red_row_with_its_time_and_an_empty_queue_gives_none() {
    let w = Lanes::new("stuck-stop", "  1     0    10:00 launchd\n");
    let rows = rows_of(
        &w,
        &[
            "10:00 start: Fix the thing",
            "10:05 stopping: the build session did not finish",
        ],
        &[],
        &dog(true, vec![]),
        false,
    );
    assert_eq!(
        whats(&rows),
        vec![(
            "runner stopped: the build session did not finish",
            Tone::Error
        )]
    );
    assert_eq!(
        (rows[0].since.as_str(), rows[0].key.as_str()),
        ("10:05", "stopped:10:05:Fix the thing")
    );
    let rows = rows_of(
        &w,
        &[
            "10:00 start: Fix the thing",
            "10:05 stopping: the queue is empty",
        ],
        &[],
        &dog(true, vec![]),
        false,
    );
    assert_eq!(rows, vec![]);
}

#[test]
fn a_fail_line_after_the_last_pass_is_a_row_and_a_later_push_clears_it() {
    let w = Lanes::new("stuck-fail", LOOPS);
    let fail = "10:10   FAIL tests.test_a.A.test_b: AssertionError: 1 != 2";
    let rows = rows_of(
        &w,
        &["10:00 start: x", fail],
        &[],
        &dog(true, vec![]),
        false,
    );
    assert_eq!(
        whats(&rows),
        vec![("test_b failed: AssertionError: 1 != 2", Tone::Error)]
    );
    assert_eq!(rows[0].key, "failed:tests.test_a.A.test_b");
    let again = "10:12   ERROR tests.test_a.A.test_b: boom";
    let rows = rows_of(
        &w,
        &["10:00 start: x", fail, again],
        &[],
        &dog(true, vec![]),
        false,
    );
    assert_eq!(whats(&rows), vec![("test_b failed: boom", Tone::Error)]);
    let rows = rows_of(
        &w,
        &["10:00 start: x", fail, "10:20   pushed abc1234 to main"],
        &[],
        &dog(true, vec![]),
        false,
    );
    assert_eq!(rows, vec![]);
}

#[test]
fn the_failing_tests_read_from_the_log_alone() {
    let lines: Vec<String> = [
        "2026-10-30 09:00   FAIL tests.test_old.A.test_x: old",
        "2026-10-30 09:30   ALL CHECKS PASSED",
        "2026-10-30 10:00   FAIL tests.test_a.A.test_b: first",
        "not stamped   FAIL tests.test_c.A.test_d: no stamp",
        "2026-10-30 10:05   FAIL tests.test_a.A.test_b: second",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(
        stuck::failing(&lines),
        vec![("tests.test_a.A.test_b".to_string(), "second".to_string())]
    );
    let long = format!("2026-10-30 10:00   FAIL t.A.b: {}", "x".repeat(300));
    assert_eq!(stuck::failing(&[long])[0].1.len(), 200);
}

#[test]
fn a_bug_runner_that_is_not_running_with_bugs_queued_is_amber() {
    let w = Lanes::new("stuck-off", ONLY_QUEUE);
    let rows = rows_of(
        &w,
        &["10:00 start: x"],
        &[("bugs", 3)],
        &dog(true, vec![]),
        false,
    );
    assert_eq!(
        whats(&rows),
        vec![("3 bugs wait: the bug runner is not running", Tone::Warning)]
    );
    assert_eq!(rows[0].key, "bugs-off");
    assert_eq!(
        rows_of(
            &w,
            &["10:00 start: x"],
            &[("bugs", 0)],
            &dog(true, vec![]),
            false
        ),
        vec![]
    );
    assert_eq!(
        rows_of(
            &w,
            &["10:00 start: x"],
            &[("bugs", 3)],
            &dog(true, vec![]),
            true
        ),
        vec![]
    );
    let rows = rows_of(
        &w,
        &["10:00 start: x"],
        &[("testfix", 1), ("refactor", 2)],
        &dog(true, vec![]),
        false,
    );
    let words: Vec<&str> = rows.iter().map(|r| r.what.as_str()).collect();
    assert_eq!(
        words,
        vec![
            "1 failing test wait: the tests runner is not running",
            "2 Refactor items wait: the Refactor runner is not running"
        ]
    );
}

#[test]
fn the_watchdog_off_while_a_runner_runs_is_no_stuck_row() {
    let w = Lanes::new("stuck-dog", LOOPS);
    assert_eq!(
        rows_of(&w, &["10:00 start: x"], &[], &dog(false, vec![]), false),
        vec![]
    );
}

#[test]
fn red_rows_come_first_and_a_key_is_told_once() {
    let w = Lanes::new("stuck-order", ONLY_QUEUE);
    let said = [
        "10:00 start: x",
        "10:10   FAIL t.A.b: boom",
        "10:10   FAIL t.A.b: boom",
    ];
    let rows = rows_of(&w, &said, &[("bugs", 2)], &dog(true, vec![]), false);
    let kinds: Vec<Tone> = rows.iter().map(|r| r.tone).collect();
    assert_eq!(kinds, vec![Tone::Error, Tone::Warning]);
}

const TRIES: [i64; 3] = [3600, 7200, 10800];

struct Gone {
    w: Lanes,
    full: Vec<Full>,
}

fn gone(name: &str, stopped: bool) -> (Gone, Vec<&'static str>) {
    let w = Lanes::new(name, if stopped { ONLY_QUEUE } else { LOOPS });
    let now = w.now.as_second();
    let tries: Vec<String> = TRIES.iter().map(|ago| (now - ago).to_string()).collect();
    w.t.file(
        "state/lane-bugs.json",
        &json!({"tries": tries.join(" ")}).to_string(),
    );
    let (_, full, _) = doctors::read(&mut Kept::default(), &w.t.path().join("state"), now);
    assert_eq!(full.len(), 1, "{full:?}");
    let said = if stopped {
        vec!["10:00 [bugs] start: Bug X", "10:05 [bugs] stopping: boom"]
    } else {
        vec!["10:00 start: x"]
    };
    (Gone { w, full }, said)
}

fn down(
    g: &mut Gone,
    said: &[&str],
    flights: &[(&'static str, Result<InFlight, Error>)],
) -> Vec<StuckRow> {
    let runners = g.w.runners(said);
    let table = Ok(g.w.table.clone());
    let with = Down {
        runners: &runners,
        flights,
        held: &g.w.held,
        table: &table,
        panes: &g.w.panes,
        state: &g.w.t.path().join("state"),
        now: Timestamp::now(),
    };
    doctors::down(&mut g.full, &with);
    let own = vec![];
    let rows = stuck::rows(&Seen {
        runners: &runners,
        queued: &[],
        lines: &own,
        own_failed: &[],
        dog: &dog(true, g.full.clone()),
        stop: g.w.held.stop.is_some(),
        held: &g.w.held,
    });
    rows.into_iter()
        .filter(|r| r.key.starts_with("doctors:"))
        .collect()
}

#[test]
fn a_lane_out_of_doctors_is_red_when_gone_and_amber_with_its_session_up_and_fresh() {
    let (mut g, said) = gone("stuck-doctors-gone", true);
    let rows = down(&mut g, &said, &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].tone, Tone::Error);
    assert!(
        rows[0]
            .what
            .starts_with("bug runner: 3 of 3 doctors used, next free at "),
        "{}",
        rows[0].what
    );
    assert_eq!(rows[0].key, format!("doctors:bugs:{}", g.full[0].free));
    let (mut g, said) = gone("stuck-doctors-up", false);
    let rows = down(&mut g, &said, &[]);
    assert_eq!(
        rows.iter().map(|r| r.tone).collect::<Vec<_>>(),
        vec![Tone::Warning]
    );
}

#[test]
fn a_runner_that_ended_with_no_word_is_down_unless_you_switched_it_off() {
    let (mut g, _) = gone("stuck-doctors-silent", true);
    let said = ["10:00 [bugs] start: Bug X"];
    let tones = |rows: Vec<StuckRow>| rows.iter().map(|r| r.tone).collect::<Vec<_>>();
    assert_eq!(tones(down(&mut g, &said, &[])), vec![Tone::Error]);
    let (mut g, _) = gone("stuck-doctors-switched-off", true);
    g.w.held.off = vec!["bugs".into()];
    assert_eq!(tones(down(&mut g, &said, &[])), vec![Tone::Warning]);
}

#[test]
fn a_stuck_stage_in_the_lanes_flight_makes_it_down() {
    let (mut g, said) = gone("stuck-doctors-stage", false);
    let mut build = Stage::new(StageName::Build, StageState::Running, "90", "min", "", 1.0);
    build.stuck = true;
    let item = Flight {
        item: "Bug X".into(),
        commit: String::new(),
        pushed: None,
        size: None,
        kind: None,
        units: None,
        usual: None,
        stages: vec![build],
        since: String::new(),
        by: None,
        release_eta: String::new(),
        priority: prw_dev::reader::items::Priority::Medium,
        check_logs: vec![],
        parts: None,
        step: None,
        earlier: String::new(),
        source: None,
        estimate: None,
    };
    let rows = down(
        &mut g,
        &said,
        &[("bugs", Ok(InFlight::Item(Box::new(item))))],
    );
    assert_eq!(
        rows.iter().map(|r| r.tone).collect::<Vec<_>>(),
        vec![Tone::Error]
    );
}

#[test]
fn your_stop_your_pause_and_a_planned_restart_leave_no_red_row() {
    let amber = |rows: Vec<StuckRow>| rows.iter().map(|r| r.tone).collect::<Vec<_>>();
    let (mut g, said) = gone("stuck-doctors-stop", true);
    g.w.held.stop = Some(Stop::default());
    assert_eq!(
        amber(down(&mut g, &said, &[])),
        vec![Tone::Warning],
        "your Stop"
    );
    let (mut g, said) = gone("stuck-doctors-pause", true);
    g.w.held.pause = Some(Pause {
        by: By::You,
        since: Ok("09:00".into()),
        waiting_for: vec![],
        why: String::new(),
    });
    assert_eq!(
        amber(down(&mut g, &said, &[])),
        vec![Tone::Warning],
        "your Pause"
    );
    let (mut g, said) = gone("stuck-doctors-own", true);
    g.w.held.lanes.insert("bugs".into(), Ok("09:00".into()));
    assert_eq!(
        amber(down(&mut g, &said, &[])),
        vec![Tone::Warning],
        "the runner's own Pause"
    );
    let (mut g, said) = gone("stuck-doctors-restart", true);
    g.w.t.file("state/.restart-pr-watch-bugs", "");
    assert_eq!(
        amber(down(&mut g, &said, &[])),
        vec![Tone::Warning],
        "a planned restart"
    );
}

#[test]
fn a_loop_is_down_when_its_tmux_tree_is_empty_unless_you_turned_it_off() {
    let mut w = Lanes::new("stuck-loop", LOOPS);
    let now = w.now.as_second();
    let tries: Vec<String> = TRIES.iter().map(|ago| (now - ago).to_string()).collect();
    w.t.file(
        "state/lane-errors.json",
        &json!({"tries": tries.join(" ")}).to_string(),
    );
    let state = w.t.path().join("state");
    let full = |w: &Lanes| {
        let mut full = doctors::read(&mut Kept::default(), &state, now).1;
        let table = Ok(w.table.clone());
        doctors::down(
            &mut full,
            &Down {
                runners: &[],
                flights: &[],
                held: &w.held,
                table: &table,
                panes: &w.panes,
                state: &state,
                now: Timestamp::now(),
            },
        );
        full
    };
    assert_eq!(
        full(&w)
            .iter()
            .map(|f| (f.lane.as_str(), f.down))
            .collect::<Vec<_>>(),
        vec![("errors", true)],
        "no pane, no tree"
    );
    w.panes.push(("pr-watch-errors".into(), "500".into()));
    w.table = ps_lines(&format!(
        "{LOOPS}  500     1    10:00 /bin/bash /x/errors-loop.sh\n"
    ));
    assert!(!full(&w)[0].down, "its tree has a process");
    w.held.off = vec!["errors".into()];
    assert!(!full(&w)[0].down, "you turned it off");
}

#[test]
fn the_overlay_makes_the_time_the_stuck_rows_and_the_build_lock_and_counts_a_lock_it_cannot_read() {
    let t = Tools::new("stuck-overlay");
    t.file("state/queue.log", "");
    t.file("state/origin-lock.json", "{not json");
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let now = made["now"].as_str().expect("the time");
    assert!(now.len() == 5 && now.as_bytes()[2] == b':', "{now}");
    assert!(made["stuck"].is_array(), "{}", made["stuck"]);
    let unread: Vec<&str> = made["unread"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x.as_str())
        .collect();
    assert!(
        unread
            .iter()
            .any(|x| x.starts_with("Builds: ") && x.contains("origin-lock.json")),
        "{unread:?}"
    );
    assert!(
        made["build_lock"]["Err"].is_string(),
        "{}",
        made["build_lock"]
    );
}

#[test]
fn the_items_own_failed_tests_come_from_its_suite_log() {
    let t = Tools::new("stuck-own");
    let d = "-".repeat(70);
    let log = format!(
        "== tests\nFAIL: test_x (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"a.py\", line 12, in test_x\nAssertionError: 1 != 2\n\nERROR: test_y (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"a.py\", line 20, in test_y\nKeyError: 'k'\n"
    );
    t.file("sessions/suite-abc1234.log", &log);
    let got = stuck::failed_in(&t.path().join("sessions/suite-abc1234.log"));
    let want = [
        ("test_app.Built.test_x", "AssertionError: 1 != 2"),
        ("test_app.Built.test_y", "KeyError: 'k'"),
    ];
    assert_eq!(got, want.map(|(a, b)| (a.to_string(), b.to_string())));
    assert_eq!(
        stuck::failed_in(&t.path().join("sessions/suite-gone.log")),
        vec![],
        "no log yet"
    );
}

#[test]
fn an_off_worker_says_its_number() {
    let w = Lanes::new("stuck-worker", ONLY_QUEUE);
    w.t.file("state/sessions.json", r#"{"bugs":{"workers":2}}"#);
    let rows = rows_of(
        &w,
        &["10:00 start: x"],
        &[("bugs", 2)],
        &dog(true, vec![]),
        false,
    );
    let words: Vec<&str> = rows.iter().map(|r| r.what.as_str()).collect();
    assert_eq!(
        words,
        vec![
            "2 bugs wait: the bug runner is not running",
            "2 bugs wait: worker 2 of the bug runner is not running"
        ]
    );
}

fn full(lane: &str, name: &str) -> Full {
    Full {
        lane: lane.into(),
        name: name.into(),
        used: 3,
        free: "14:44".into(),
        down: true,
    }
}

#[test]
fn a_full_doctor_cap_does_not_mark_a_healthy_build_stuck() {
    let (mut g, said) = gone("stuck-doctors-healthy-build", false);
    let build = Stage::new(StageName::Build, StageState::Running, "3", "min", "", 0.2);
    let item = Flight {
        item: "Bug X".into(),
        commit: String::new(),
        pushed: None,
        size: None,
        kind: None,
        units: None,
        usual: None,
        stages: vec![build],
        since: "10:00".into(),
        by: None,
        release_eta: String::new(),
        priority: prw_dev::reader::items::Priority::Medium,
        check_logs: vec![],
        parts: None,
        step: None,
        earlier: String::new(),
        source: None,
        estimate: None,
    };
    let flights = [("bugs", Ok(InFlight::Item(Box::new(item))))];
    let rows = down(&mut g, &said, &flights);
    assert_eq!(stuck::of_lane(&rows, "bugs"), None);
}

#[test]
fn a_doctors_row_names_its_lane() {
    let w = Lanes::new("stuck-doctors-lane", LOOPS);
    let dog = dog(
        true,
        vec![full("refactor", "Refactor"), full("runner", "App")],
    );
    let rows = rows_of(&w, &["10:00 start: x"], &[], &dog, false);
    let lane_of = |name: &str| {
        rows.iter()
            .find(|r| r.what.starts_with(name))
            .map(|r| r.lane.as_str())
    };
    assert_eq!(lane_of("Refactor"), Some("refactor"));
    assert_eq!(lane_of("App"), Some("queue"));
    assert_eq!(
        stuck::of_lane(&rows, "refactor").map(|r| r.key.as_str()),
        Some("doctors:refactor:14:44")
    );
}

fn running_push() -> Vec<Stage> {
    vec![
        Stage::new(StageName::Check, StageState::Done, "", "", "", 1.0),
        Stage::new(StageName::Push, StageState::Running, "26", "min", "", 1.0),
    ]
}

fn row_saying(what: &str) -> StuckRow {
    StuckRow {
        key: "doctors:tools:14:44".into(),
        tone: Tone::Warning,
        what: what.into(),
        since: String::new(),
        lane: "tools".into(),
    }
}

#[test]
fn one_row_feeds_all_three() {
    let first = row_saying("Tools: 3 of 3 doctors used, next free at 14:44");
    let second = row_saying("Tools: 3 of 3 doctors used, next free at 15:10");
    let rows = [first.clone()];
    assert_eq!(stuck::of_lane(&rows, "tools"), Some(&first));
    assert_eq!(stuck::of_lane(&rows, "bugs"), None);
    let one = stuck::on_stages(&running_push(), Some(&first));
    let two = stuck::on_stages(&running_push(), Some(&second));
    assert_eq!(
        (one[1].stuck, one[1].detail.as_str(), one[1].value.as_str()),
        (
            true,
            "3 of 3 doctors used, next free at 14:44 · left for you",
            "26"
        )
    );
    assert_eq!(
        two[1].detail,
        "3 of 3 doctors used, next free at 15:10 · left for you"
    );
    assert!(!one[0].stuck);
    assert_eq!(stuck::on_stages(&running_push(), None), running_push());
}

#[test]
fn a_hang_stuck_stage_gets_no_second_line() {
    let mut stages = running_push();
    stages[1].stuck = true;
    stages[1].detail = "no line for 40 min".into();
    let got = stuck::on_stages(&stages, Some(&row_saying("Tools: 3 of 3 doctors used")));
    assert_eq!(got, stages);
}

#[test]
fn a_stuck_row_marks_the_running_stage() {
    let doctors = row_saying("Push: 3 of 3 doctors used, next free at 14:44");
    let got = stuck::on_stages(&running_push(), Some(&doctors));
    assert_eq!(
        (got[1].stuck, got[1].detail.as_str()),
        (
            true,
            "3 of 3 doctors used, next free at 14:44 · left for you"
        )
    );
}

#[test]
fn a_lane_paused_by_you_makes_no_off_row() {
    let w = Lanes::new("stuck-paused", ONLY_QUEUE);
    let queued = [("bugs", 2)];
    let said = ["10:00 start: x"];
    assert_eq!(
        rows_held(
            &w,
            &said,
            &queued,
            &dog(true, vec![]),
            false,
            &Holds::default()
        )
        .len(),
        1
    );
    let mut held = Holds::default();
    held.lanes.insert("bugs".into(), At::Ok("10:00".into()));
    let rows = rows_held(&w, &said, &queued, &dog(true, vec![]), false, &held);
    assert!(rows.iter().all(|r| r.key != "bugs-off"), "{rows:?}");
}

#[test]
fn a_lane_off_for_restart_on_new_code_makes_no_off_row() {
    let w = Lanes::new("stuck-restarting", ONLY_QUEUE);
    let queued = [("bugs", 2)];
    let said = ["10:00 start: x"];
    let mut held = Holds::default();
    held.stops
        .insert("bugs".into(), "a restart on new code".into());
    let rows = rows_held(&w, &said, &queued, &dog(true, vec![]), false, &held);
    assert!(rows.iter().all(|r| r.key != "bugs-off"), "{rows:?}");
    held.stops.insert("bugs".into(), "stopped by you".into());
    let rows = rows_held(&w, &said, &queued, &dog(true, vec![]), false, &held);
    assert!(rows.iter().any(|r| r.key == "bugs-off"), "{rows:?}");
}

#[test]
fn a_worker_tmux_name_keeps_its_worker_number() {
    use prw_dev::ship::lane::Lane;
    assert_eq!(
        Lane::of("tools", "1", "", "").tmux(),
        "pr-watch-tools-runner"
    );
    assert_eq!(
        Lane::of("tools", "2", "", "").tmux(),
        "pr-watch-tools-runner-2"
    );
    assert_eq!(Lane::of("", "2", "", "").tmux(), "pr-watch-queue-2");
    assert_eq!(Lane::of("bugs", "3", "", "").tmux(), "pr-watch-bugs-3");
}

#[test]
fn scaled_down_worker_emits_no_stuck_row() {
    let w = Lanes::new("stuck-scale-down", LOOPS);
    w.t.file("state/sessions.json", r#"{"bugs":{"workers":2}}"#);
    let rows = rows_of(
        &w,
        &[
            "10:00 [bugs 2] start: Fix a bug",
            "10:05 [bugs 2] stopped: the lane's workers went down to 1; this one ends",
        ],
        &[("bugs", 1)],
        &dog(true, vec![]),
        false,
    );
    assert!(
        rows.iter()
            .all(|r| !r.key.starts_with("bugs2-stopped") && r.key != "bugs2-off"),
        "{rows:?}"
    );
}

#[test]
fn code_change_restart_in_grace_window_emits_no_stuck_row() {
    let w = Lanes::new("stuck-code-change-grace", LOOPS);
    let rows = rows_of(
        &w,
        &[
            "10:28 [testfix] its code changed: it starts again on the new files",
            "10:29 [refactor] its code changed: it starts again on the new files",
        ],
        &[("testfix", 1), ("refactor", 1)],
        &dog(true, vec![]),
        false,
    );
    assert!(
        rows.iter().all(|r| {
            !r.key.starts_with("testfix-stopped")
                && !r.key.starts_with("refactor-stopped")
                && r.key != "testfix-off"
                && r.key != "refactor-off"
        }),
        "{rows:?}"
    );
}
