use crate::common;
use common::{at, tagged_repo, Tools};
use jiff::Timestamp;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::holds::{self, Holds};
use prw_dev::reader::lanes::{self, calm};
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_dev::reader::runner::{self, Inputs, Runner, State};
use prw_dev::reader::sessions::{Cost, RunnerSession, Sessions};
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::Kept;
use prw_dev::Error;
use serde_json::json;
use std::fmt::Write as _;

const BOTH: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n  300     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

fn session(lane: &str, label: &str, pid: &str, minutes: u64) -> RunnerSession {
    RunnerSession {
        label: label.into(),
        pid: pid.into(),
        minutes,
        lane: lane.into(),
        cost: Ok(Cost::Units(0.59)),
        runs_on: Err("not read".into()),
        step: String::new(),
        step_words: String::new(),
        step_at: None,
        live: std::path::PathBuf::new(),
    }
}

struct Case {
    table: Result<Vec<Proc>, Error>,
    panes: Vec<(String, String)>,
    people: Sessions,
    held: Holds,
    gate: Option<GatePause>,
    agy: Vec<String>,
    now: Timestamp,
}

impl Case {
    fn new(table: &str) -> Case {
        let panes = [
            ("pr-watch-queue", "200"),
            ("pr-watch-bugs", "300"),
            ("pr-watch-tools-runner", "400"),
        ];
        Case {
            table: Ok(ps_lines(table)),
            panes: panes
                .iter()
                .map(|(s, p)| (s.to_string(), p.to_string()))
                .collect(),
            people: Sessions::default(),
            held: Holds::default(),
            gate: None,
            agy: vec![],
            now: at("2026-10-30 10:30"),
        }
    }

    fn read(&self, t: &Tools, lines: &[&str]) -> Vec<(&'static str, Result<Runner, Error>)> {
        t.file("state/queue.log", &format!("{}\n", lines.join("\n")));
        let log: Vec<String> = lines.iter().map(std::string::ToString::to_string).collect();
        let with = Inputs {
            table: &self.table,
            panes: &Ok(self.panes.clone()),
            sessions: &self.people,
            held: &self.held,
            gate: self.gate.clone(),
            agy: &self.agy,
            mac: &[],
            now: self.now,
        };
        runner::read(&mut Kept::default(), t.path(), &lanes::split(&log), &with)
    }
}

fn of(all: &[(&'static str, Result<Runner, Error>)], key: &str) -> Runner {
    all.iter()
        .find(|(k, _)| *k == key)
        .unwrap()
        .1
        .as_ref()
        .unwrap_or_else(|why| panic!("{key} is red: {why}"))
        .clone()
}

#[test]
fn a_start_line_with_a_build_session_builds_that_item() {
    let t = Tools::new("builds");
    let mut case = Case::new(&format!(
        "{BOTH}  201   200     9:00 claude -p go\n  301   300     4:00 claude -p go\n"
    ));
    case.people.runner = vec![
        session("", "build", "201", 9),
        session("bugs", "plan", "301", 4),
    ];
    let all = case.read(
        &t,
        &[
            "2026-10-30 10:00 start: Fix the thing (while the gate looks)",
            "2026-10-30 10:20 [bugs] start: Bug Y",
        ],
    );
    let (queue, bugs) = (of(&all, "queue"), of(&all, "bugs"));
    assert_eq!(
        (queue.state, bugs.state),
        (State::Building, State::Building)
    );
    let b = queue.building.unwrap();
    assert_eq!(
        (b.item.as_str(), b.minutes, b.ran),
        ("Fix the thing", 9, 30),
        "30 min since 10:00 at 10:30"
    );
    assert_eq!(b.cost, Ok(Cost::Units(0.59)));
    assert_eq!(
        bugs.building.unwrap().item,
        "Bug Y",
        "the bug runner's own line, its tag off"
    );
    assert!(queue.running && bugs.running);
    assert_eq!(
        of(&all, "testfix").state,
        State::Off,
        "no loop under the tests runner's session"
    );
}

#[test]
fn the_tests_jobs_lines_are_not_a_runners() {
    let line = |text: &str| format!("2026-10-30 {text}");
    let log: Vec<String> = [
        "09:00 tests v1.2.3: the changed files' tests (3 files since v1.2.2), beside the builds",
        "09:01 start: The item",
        "09:05   changed tests abc1234 (2 min): failed test_a - rerunning 1, 4 at a time · Ran 5 tests",
        "09:05     FAIL test_a.A.test_x: boom",
        "09:06   rerun passed: flakes under load",
        "09:06   flaky test_x: tests place 1 of 1",
        "09:07 tests v1.2.3: passed",
        "09:08   suite def5678: ALL CHECKS PASSED (Ran 9 tests in 1.0s) · 2 min",
    ]
    .iter()
    .map(|l| line(l))
    .collect();
    let split = lanes::split(&log);
    let queue = &split.iter().find(|(k, _)| *k == "queue").unwrap().1;
    assert_eq!(
        queue,
        &[log[1].clone(), log[7].clone()],
        "the job's start, suite, failures, rerun, flakes and end are not the runner's"
    );
    assert!(split
        .iter()
        .filter(|(k, _)| *k != "queue")
        .all(|(_, l)| l.is_empty()));
}

#[test]
fn a_ship_by_hands_lines_are_no_runners() {
    let log = ["2026-12-17 13:00 [hand]   abc1234 parses (the tests job tests its release)".into()];
    assert!(lanes::split(&log).iter().all(|(_, l)| l.is_empty()));
}

#[test]
fn the_gates_file_pauses_every_runner() {
    let t = Tools::new("note");
    let mut case = Case::new(BOTH);
    case.gate = Some(GatePause {
        until: "02:10".into(),
        next_look: "11:32".into(),
    });
    case.held.gate_wait = vec!["app".into(), "bugs".into()];
    let all = case.read(&t, &["2026-10-31 01:00 paused by the usage gate"]);
    for key in ["queue", "bugs"] {
        let runner = of(&all, key);
        let pause = runner.paused.clone().unwrap();
        assert_eq!(
            (runner.state, pause.until.as_str(), pause.next_look.as_str()),
            (State::Paused, "02:10", "11:32"),
            "{key}"
        );
    }
}

#[test]
fn only_a_runner_asleep_in_the_gates_wait_is_paused() {
    let t = Tools::new("own-wait");
    let mut case = Case::new(BOTH);
    case.gate = Some(GatePause {
        until: "02:10".into(),
        next_look: "11:32".into(),
    });
    case.held.gate_wait = vec!["bugs".into()];
    let all = case.read(&t, &["2026-10-31 01:00 [bugs] paused by the usage gate"]);
    assert_eq!(
        of(&all, "queue").state,
        State::Waiting,
        "the file holds, this runner never asked the gate"
    );
    assert_eq!(of(&all, "bugs").state, State::Paused);
}

#[test]
fn a_runner_asleep_in_the_wait_is_paused_with_no_file() {
    let t = Tools::new("own-wait-nofile");
    let mut case = Case::new(BOTH);
    case.held.gate_wait = vec!["bugs".into()];
    let all = case.read(&t, &["2026-10-31 01:00 [bugs] paused by the usage gate"]);
    assert_eq!(of(&all, "bugs").state, State::Paused);
}

#[test]
fn no_file_no_pause_whatever_an_old_line_says() {
    let t = Tools::new("nofile");
    let case = Case::new(BOTH);
    let log = [
        "Build paused: x. Room about 02:10",
        "2026-10-31 01:00 paused by the usage gate; looking again about 11:32",
    ];
    let queue = of(&case.read(&t, &log), "queue");
    assert_eq!(
        (queue.state, queue.paused),
        (State::Waiting, None),
        "the log says nothing of the gate any more"
    );
}

#[test]
fn a_runner_on_antigravity_is_not_paused_by_the_gate() {
    let t = Tools::new("agy");
    let mut case = Case::new(BOTH);
    case.gate = Some(GatePause::default());
    case.held.gate_wait = vec!["app".into(), "bugs".into()];
    case.agy = vec!["queue".into()];
    let all = case.read(&t, &["2026-10-31 01:00 paused by the usage gate"]);
    let queue = of(&all, "queue");
    assert_eq!(
        (queue.state, queue.paused),
        (State::Waiting, None),
        "its lane spends none of the week"
    );
    assert_eq!(
        of(&all, "bugs").state,
        State::Paused,
        "another runner is held"
    );
}

#[test]
fn an_empty_queue_stops_with_no_fault() {
    let t = Tools::new("empty");
    let case = Case::new(BOTH);
    let all = case.read(
        &t,
        &[
            "2026-10-30 09:00 [refactor] start: Refactor item",
            "2026-10-30 09:30 [refactor] stopping: the queue is empty",
        ],
    );
    let refactor = of(&all, "refactor");
    let why = refactor.stopped.clone().unwrap();
    assert_eq!((refactor.state, refactor.running), (State::Stopped, false));
    assert_eq!(
        (why.item.as_str(), why.why.as_str(), why.time.as_str()),
        ("Refactor item", "the queue is empty", "09:30")
    );
    assert!(calm(&why), "an empty queue is no fault");
    let broke = case.read(
        &t,
        &["2026-10-30 09:30 [refactor] stopping: the build broke"],
    );
    assert!(!calm(&of(&broke, "refactor").stopped.unwrap()));
    let mut all = case.read(
        &t,
        &["2026-10-30 09:30 [refactor] stopping: the build broke"],
    );
    runner::quiet(&mut all);
    let refactor = of(&all, "refactor");
    assert_eq!(
        (refactor.state, refactor.stopped),
        (State::Off, None),
        "stopped by you: no alarm, and one that ended says off"
    );
}

#[test]
fn a_stop_in_holds_json_reads_stopping() {
    let t = Tools::new("stopfile");
    t.file(
        "state/holds.json",
        &json!({"stopped": {
            "bugs": {"at": "2026-10-30 09:00", "why": ""},
            "refactor": {"at": "2026-10-30 09:00", "why": "", "by": "you"}
        }})
        .to_string(),
    );
    let mut case = Case::new(&format!(
        "{BOTH}  500     1    10:00 /x/board-window/target/release/prw-dev run loop\n"
    ));
    case.panes.push(("pr-watch-refactor".into(), "500".into()));
    case.held = holds::read(&mut Kept::default(), &t.path().join("state"));
    assert_eq!(
        case.held.stops.keys().collect::<Vec<_>>(),
        ["bugs", "refactor"],
        "holds.json by id"
    );
    let all = case.read(
        &t,
        &[
            "2026-10-30 09:00 start: x",
            "2026-10-30 09:05   build session: READY abc x",
        ],
    );
    assert_eq!(
        (of(&all, "bugs").state, of(&all, "refactor").state),
        (State::Stopping, State::Stopping)
    );
    assert_eq!(
        of(&all, "queue").state,
        State::Waiting,
        "a runner with no stop of its own goes on"
    );
}

#[test]
fn a_planned_restart_reads_restarting() {
    let t = Tools::new("restart");
    t.file("state/.restart-pr-watch-bugs", "");
    let mut case =
        Case::new("  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n");
    case.now = Timestamp::now();
    let all = case.read(&t, &["2026-10-30 09:00 [bugs] start: x"]);
    let bugs = of(&all, "bugs");
    assert_eq!(
        (bugs.state, bugs.running, bugs.stopped),
        (State::Restarting, true, None),
        "not alive, but restarting: running, no stop"
    );
    assert_eq!(of(&all, "testfix").state, State::Off);
}

#[test]
fn a_lane_at_the_ship_lock_runs() {
    let t = Tools::new("lock");
    t.file("state/.bugs-idle", "");
    let case = Case::new(BOTH);
    let waits = "2026-10-30 10:00 [bugs]   waits for the bug runner's release v1.2.3, then pushes the queue change";
    let all = case.read(&t, &[waits]);
    assert_eq!(
        of(&all, "bugs").state,
        State::Running,
        "at the ship lock: not waiting for an item"
    );
    let all = case.read(
        &t,
        &[
            waits,
            "2026-10-30 10:05 [bugs] start: later",
            "2026-10-30 10:06 [bugs]   build session: READY abc later",
        ],
    );
    assert_eq!(
        of(&all, "bugs").state,
        State::Waiting,
        "the lock is past: its idle mark says waiting"
    );
}

#[test]
fn a_pushed_commit_in_a_tag_reads_released_in_it() {
    let t = Tools::new("tagged");
    let sha = tagged_repo(&t, ("a.txt", "The item. More words"), &[]).remove(0);
    let case = Case::new(BOTH);
    let all = case.read(
        &t,
        &[
            "2026-10-30 10:00 start: The item",
            &format!("2026-10-30 10:10   {} parses", &sha[..7]),
            &format!("2026-10-30 10:12   pushed {sha} to main"),
        ],
    );
    let ship = of(&all, "queue").ship.unwrap();
    assert_eq!(
        (ship.check, ship.push, ship.release),
        (StageState::Done, StageState::Done, StageState::Done)
    );
    assert_eq!(
        (
            ship.version.as_str(),
            ship.title.as_str(),
            ship.pushed.as_deref()
        ),
        ("v1.2.3", "The item", Some(sha.as_str()))
    );
    assert_eq!(
        of(&all, "queue").state,
        State::Waiting,
        "all three done: shipping is over"
    );
}

#[test]
fn a_commit_of_only_building_md_reads_nothing_to_release() {
    let t = Tools::new("nothing");
    let sha = tagged_repo(
        &t,
        ("code.txt", "First"),
        &[(
            "BUILDING.md",
            "The notes. This was already shipped in v1.2.0",
        )],
    )
    .remove(1);
    let case = Case::new(BOTH);
    let all = case.read(
        &t,
        &[
            &format!("2026-10-30 10:10   {} parses", &sha[..7]),
            &format!("2026-10-30 10:12   pushed {sha} to main"),
            "2026-10-30 10:13   nothing to release",
        ],
    );
    let ship = of(&all, "queue").ship.unwrap();
    assert_eq!(
        (ship.release, ship.nothing, ship.shipped_in.as_deref()),
        (StageState::Done, true, Some("v1.2.0"))
    );
    assert_eq!(
        ship.version, "",
        "the tag holds the first commit, not this one"
    );
}

#[test]
fn a_ps_that_cannot_run_is_red_for_every_runner() {
    let t = Tools::new("nops");
    let mut case = Case::new("");
    case.table = Err(Error::Failed("ps: exit 1: operation not permitted".into()));
    let all = case.read(
        &t,
        &[
            "2026-10-30 09:00 start: x",
            "2026-10-30 09:05   build session: READY abc x",
        ],
    );
    assert_eq!(all.len(), 5);
    assert!(
        all.iter()
            .all(|(_, r)| r.as_ref().unwrap_err().to_string()
                == "ps: exit 1: operation not permitted")
    );
    let lines = runner::unread(&all);
    assert_eq!(lines.len(), 5);
    assert_eq!(
        lines[0],
        "Runners: App features: ps: exit 1: operation not permitted"
    );
    let gone = Case::new(BOTH);
    let bare = Tools::new("nolog");
    let with = Inputs {
        table: &gone.table,
        panes: &Ok(gone.panes.clone()),
        sessions: &gone.people,
        held: &gone.held,
        gate: None,
        agy: &[],
        mac: &[],
        now: gone.now,
    };
    let all = runner::read(&mut Kept::default(), bare.path(), &lanes::split(&[]), &with);
    assert!(all
        .iter()
        .all(|(_, r)| r.as_ref().unwrap_err().to_string().contains("queue.log")));
}

#[test]
fn a_shipping_commit_git_cannot_find_makes_that_runner_red() {
    let t = Tools::new("nosha");
    let all = Case::new(BOTH).read(&t, &["2026-10-30 10:10   deadbee parses"]);
    let why = all
        .iter()
        .find(|(k, _)| *k == "queue")
        .unwrap()
        .1
        .as_ref()
        .unwrap_err()
        .to_string();
    assert!(
        why.contains("git log of the shipped commit failed"),
        "{why}"
    );
    assert_eq!(
        of(&all, "bugs").state,
        State::Running,
        "the other runners are read as they are"
    );
}

#[test]
fn the_tools_runner_builds_by_its_record_and_waits_idle() {
    let t = Tools::new("tools");
    let case = Case::new("  400     1    10:00 /x/board-window/target/release/prw-dev run loop\n");
    let log = ["2026-10-30 09:00 [tools] started: the tools runner"];
    let state = |stage: &str, by: Option<&str>| {
        let mut s = json!({"version": 1, "lane": "tools", "worker": "tools", "item": "X", "stage": stage, "since": 1, "pid": 0, "at": 1});
        if let Some(by) = by {
            s["tools"] = json!({"by": by});
        }
        t.file("state/standing-tools.json", &s.to_string());
        of(&case.read(&t, &log), "tools").state
    };
    assert_eq!(
        state("build", None),
        State::Building,
        "by the runner (the default)"
    );
    assert_eq!(state("check", Some("runner")), State::Building);
    assert_eq!(state("merge", None), State::Building);
    assert_eq!(
        state("live", None),
        State::Running,
        "live: the runner has nothing of its own to build"
    );
    assert_eq!(
        state("build", Some("hand")),
        State::Running,
        "built by hand"
    );
    t.file("state/.tools-idle", "");
    assert_eq!(
        state("build", Some("hand")),
        State::Waiting,
        "idle: waiting"
    );
    assert_eq!(state("build", None), State::Building, "a build beats idle");
    let gone = Case::new("");
    let all = gone.read(
        &t,
        &[
            "2026-10-30 09:00 [tools] started: x",
            "2026-10-30 09:10 [tools]   the build broke",
        ],
    );
    let tools = of(&all, "tools");
    assert_eq!(tools.state, State::Stopped);
    assert!(tools
        .stopped
        .unwrap()
        .why
        .starts_with("it ended with no word of its own"));
}

#[test]
fn a_loop_in_another_runners_pane_is_not_the_tools_runners() {
    let t = Tools::new("tools-pane");
    let log = ["2026-10-30 09:00 [tools] started: the tools runner"];
    let bugs = Case::new("  300     1    10:00 /x/board-window/target/release/prw-dev run loop\n");
    assert!(
        !of(&bugs.read(&t, &log), "tools").running,
        "a loop under the bugs pane is the bug runner's"
    );
    let tools = Case::new("  400     1    10:00 /x/board-window/target/release/prw-dev run loop\n");
    let all = tools.read(&t, &log);
    assert!(of(&all, "tools").running);
    assert!(
        !of(&all, "queue").running,
        "the tools runner's loop is not the feature runner's"
    );
}

#[test]
fn the_second_refactor_worker_builds_on_its_own() {
    let t = Tools::new("refactor2");
    let mut case = Case::new(&format!("{BOTH}  600     1    10:00 /x/board-window/target/release/prw-dev run loop\n  601   600     9:00 claude -p go\n"));
    case.panes
        .push(("pr-watch-refactor-2".into(), "600".into()));
    case.people.runner = vec![session("refactor2", "build", "601", 9)];
    let all = case.read(&t, &["2026-10-30 10:00 [refactor 2] start: Second item"]);
    let (second, queue) = (of(&all, "refactor2"), of(&all, "queue"));
    assert_eq!((second.state, second.running), (State::Building, true));
    assert_eq!(second.building.unwrap().item, "Second item");
    assert_eq!(
        (queue.state, queue.running),
        (State::Waiting, true),
        "its loop is not the feature runner's"
    );
    assert_eq!(
        of(&all, "refactor").state,
        State::Off,
        "nor the first Refactor worker's"
    );
}

#[test]
fn a_loop_the_program_started_runs() {
    let t = Tools::new("program-loop");
    let pids = ["200", "300", "400", "500", "600", "700"];
    let table: String = pids.iter().fold(String::new(), |mut out, pid| {
        let _ = writeln!(
            out,
            "  {pid}     1    10:00 /x/board-window/target/release/prw-dev run loop"
        );
        out
    });
    let mut case = Case::new(&table);
    for (tmux, pid) in [
        ("pr-watch-testfix", "500"),
        ("pr-watch-refactor", "600"),
        ("pr-watch-refactor-2", "700"),
    ] {
        case.panes.push((tmux.into(), pid.into()));
    }
    let all = case.read(&t, &["2026-10-30 09:00 start: x"]);
    for key in ["queue", "bugs", "testfix", "tools", "refactor", "refactor2"] {
        assert!(of(&all, key).running, "{key}");
    }
}

#[test]
fn a_tests_program_is_no_feature_runner_and_a_push_by_hand_is_one() {
    let t = Tools::new("program-queue");
    let all = Case::new("  200     1    10:00 /w/board-window/target/debug/prw-dev run loop\n")
        .read(&t, &["2026-10-30 09:00 start: x"]);
    assert!(!of(&all, "queue").running, "a test's own loop");
    let all =
        Case::new("  200     1    10:00 /x/board-window/target/release/prw-dev run push abc1234\n")
            .read(&t, &["2026-10-30 09:00 start: x"]);
    assert!(
        of(&all, "queue").running,
        "a push by hand counts, as bash's did"
    );
}

#[test]
fn every_worker_of_a_lane_is_read_by_its_key() {
    let t = Tools::new("workers-bugs");
    t.file("state/sessions.json", r#"{"bugs":{"workers":3}}"#);
    let mut case = Case::new(&format!("{BOTH}  600     1    10:00 /x/board-window/target/release/prw-dev run loop\n  700     1    10:00 /x/board-window/target/release/prw-dev run loop\n"));
    case.panes.retain(|(tmux, _)| tmux != "pr-watch-bugs");
    for (tmux, pid) in [("pr-watch-bugs-2", "600"), ("pr-watch-bugs-3", "700")] {
        case.panes.push((tmux.into(), pid.into()));
    }
    let all = case.read(&t, &["2026-10-30 10:00 [bugs 3] start: X"]);
    assert!(of(&all, "bugs2").running);
    assert_eq!(of(&all, "bugs3").state, State::Building);
    assert_eq!(of(&all, "bugs3").building.unwrap().item, "X");
    assert_eq!(of(&all, "bugs").state, State::Off);
}

#[test]
fn a_worker_of_a_lane_on_antigravity_is_not_paused_either() {
    let t = Tools::new("workers-agy");
    t.file("state/sessions.json", r#"{"bugs":{"workers":2}}"#);
    let mut case = Case::new(&format!(
        "{BOTH}  600     1    10:00 /x/board-window/target/release/prw-dev run loop\n"
    ));
    case.panes.push(("pr-watch-bugs-2".into(), "600".into()));
    case.gate = Some(GatePause::default());
    case.agy = vec!["bugs".into()];
    case.held.gate_wait = vec!["bugs".into()];
    let all = case.read(&t, &["2026-10-31 01:00 paused by the usage gate"]);
    assert_eq!(
        (of(&all, "bugs").paused, of(&all, "bugs2").paused),
        (None, None),
        "the lane's workers spend none of the week either"
    );
}

#[test]
fn watchdog_and_health_code_change_lines_do_not_hide_a_clean_stop() {
    let t = Tools::new("clean-stop-not-hidden");
    let case = Case::new("  1     0    10:00 launchd\n");
    let all = case.read(
        &t,
        &[
            "2026-10-30 09:00 start: A feature",
            "2026-10-30 09:05 stopped (STOP file)",
            "2026-10-30 09:06 watchdog: its code changed: it starts again on the new files",
            "2026-10-30 09:07 health: its code changed: it starts again on the new files",
        ],
    );
    let queue = of(&all, "queue");
    let why = queue.stopped.clone().expect("clean stop recorded");
    assert!(calm(&why), "{why:?}");
    let now = jiff::civil::date(2026, 10, 30)
        .at(10, 30, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap();
    let found = prw_dev::errors::runner::RunnerErrors::of(&json!({"runner": queue}), &now);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn worker_ending_on_scale_down_stops_calmly() {
    let t = Tools::new("worker-scale-down");
    t.file("state/sessions.json", r#"{"bugs":{"workers":2}}"#);
    let case = Case::new(BOTH);
    let all = case.read(
        &t,
        &[
            "2026-10-30 10:00 [bugs 2] start: Fix a bug",
            "2026-10-30 10:05 [bugs 2] stopped: the lane's workers went down to 1; this one ends",
        ],
    );
    let bugs2 = of(&all, "bugs2");
    let why = bugs2.stopped.clone().expect("worker stop recorded");
    assert_eq!(bugs2.state, State::Stopped);
    assert!(why.why.contains("went down to 1"), "{why:?}");
    assert!(calm(&why), "{why:?}");
}

#[test]
fn recent_code_change_without_mark_reads_restarting_then_stopped_after_grace() {
    let t = Tools::new("code-change-grace");
    let log = ["2026-10-30 10:28 [testfix] its code changed: it starts again on the new files"];
    let mut case = Case::new(BOTH);
    case.now = at("2026-10-30 10:30");
    let all = case.read(&t, &log);
    let testfix = of(&all, "testfix");
    assert_eq!(
        (testfix.state, testfix.running, testfix.stopped),
        (State::Restarting, true, None)
    );

    case.now = at("2026-10-30 10:32");
    let after = case.read(&t, &log);
    let testfix = of(&after, "testfix");
    let why = testfix.stopped.clone().expect("stopped after grace");
    assert_eq!(testfix.state, State::Stopped);
    assert!(!calm(&why), "{why:?}");

    case.now = at("2026-10-30 10:30");
    case.held.stop = Some(holds::Stop::default());
    let stopped_all = case.read(&t, &log);
    assert_ne!(of(&stopped_all, "testfix").state, State::Restarting);

    case.held.stop = None;
    case.held.lanes.insert("testfix".into(), Ok("10:29".into()));
    let paused_lane = case.read(&t, &log);
    assert_ne!(of(&paused_lane, "testfix").state, State::Restarting);
}
