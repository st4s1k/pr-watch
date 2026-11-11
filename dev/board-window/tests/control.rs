// The runners' switches (src/control/, `prw-dev run pause` and the others), on a made-up tools folder under the target's temp
// folder: a fake tmux that records its calls, and an `end` that records the pids it was asked to end. No real tmux session
// starts and no real process is signalled.
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::cmds::told::Told;
use prw_dev::control::holds::{set_hold, Kind};
use prw_dev::control::{run_on, Tmux, World};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct Fake {
    alive: RefCell<BTreeSet<String>>,
    calls: RefCell<Vec<String>>,
}

impl Tmux for Fake {
    fn has(&self, name: &str) -> bool {
        self.alive.borrow().contains(name)
    }
    fn start(&self, name: &str, command: &str) {
        self.calls.borrow_mut().push(format!("start {name} {command}"));
        self.alive.borrow_mut().insert(name.to_string());
    }
    fn kill(&self, name: &str) {
        self.calls.borrow_mut().push(format!("kill {name}"));
        self.alive.borrow_mut().remove(name);
    }
}

struct Lab {
    t: PathBuf,
    tmux: Fake,
    ended: RefCell<Vec<i32>>,
}

fn at(h: i8, m: i8) -> Zoned {
    date(2026, 10, 7).at(h, m, 0, 0).to_zoned(TimeZone::system()).unwrap()
}

impl Lab {
    fn new(name: &str, alive: &[&str]) -> Lab {
        let t = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("control-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("state")).unwrap();
        fs::create_dir_all(t.join("sessions")).unwrap();
        let tmux = Fake { alive: RefCell::new(alive.iter().map(|s| s.to_string()).collect()), calls: RefCell::new(vec![]) };
        Lab { t, tmux, ended: RefCell::new(vec![]) }
    }
    fn state(&self, name: &str) -> PathBuf {
        self.t.join("state").join(name)
    }
    fn put(&self, name: &str, text: &str) {
        fs::write(self.state(name), text).unwrap();
    }
    fn holds(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.state("holds.json")).unwrap_or_else(|_| "{}".into())).unwrap()
    }
    fn log(&self) -> String {
        fs::read_to_string(self.state("queue.log")).unwrap_or_default()
    }
    fn calls(&self) -> Vec<String> {
        self.tmux.calls.borrow().clone()
    }
    fn run_at(&self, now: Zoned, board: bool, words: &[&str]) -> Told {
        let end = |pid: i32| self.ended.borrow_mut().push(pid);
        let w = World { tools: &self.t, tmux: &self.tmux, end: &end, now, board };
        run_on(&w, &words.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }
    fn run(&self, words: &[&str]) -> Told {
        self.run_at(at(18, 2), false, words)
    }
    /// A session's pid file, and its .how (the runner whose own Pause holds it on the third line)
    fn session(&self, name: &str, pid: i32, runner: &str) {
        fs::write(self.t.join(format!("sessions/{name}.pid")), format!("{pid}\n")).unwrap();
        fs::write(self.t.join(format!("sessions/{name}.how")), format!("plan\nsession\n{runner}\n")).unwrap();
    }
}

#[test]
fn pause_writes_when_ends_each_session_and_resume_takes_it_away() {
    let lab = Lab::new("pause", &[]);
    lab.session("a", 111, "bugs");
    lab.session("b", 222, "tools");
    let (code, out, _) = lab.run_at(at(18, 2), true, &["pause"]);
    assert_eq!((code, out.as_str()), (0, "paused\n"));
    assert_eq!(lab.holds()["paused"]["all"], "2026-10-07T18:02:00");
    assert_eq!(*lab.ended.borrow(), vec![111, 222]);
    assert!(lab.log().contains("paused by you, on the board: the Claude sessions stop now and go on at Resume"), "{}", lab.log());
    let (code, out, _) = lab.run(&["resume"]);
    assert_eq!(code, 0);
    assert!(out.contains("resumed (each runner goes on once the health check is green)"), "{out}");
    assert!(lab.holds()["paused"].get("all").is_none());
    assert!(lab.log().contains("resumed every runner, by Claude, from the command line"), "{}", lab.log());
    lab.run(&["pause"]);
    assert!(lab.log().contains("paused by Claude, from the command line"), "{}", lab.log());
}

#[test]
fn a_runners_pause_ends_only_its_own_session() {
    let lab = Lab::new("own", &[]);
    lab.session("a", 111, "bugs");
    lab.session("b", 222, "tools");
    let (code, out, _) = lab.run(&["pause", "bugs"]);
    assert_eq!((code, out.as_str()), (0, "the bug runner paused\n"));
    assert_eq!(*lab.ended.borrow(), vec![111]);
    assert_eq!(lab.holds()["paused"]["bugs"], "2026-10-07T18:02:00");
    assert!(lab.log().contains("[bugs] paused by Claude, from the command line: the bug runner's Claude session stops now"), "{}", lab.log());
    lab.run(&["pause", "tools"]);
    let (_, out, _) = lab.run(&["resume", "bugs"]);
    assert!(out.starts_with("the bug runner resumed (it goes on once the health check is green"), "{out}");
    assert!(out.contains("still paused on its own: the tools runner"), "{out}");
    let paused = &lab.holds()["paused"];
    assert!(paused.get("bugs").is_none() && paused.get("tools").is_some(), "{paused}");
}

#[test]
fn a_runners_resume_under_the_top_pause_pauses_the_others_on_their_own() {
    let lab = Lab::new("top", &[]);
    lab.run(&["pause"]);
    let (code, out, _) = lab.run_at(at(18, 30), false, &["resume", "bugs"]);
    assert_eq!(code, 0);
    assert!(out.contains("the top line's Pause is over, the other runners are paused on their own"), "{out}");
    let paused = lab.holds()["paused"].clone();
    assert!(paused.get("all").is_none() && paused.get("bugs").is_none(), "{paused}");
    for id in ["app", "tests", "tools", "refactor"] {
        assert_eq!(paused[id], "2026-10-07T18:30:00", "{id}");
    }
}

#[test]
fn resume_ends_a_runner_whose_restart_waits_never_one_still_paused() {
    let lab = Lab::new("restart", &["pr-watch-bugs", "pr-watch-tools-runner"]);
    lab.put(".restart-pr-watch-bugs", "");
    lab.put(".restart-pr-watch-tools-runner", "");
    lab.run(&["pause", "tools"]);
    lab.run(&["resume"]);
    assert_eq!(lab.calls(), vec!["kill pr-watch-bugs".to_string()]);
}

#[test]
fn pause_tests_ends_the_running_suite_and_starts_the_job_again() {
    let lab = Lab::new("tests", &["pr-watch-tests"]);
    lab.put("tests-job.json", "{\n \"state\": \"running\"\n}\n");
    let (code, out, _) = lab.run(&["pause", "tests"]);
    assert_eq!((code, out.as_str()), (0, "the tests job paused\n"));
    let command = format!("start pr-watch-tests nice -n 10 caffeinate -i {}/run-queue.sh tests", lab.t.display());
    assert_eq!(lab.calls(), vec!["kill pr-watch-tests".to_string(), command]);
    assert_eq!(lab.holds()["paused"]["suite"], "2026-10-07T18:02:00");
    assert!(lab.log().contains("tests: paused by Claude, from the command line: the suite running now ends"), "{}", lab.log());
    let idle = Lab::new("tests-idle", &["pr-watch-tests"]);
    idle.put("tests-job.json", "{\"state\": \"idle\"}\n");
    idle.run(&["pause", "tests"]);
    assert!(idle.calls().is_empty(), "{:?}", idle.calls());
}

#[test]
fn stop_after_writes_the_stop_and_takes_the_restart_mark_away() {
    let lab = Lab::new("stop", &[]);
    lab.put(".restart-pr-watch-bugs", "");
    let (code, out, _) = lab.run(&["stop-bugs"]);
    assert_eq!((code, out.as_str()), (0, "the bug runner stops after the item it runs now\n"));
    assert_eq!(lab.holds()["stopped"]["bugs"], json!({"at": "2026-10-07T18:02:00", "why": ""}));
    assert!(!lab.state(".restart-pr-watch-bugs").exists());
    assert!(lab.log().contains("stop: the bug runner stops after the item it runs now, by Claude"), "{}", lab.log());
}

#[test]
fn start_one_starts_that_runner_alone_with_its_stop_gone() {
    let lab = Lab::new("start", &[]);
    lab.put("holds.json", r#"{"stopped": {"bugs": {"at": "x", "why": ""}}, "waiting": {"bugs": "usage"}}"#);
    let (code, out, _) = lab.run(&["start-bugs"]);
    assert_eq!((code, out.as_str()), (0, "the bug runner runs: tmux attach -t pr-watch-bugs\n"));
    let t = lab.t.display().to_string();
    assert_eq!(lab.calls(), vec![format!("start pr-watch-bugs LANE=bugs FIRST= nice -n 10 caffeinate -i {t}/run-queue.sh loop")]);
    let holds = lab.holds();
    assert!(holds["stopped"].get("bugs").is_none() && holds["waiting"].get("bugs").is_none(), "{holds}");
    lab.run(&["start-bugs"]);
    assert_eq!(lab.calls().len(), 1, "a runner that runs is not started twice");
    lab.run(&["start-tools"]);
    assert_eq!(lab.calls()[1], format!("start pr-watch-tools-runner LANE=tools nice -n 10 caffeinate -i {t}/runner/tools-runner.sh loop"));
    let log = lab.log();
    assert!(log.contains("[bugs] started: the bug runner runs, by Claude, from the command line"), "{log}");
    assert!(!log.contains(" start: "), "{log}");
}

#[test]
fn start_refactor_starts_the_second_builder_unless_sessions_say_one() {
    let two = Lab::new("refactor2", &[]);
    two.run(&["start-refactor"]);
    let t = two.t.display().to_string();
    assert_eq!(two.calls(), vec![
        format!("start pr-watch-refactor LANE=refactor FIRST= nice -n 10 caffeinate -i {t}/run-queue.sh loop"),
        format!("start pr-watch-refactor-2 LANE=refactor BUILDER=2 FIRST= nice -n 10 caffeinate -i {t}/run-queue.sh loop"),
    ]);
    let one = Lab::new("refactor1", &[]);
    one.put("sessions.json", r#"{"refactor": {"builders": 1}}"#);
    one.run(&["start-refactor"]);
    assert_eq!(one.calls().len(), 1, "{:?}", one.calls());
    let queue = Lab::new("queue", &[]);
    queue.run(&["start-queue"]);
    assert!(queue.calls()[0].starts_with("start pr-watch-queue FIRST= nice"), "{:?}", queue.calls());
    let (_, out, _) = queue.run(&["start-tests"]);
    assert_eq!(out, "the tests job runs: tmux attach -t pr-watch-tests\n");
    assert!(queue.log().contains("tests: started: the tests job runs, by Claude"), "{}", queue.log());
}

#[test]
fn turn_off_marks_the_loop_off_and_ends_it() {
    let lab = Lab::new("off", &["pr-watch-tests", "pr-watch-errors", "pr-watch-watchdog"]);
    lab.put("lane-bugs.json", r#"{"seen": "12\n", "tries": "7"}"#);
    lab.put("lane-app.json", r#"{"tries": "9"}"#);
    let (code, out, _) = lab.run(&["stop-tests"]);
    assert_eq!((code, out.as_str()), (0, "the tests job is off (start turns it on)\n"));
    lab.run(&["stop-errors"]);
    lab.run(&["unwatch"]);
    let waiting = lab.holds()["waiting"].clone();
    for key in ["suite", "errors", "watchdog"] {
        assert_eq!(waiting[key], "switched off: start turns it on", "{key}");
    }
    assert_eq!(lab.calls(), vec!["kill pr-watch-tests", "kill pr-watch-errors", "kill pr-watch-watchdog"]);
    let bugs: Value = serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(bugs, json!({"tries": "7"}), "the seen mark is gone, the rest stays");
    assert!(lab.log().contains("stop: the watchdog is off, by Claude"), "{}", lab.log());
}

#[test]
fn set_hold_keeps_both_of_two_writers_and_deletes_the_old_file() {
    let lab = Lab::new("writers", &[]);
    let state = lab.t.join("state");
    std::thread::scope(|s| {
        for who in ["a", "b"] {
            let state = &state;
            s.spawn(move || {
                for i in 0..20 {
                    set_hold(state, Kind::Waiting, &format!("{who}{i}"), &json!("why"));
                }
            });
        }
    });
    assert_eq!(lab.holds()["waiting"].as_object().unwrap().len(), 40);
    set_hold(&state, Kind::Paused, "all", &json!("2026-10-07T17:00:00"));
    lab.put("PAUSED", "2026-10-07T17:00:00\n");
    lab.run(&["resume"]);
    assert!(!lab.state("PAUSED").exists());
    assert!(lab.holds()["paused"].get("all").is_none());
}

#[test]
fn pause_at_sets_and_clears_the_mark_and_refuses_an_unknown_lane() {
    let lab = Lab::new("here", &[]);
    lab.put(".lane-ids", "x\n");
    let (code, out, _) = lab.run_at(at(18, 2), true, &["pause-at", "queue", "Some title"]);
    assert_eq!((code, out.as_str()), (0, "the runner waits before \"Some title\"\n"));
    let marks: Value = serde_json::from_str(&fs::read_to_string(lab.state("lane-app.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], "Some title");
    assert!(lab.log().contains("pause here set: the runner waits before \"Some title\", by you, on the board"), "{}", lab.log());
    lab.put("PAUSE-AT-queue", "Some title\n");
    let (code, out, _) = lab.run(&["pause-at", "queue", ""]);
    assert_eq!((code, out.as_str()), (0, "the runner: no pause here\n"));
    let marks: Value = serde_json::from_str(&fs::read_to_string(lab.state("lane-app.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], "");
    assert!(!lab.state("PAUSE-AT-queue").exists());
    let (code, out, _) = lab.run(&["pause-at", "nope", "x"]);
    assert_eq!(code, 2);
    assert!(out.contains("no runner nope: queue, bugs, testfix, tools or refactor"), "{out}");
    // a runner that has not reached its line: Resume leaves the mark; one that did: Resume takes the mark and the wait away
    lab.run(&["pause-at", "bugs", "Next one"]);
    lab.run(&["resume", "bugs"]);
    let marks: Value = serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], "Next one");
    lab.put("holds.json", r#"{"waiting": {"bugs": "reached your Pause here before \"Next one\""}}"#);
    lab.run(&["resume", "bugs"]);
    let marks: Value = serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], "");
    assert!(lab.holds()["waiting"].get("bugs").is_none(), "{}", lab.holds());
}

#[test]
fn status_never_says_running_for_a_held_runner() {
    let lab = Lab::new("status", &["pr-watch-bugs", "pr-watch-tools-runner"]);
    lab.run(&["pause", "bugs"]);
    lab.put("holds.json", r#"{"paused": {"bugs": "t"}, "waiting": {"tools": "usage gate"}, "stopped": {"tests": {"at": "t", "why": ""}}}"#);
    let (code, out, _) = lab.run(&["status"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "the runner: not running");
    assert_eq!(lines[1], "the bug runner: paused by you");
    assert_eq!(lines[2], "the tests runner: not running, stopped by you");
    assert_eq!(lines[3], "the tools runner: waiting: usage gate");
    assert!(!out.contains("the bug runner: running"), "{out}");
    assert!(out.contains("lock on origin: none held"), "{out}");
}

#[test]
fn resume_adds_the_held_seconds_to_the_tools_flight() {
    let flight = json!({"item": "x", "stage": "build", "held": {"build": 60}}).to_string();
    let held = |lab: &Lab| -> Value { serde_json::from_str::<Value>(&fs::read_to_string(lab.state("tools-flight.json")).unwrap()).unwrap()["held"].clone() };
    let own = Lab::new("held-own", &[]);
    own.put("tools-flight.json", &flight);
    own.put("holds.json", r#"{"paused": {"tools": "2026-10-07T17:32:00"}}"#);
    own.run(&["resume", "tools"]);
    assert_eq!(held(&own), json!({"build": 1860}));
    let both = Lab::new("held-both", &[]);
    both.put("tools-flight.json", &flight);
    both.put("holds.json", r#"{"paused": {"all": "2026-10-07T17:32:00", "tools": "2026-10-07T17:40:00"}}"#);
    both.run(&["resume", "tools"]);
    assert_eq!(held(&both), json!({"build": 1860}), "the time from the earlier Pause");
    let other = Lab::new("held-other", &[]);
    other.put("tools-flight.json", &flight);
    other.put("holds.json", r#"{"paused": {"all": "2026-10-07T17:32:00"}}"#);
    other.run(&["resume", "bugs"]);
    assert_eq!(held(&other), json!({"build": 60}), "tools is paused on its own now: none added");
}

#[test]
fn a_wrong_word_count_says_the_usage_and_exits_2() {
    let lab = Lab::new("usage", &[]);
    let (code, _, err) = lab.run(&["pause", "bugs", "extra"]);
    assert_eq!((code, err.as_str()), (2, "usage: run-queue.sh pause [queue|bugs|testfix|tools|refactor|tests]\n"));
    assert_eq!(lab.run(&["pause-at"]).0, 2);
    assert_eq!(lab.run(&["status", "x"]).0, 2);
    assert_eq!(lab.run(&["pause", "nope"]).0, 2);
}
