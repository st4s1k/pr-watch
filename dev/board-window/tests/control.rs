mod healthloop;
mod sessionhost;
mod worker;

use crate::queueworld;
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::cmds::files::Who;
use prw_dev::cmds::lanemark::LaneMark;
use prw_dev::cmds::told::Told;
use prw_dev::control::holds::{Holds, Kind};
use prw_dev::control::originlock::Origin;
use prw_dev::control::stopworld::RealEnds;
use prw_dev::control::{Ends, SessionHost, World};
use prw_dev::queue::Queue;
use prw_dev::reader::holds as holds_reader;
use prw_dev::reader::Kept;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct Fake {
    alive: RefCell<BTreeSet<String>>,
    calls: RefCell<Vec<String>>,
    fail: RefCell<Option<String>>,
}

impl SessionHost for Fake {
    fn has(&self, name: &str) -> bool {
        self.alive.borrow().contains(name)
    }
    fn check(&self, name: &str) -> Result<bool, prw_dev::Error> {
        if let Some(why) = self.fail.borrow().as_ref() {
            return Err(prw_dev::Error::Failed(why.clone()));
        }
        Ok(self.has(name))
    }
    fn start(&self, name: &str, command: &str) {
        self.calls
            .borrow_mut()
            .push(format!("start {name} {command}"));
        self.alive.borrow_mut().insert(name.to_string());
    }
    fn kill(&self, name: &str) {
        self.calls.borrow_mut().push(format!("kill {name}"));
        self.alive.borrow_mut().remove(name);
    }
    fn list(&self) -> Vec<String> {
        self.listed().unwrap_or_default()
    }
    fn listed(&self) -> Result<Vec<String>, prw_dev::Error> {
        if let Some(why) = self.fail.borrow().as_ref() {
            return Err(prw_dev::Error::Failed(why.clone()));
        }
        Ok(self.alive.borrow().iter().cloned().collect())
    }
}

type OnSleep = Box<dyn Fn(&Lab)>;

struct Lab {
    t: PathBuf,
    host: Fake,
    ended: RefCell<Vec<i32>>,
    slept: RefCell<Vec<u64>>,
    running: Cell<bool>,
    looked: RefCell<Vec<String>>,
    on_sleep: RefCell<Option<OnSleep>>,
    living: RefCell<BTreeSet<i32>>,
    sessions: RefCell<Vec<i32>>,
    kept: RefCell<Vec<String>>,
    freed: RefCell<Vec<Vec<String>>>,
}

struct FakeEnds<'a>(&'a Lab);

impl Ends for FakeEnds<'_> {
    fn alive(&self, pid: i32) -> bool {
        self.0.living.borrow().contains(&pid)
    }
    fn ours(&self, _file: &Path, pid: i32) -> bool {
        self.0.living.borrow().contains(&pid)
    }
    fn sessions(&self) -> Vec<i32> {
        self.0.sessions.borrow().clone()
    }
    fn keep_work(
        &self,
        dir: &Path,
        name: &str,
        why: &str,
    ) -> Result<Option<String>, prw_dev::error::Error> {
        self.0
            .kept
            .borrow_mut()
            .push(format!("{} {name} · {why}", dir.display()));
        Ok((name == "dev").then(|| format!("stopped/{name}-20261007-180300")))
    }
    fn free_origin(&self) {
        self.0
            .freed
            .borrow_mut()
            .push(self.0.host.alive.borrow().iter().cloned().collect());
    }
    fn work(&self, name: &str) -> PathBuf {
        PathBuf::from("/home/code/pr-watch-work").join(name)
    }
    fn now(&self) -> Zoned {
        at(18, 2)
    }
}

fn at(h: i8, m: i8) -> Zoned {
    date(2026, 10, 7)
        .at(h, m, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}

impl Lab {
    fn new(name: &str, alive: &[&str]) -> Lab {
        static CEILING: std::sync::Once = std::sync::Once::new();
        CEILING.call_once(|| {
            let above = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap();
            std::env::set_var("GIT_CEILING_DIRECTORIES", above);
        });
        let t = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("control-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("state")).unwrap();
        fs::create_dir_all(t.join("sessions")).unwrap();
        let host = Fake {
            alive: RefCell::new(alive.iter().map(std::string::ToString::to_string).collect()),
            calls: RefCell::new(vec![]),
            fail: RefCell::new(None),
        };
        Lab {
            t,
            host,
            ended: RefCell::new(vec![]),
            slept: RefCell::new(vec![]),
            running: Cell::new(false),
            looked: RefCell::new(vec![]),
            on_sleep: RefCell::new(None),
            living: RefCell::new(BTreeSet::new()),
            sessions: RefCell::new(vec![]),
            kept: RefCell::new(vec![]),
            freed: RefCell::new(vec![]),
        }
    }
    fn state(&self, name: &str) -> PathBuf {
        self.t.join("state").join(name)
    }
    fn put(&self, name: &str, text: &str) {
        fs::write(self.state(name), text).unwrap();
    }
    fn holds(&self) -> Value {
        serde_json::from_str(
            &fs::read_to_string(self.state("holds.json")).unwrap_or_else(|_| "{}".into()),
        )
        .unwrap()
    }
    fn log(&self) -> String {
        fs::read_to_string(self.state("queue.log")).unwrap_or_default()
    }
    fn calls(&self) -> Vec<String> {
        self.host.calls.borrow().clone()
    }
    fn with_world<R>(&self, now: Zoned, by: Who, f: impl FnOnce(&World) -> R) -> R {
        let end = |pid: i32| {
            self.ended.borrow_mut().push(pid);
            self.living.borrow_mut().remove(&pid);
        };
        let sleep = |seconds: u64| {
            self.slept.borrow_mut().push(seconds);
            if let Some(change) = self.on_sleep.borrow().as_ref() {
                change(self);
            }
        };
        let running = |pattern: &str| {
            self.looked.borrow_mut().push(pattern.to_string());
            self.running.get()
        };
        let w = World {
            tools: &self.t,
            host: &self.host,
            ends: &FakeEnds(self),
            end: &end,
            sleep: &sleep,
            running: &running,
            now,
            by,
        };
        f(&w)
    }
    fn run_at(&self, now: Zoned, by: Who, words: &[&str]) -> Told {
        let words: Vec<String> = words.iter().map(std::string::ToString::to_string).collect();
        self.with_world(now, by, |w| w.run(&words))
    }
    fn remove(&self, name: &str) {
        let _ = fs::remove_file(self.t.join(name));
    }
    fn on_sleep(&self, change: impl Fn(&Lab) + 'static) {
        *self.on_sleep.borrow_mut() = Some(Box::new(change));
    }
    fn started(&self) -> Vec<String> {
        self.calls()
            .iter()
            .filter_map(|c| c.strip_prefix("start "))
            .map(|c| c.split(' ').next().unwrap_or("").to_string())
            .collect()
    }
    fn run(&self, words: &[&str]) -> Told {
        self.run_at(at(18, 2), Who::Claude, words)
    }
    fn health(&self) -> Told {
        let (text, code) = self.with_world(at(18, 2), Who::Claude, |w| {
            prw_dev::control::health::Facts::read_with(w, json!({})).answer(false)
        });
        Told {
            code,
            out: format!("{text}\n"),
            err: String::new(),
        }
    }
    fn session(&self, name: &str, pid: i32, runner: &str) {
        fs::write(
            self.t.join(format!("sessions/{name}.pid")),
            format!("{pid}\n"),
        )
        .unwrap();
        fs::write(
            self.t.join(format!("sessions/{name}.how")),
            format!("plan\nsession\n{runner}\n"),
        )
        .unwrap();
    }
}

#[test]
fn pause_writes_when_ends_each_session_and_resume_takes_it_away() {
    let lab = Lab::new("pause", &[]);
    lab.session("a", 111, "bugs");
    lab.session("b", 222, "tools");
    lab.living.borrow_mut().extend([111, 222]);
    let Told { code, out, .. } = lab.run_at(at(18, 2), Who::Board, &["pause"]);
    assert_eq!((code, out.as_str()), (0, "paused\n"));
    assert_eq!(
        lab.holds()["paused"]["all"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    assert_eq!(*lab.ended.borrow(), vec![111, 222]);
    assert!(
        lab.log()
            .contains("paused by you, on the board: the sessions stop now and go on at Resume"),
        "{}",
        lab.log()
    );
    let Told { code, out, .. } = lab.run(&["resume"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("resumed (each runner goes on once the health check is green)"),
        "{out}"
    );
    assert!(lab.holds()["paused"].get("all").is_none());
    assert!(
        lab.log()
            .contains("resumed every runner, by Claude, from the command line"),
        "{}",
        lab.log()
    );
    lab.run(&["pause"]);
    assert!(
        lab.log()
            .contains("paused by Claude, from the command line"),
        "{}",
        lab.log()
    );
}

#[test]
fn a_pause_leaves_alone_the_number_of_a_session_that_no_longer_runs() {
    let lab = Lab::new("pause-dead", &[]);
    lab.session("a", 333, "bugs");
    let Told { code, out, .. } = lab.run(&["pause"]);
    assert_eq!((code, out.as_str()), (0, "paused\n"));
    assert!(lab.ended.borrow().is_empty(), "{:?}", lab.ended.borrow());
    assert_eq!(
        lab.holds()["paused"]["all"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
}

#[test]
fn a_runners_pause_ends_only_its_sessions_that_still_run() {
    let lab = Lab::new("own-dead", &[]);
    lab.session("a", 111, "bugs");
    lab.session("c", 333, "bugs");
    lab.living.borrow_mut().insert(111);
    lab.run(&["pause", "bugs"]);
    assert_eq!(*lab.ended.borrow(), vec![111]);
}

#[test]
fn a_runners_pause_ends_only_its_own_session() {
    let lab = Lab::new("own", &[]);
    lab.session("a", 111, "bugs");
    lab.session("b", 222, "tools");
    lab.living.borrow_mut().extend([111, 222]);
    let Told { code, out, .. } = lab.run(&["pause", "bugs"]);
    assert_eq!((code, out.as_str()), (0, "the bug runner paused\n"));
    assert_eq!(*lab.ended.borrow(), vec![111]);
    assert_eq!(
        lab.holds()["paused"]["bugs"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    assert!(
        lab.log().contains(
            "[bugs] paused by Claude, from the command line: the bug runner's session stops now"
        ),
        "{}",
        lab.log()
    );
    lab.run(&["pause", "tools"]);
    let Told { out, .. } = lab.run(&["resume", "bugs"]);
    assert!(
        out.starts_with("the bug runner resumed (it goes on once the health check is green"),
        "{out}"
    );
    assert!(
        out.contains("still paused on its own: the tools runner"),
        "{out}"
    );
    let paused = &lab.holds()["paused"];
    assert!(
        paused.get("bugs").is_none() && paused.get("tools").is_some(),
        "{paused}"
    );
}

#[test]
fn a_runners_resume_under_the_watchdogs_pause_gives_the_others_its_reason() {
    let lab = Lab::new("watchdog-top", &[]);
    lab.put(
        "holds.json",
        r#"{"paused": {"all": {"at": "x", "why": "process count high"}}}"#,
    );
    lab.run(&["resume", "bugs"]);
    let paused = lab.holds()["paused"].clone();
    assert!(
        paused.get("all").is_none() && paused.get("bugs").is_none(),
        "{paused}"
    );
    for id in ["app", "tests", "tools", "refactor"] {
        assert_eq!(paused[id]["why"], "process count high", "{id}: {paused}");
    }
}

#[test]
fn a_runners_resume_under_the_top_pause_pauses_the_others_on_their_own() {
    let lab = Lab::new("top", &[]);
    lab.run(&["pause"]);
    let Told { code, out, .. } = lab.run_at(at(18, 30), Who::Claude, &["resume", "bugs"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(
            "the top line's Pause is over, the other runners and jobs are paused on their own"
        ),
        "{out}"
    );
    let paused = lab.holds()["paused"].clone();
    assert!(
        paused.get("all").is_none() && paused.get("bugs").is_none(),
        "{paused}"
    );
    for id in [
        "app",
        "tests",
        "tools",
        "refactor",
        "groom",
        "dig",
        "docsweep",
        "docsfull",
        "doctor",
        "errors",
        "optimizer",
    ] {
        assert_eq!(
            paused[id],
            json!({"at": "2026-10-07T18:30:00", "why": ""}),
            "{id}"
        );
    }
}

#[test]
fn a_jobs_pause_writes_its_hold_and_ends_no_session() {
    let lab = Lab::new("job-pause", &[]);
    lab.session("a", 111, "bugs");
    lab.living.borrow_mut().extend([111]);
    let Told { code, out, .. } = lab.run(&["pause", "groom"]);
    assert_eq!((code, out.as_str()), (0, "Groom paused\n"));
    assert_eq!(
        lab.holds()["paused"]["groom"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    assert!(
        lab.ended.borrow().is_empty() && lab.calls().is_empty(),
        "a running session finishes"
    );
    assert!(lab.log().contains("paused by Claude, from the command line, Groom starts no new session until Resume, one that runs finishes"), "{}", lab.log());
    let Told { code, out, .. } = lab.run(&["resume", "groom"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "Groom resumed, its next start goes on\n")
    );
    assert!(lab.holds()["paused"].get("groom").is_none());
    let Told { out, .. } = lab.run(&["pause", "errors"]);
    assert_eq!(out, "Errors triage paused\n");
    assert_eq!(
        lab.holds()["paused"]["errors"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    let Told { out, .. } = lab.run(&["pause", "optimizer"]);
    assert_eq!(out, "Optimizer paused\n");
    assert_eq!(
        lab.holds()["paused"]["optimizer"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    let Told { code, out, .. } = lab.run(&["resume", "optimizer"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "Optimizer resumed, its next start goes on; still paused on its own: Errors triage\n"
        )
    );
    let Told { code, out, .. } = lab.run(&["pause", "nothing"]);
    assert_eq!(code, 2);
    assert!(
        out.contains("groom, dig, docsweep, docsfull, doctor, errors"),
        "{out}"
    );
}

#[test]
fn a_jobs_resume_under_the_top_pause_pauses_every_other_runner_and_job() {
    let lab = Lab::new("job-top", &[]);
    lab.run(&["pause"]);
    let Told { code, out, .. } = lab.run_at(at(18, 30), Who::Claude, &["resume", "docsweep"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("Docs sweep, release resumed, its next start goes on"),
        "{out}"
    );
    let paused = lab.holds()["paused"].clone();
    for id in [
        "app",
        "bugs",
        "tests",
        "tools",
        "refactor",
        "groom",
        "docsfull",
        "doctor",
        "errors",
        "optimizer",
    ] {
        assert_eq!(
            paused[id],
            json!({"at": "2026-10-07T18:30:00", "why": ""}),
            "{id}"
        );
    }
    for id in ["all", "docsweep", "suite"] {
        assert!(paused.get(id).is_none(), "{id}: {paused}");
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
    let Told { code, out, .. } = lab.run(&["pause", "tests"]);
    assert_eq!((code, out.as_str()), (0, "the tests job paused\n"));
    let command = format!("start pr-watch-tests /usr/sbin/taskpolicy -c utility caffeinate -i {}/board-window/target/release/prw-dev run tests", lab.t.display());
    assert_eq!(
        lab.calls(),
        vec!["kill pr-watch-tests".to_string(), command]
    );
    assert_eq!(
        lab.holds()["paused"]["suite"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    assert!(
        lab.log()
            .contains("tests: paused by Claude, from the command line: the suite running now ends"),
        "{}",
        lab.log()
    );
    let idle = Lab::new("tests-idle", &["pr-watch-tests"]);
    idle.put("tests-job.json", "{\"state\": \"idle\"}\n");
    idle.run(&["pause", "tests"]);
    assert!(idle.calls().is_empty(), "{:?}", idle.calls());
}

#[test]
fn stop_after_writes_the_stop_and_takes_the_restart_mark_away() {
    let lab = Lab::new("stop", &[]);
    lab.put(".restart-pr-watch-bugs", "");
    let Told { code, out, .. } = lab.run(&["stop-bugs"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "the bug runner stops after the item it runs now\n")
    );
    assert_eq!(
        lab.holds()["stopped"]["bugs"],
        json!({"at": "2026-10-07T18:02:00", "why": "", "by": "you"})
    );
    assert!(!lab.state(".restart-pr-watch-bugs").exists());
    assert!(
        lab.log()
            .contains("stop: the bug runner stops after the item it runs now, by Claude"),
        "{}",
        lab.log()
    );
}

#[test]
fn a_stop_file_of_before_is_no_hold_and_stop_and_start_leave_it_alone() {
    let lab = Lab::new("old-stop-file", &[]);
    lab.put("STOP-bugs", "kept\n");
    lab.run(&["stop-bugs"]);
    assert!(lab.holds()["stopped"].get("bugs").is_some());
    lab.run(&["start-bugs"]);
    assert!(lab.holds()["stopped"].get("bugs").is_none());
    assert_eq!(
        fs::read_to_string(lab.state("STOP-bugs")).unwrap(),
        "kept\n",
        "the tools no longer know the old name"
    );
}

#[test]
fn start_one_starts_that_runner_alone_with_its_stop_gone() {
    let lab = Lab::new("start", &[]);
    lab.put(
        "holds.json",
        r#"{"stopped": {"bugs": {"at": "x", "why": ""}}, "waiting": {"bugs": "usage"}}"#,
    );
    let Told { code, out, .. } = lab.run(&["start-bugs"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "the bug runner runs: prw-dev run attach pr-watch-bugs\n")
    );
    let t = lab.t.display().to_string();
    assert_eq!(lab.calls(), vec![format!("start pr-watch-bugs LANE=bugs FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop")]);
    let holds = lab.holds();
    assert!(
        holds["stopped"].get("bugs").is_none() && holds["waiting"].get("bugs").is_none(),
        "{holds}"
    );
    lab.run(&["start-bugs"]);
    assert_eq!(
        lab.calls().len(),
        1,
        "a runner that runs is not started twice"
    );
    lab.run(&["start-tools"]);
    assert_eq!(lab.calls()[1], format!("start pr-watch-tools-runner LANE=tools FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop"));
    let log = lab.log();
    assert!(
        log.contains("[bugs] started: the bug runner runs, by Claude, from the command line"),
        "{log}"
    );
    assert!(!log.contains(" start: "), "{log}");
}

#[test]
fn start_on_a_running_lane_you_stopped_takes_your_stop_back() {
    let lab = Lab::new("start-takes-stop", &[]);
    lab.run(&["start-bugs"]);
    lab.run(&["stop-bugs"]);
    assert!(lab.holds()["stopped"].get("bugs").is_some());
    let Told { code, out, .. } = lab.run(&["start-bugs"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "the bug runner runs: prw-dev run attach pr-watch-bugs\n")
    );
    let holds = lab.holds();
    assert!(holds["stopped"].get("bugs").is_none(), "{holds}");
    assert_eq!(lab.calls().len(), 1, "{:?}", lab.calls());
}

#[test]
fn start_on_a_lane_whose_workers_all_run_takes_your_stop_back() {
    let lab = Lab::new("start-takes-stop-2", &["pr-watch-bugs", "pr-watch-bugs-2"]);
    lab.put("sessions.json", r#"{"bugs": {"workers": 2}}"#);
    lab.put(
        "holds.json",
        r#"{"stopped": {"bugs": {"at": "x", "why": "", "by": "you"}}}"#,
    );
    lab.run(&["start-bugs"]);
    let holds = lab.holds();
    assert!(holds["stopped"].get("bugs").is_none(), "{holds}");
    assert!(lab.calls().is_empty(), "{:?}", lab.calls());
}

#[test]
fn more_workers_from_the_watchdog_never_take_your_stop_back() {
    let lab = Lab::new("scale-keeps-stop", &[]);
    lab.run(&["start-bugs"]);
    lab.run(&["stop-bugs"]);
    lab.run_at(at(18, 2), Who::Autoscale, &["start-bugs"]);
    let holds = lab.holds();
    assert_eq!(
        holds["stopped"]["bugs"],
        json!({"at": "2026-10-07T18:02:00", "why": "", "by": "you"}),
        "{holds}"
    );
}

#[test]
fn start_on_a_running_lane_keeps_the_restart_hold() {
    let lab = Lab::new("start-keeps-restart", &[]);
    lab.run(&["start-bugs"]);
    lab.put(
        "holds.json",
        r#"{"stopped": {"bugs": {"at": "x", "why": "a restart on new code"}}}"#,
    );
    lab.run(&["start-bugs"]);
    let holds = lab.holds();
    assert_eq!(
        holds["stopped"]["bugs"],
        json!({"at": "x", "why": "a restart on new code"}),
        "{holds}"
    );
}

#[test]
fn start_starts_workers_one_to_n_of_a_lane() {
    let three = Lab::new("bugs3", &[]);
    three.put("sessions.json", r#"{"bugs": {"workers": 3}}"#);
    three.run(&["start-bugs"]);
    let t = three.t.display().to_string();
    assert_eq!(three.calls(), vec![
        format!("start pr-watch-bugs LANE=bugs FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-bugs-2 LANE=bugs WORKER=2 FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-bugs-3 LANE=bugs WORKER=3 FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop"),
    ]);
    let one = Lab::new("refactor1", &[]);
    one.run(&["start-refactor"]);
    assert_eq!(
        one.calls().len(),
        1,
        "no sessions.json: one worker, {:?}",
        one.calls()
    );
    let tools = Lab::new("tools2", &[]);
    tools.put("sessions.json", r#"{"tools": {"workers": 2}}"#);
    tools.run(&["start-tools"]);
    let t = tools.t.display().to_string();
    assert_eq!(tools.calls(), vec![
        format!("start pr-watch-tools-runner LANE=tools FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-tools-runner-2 LANE=tools WORKER=2 FIRST= /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run loop"),
    ]);
    let queue = Lab::new("queue", &[]);
    queue.run(&["start-queue"]);
    assert!(
        queue.calls()[0].starts_with("start pr-watch-queue FIRST= /usr/sbin/taskpolicy"),
        "{:?}",
        queue.calls()
    );
    let Told { out, .. } = queue.run(&["start-tests"]);
    assert_eq!(
        out,
        "the tests job runs: prw-dev run attach pr-watch-tests\n"
    );
    assert!(
        queue
            .log()
            .contains("tests: started: the tests job runs, by Claude"),
        "{}",
        queue.log()
    );
}

#[test]
fn turn_off_marks_the_loop_off_and_ends_it() {
    let lab = Lab::new(
        "off",
        &["pr-watch-tests", "pr-watch-errors", "pr-watch-watchdog"],
    );
    lab.put("lane-bugs.json", r#"{"seen": "12\n", "tries": "7"}"#);
    lab.put("lane-app.json", r#"{"tries": "9"}"#);
    let Told { code, out, .. } = lab.run(&["stop-tests"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "the tests job is off (start turns it on)\n")
    );
    lab.run(&["stop-errors"]);
    lab.run(&["unwatch"]);
    let waiting = lab.holds()["waiting"].clone();
    for key in ["suite", "errors", "watchdog"] {
        assert_eq!(waiting[key], "switched off: start turns it on", "{key}");
    }
    assert_eq!(
        lab.calls(),
        vec![
            "kill pr-watch-tests",
            "kill pr-watch-errors",
            "kill pr-watch-watchdog"
        ]
    );
    let bugs: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(
        bugs,
        json!({"tries": "7"}),
        "the seen mark is gone, the rest stays"
    );
    assert!(
        lab.log().contains("stop: the watchdog is off, by Claude"),
        "{}",
        lab.log()
    );
}

#[test]
fn set_hold_keeps_both_of_two_writers_and_resume_clears_the_top_pause() {
    let lab = Lab::new("writers", &[]);
    let state = lab.t.join("state");
    std::thread::scope(|s| {
        for who in ["a", "b"] {
            let state = &state;
            s.spawn(move || {
                for i in 0..20 {
                    Holds::set(state, Kind::Waiting, &format!("{who}{i}"), &json!("why")).unwrap();
                }
            });
        }
    });
    assert_eq!(lab.holds()["waiting"].as_object().unwrap().len(), 40);
    Holds::set(&state, Kind::Paused, "all", &json!("2026-10-07T17:00:00")).unwrap();
    lab.run(&["resume"]);
    assert!(lab.holds()["paused"].get("all").is_none());
}

fn queued(lab: &Lab, lane: &str, id: &str, title: &str) {
    queueworld::put(
        &Queue::at(&lab.t),
        "queued",
        lane,
        id,
        title,
        json!({}),
        false,
    );
}

fn here_of(lab: &Lab, file: &str) -> Value {
    let text = fs::read_to_string(lab.state(file)).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["pause-here"].clone()
}

#[test]
fn pause_at_keeps_the_item_id_of_an_id_a_title_or_a_title_start() {
    let lab = Lab::new("here-id", &[]);
    queued(&lab, "app", "first-item", "First item.");
    queued(&lab, "app", "second-item", "Second item.");
    queued(&lab, "app", "second-other", "Second other.");
    for (asked, id) in [
        ("First item", "first-item"),
        ("second-item", "second-item"),
        ("Second o", "second-other"),
        ("Second item.", "second-item"),
    ] {
        let Told { code, .. } = lab.run(&["pause-at", "queue", asked]);
        assert_eq!(code, 0, "{asked}");
        assert_eq!(
            here_of(&lab, "lane-app.json"),
            json!({"at": id, "why": ""}),
            "{asked}"
        );
    }
    let Told { code, out, .. } = lab.run(&["pause-at", "queue", "Second"]);
    assert_eq!(code, 2);
    assert!(
        out.contains("second-item") && out.contains("second-other"),
        "{out}"
    );
    let Told { code, .. } = lab.run(&["pause-at", "queue", "Nothing like it"]);
    assert_eq!(code, 2);
    assert_eq!(
        here_of(&lab, "lane-app.json"),
        json!({"at": "second-item", "why": ""})
    );
}

#[test]
fn pause_at_sets_and_clears_the_mark_and_refuses_an_unknown_lane() {
    let lab = Lab::new("here", &[]);
    queued(&lab, "app", "some-title", "Some title");
    queued(&lab, "bugs", "next-one", "Next one");
    let Told { code, out, .. } =
        lab.run_at(at(18, 2), Who::Board, &["pause-at", "queue", "Some title"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "the runner waits before \"Some title\"\n")
    );
    let marks: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("lane-app.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], json!({"at": "some-title", "why": ""}));
    assert!(
        lab.log().contains(
            "pause here set: the runner waits before \"Some title\", by you, on the board"
        ),
        "{}",
        lab.log()
    );
    let Told { code, out, .. } = lab.run(&["pause-at", "queue", ""]);
    assert_eq!((code, out.as_str()), (0, "the runner: no pause here\n"));
    let marks: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("lane-app.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], "");
    let Told { code, out, .. } = lab.run(&["pause-at", "nope", "x"]);
    assert_eq!(code, 2);
    assert!(
        out.contains("no runner nope: queue, bugs, testfix, tools or refactor"),
        "{out}"
    );
    lab.run(&["pause-at", "bugs", "Next one"]);
    lab.run(&["resume", "bugs"]);
    let marks: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], json!({"at": "next-one", "why": ""}));
    lab.put(
        "holds.json",
        r#"{"waiting": {"bugs": "reached your Pause here before \"Next one\""}}"#,
    );
    lab.run(&["resume", "bugs"]);
    let marks: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(marks["pause-here"], "");
    assert!(
        lab.holds()["waiting"].get("bugs").is_none(),
        "{}",
        lab.holds()
    );
}

#[test]
fn pause_at_before_first_start_is_kept_after_start() {
    let lab = Lab::new("here-before-start", &[]);
    queued(&lab, "app", "first-item", "First item");
    let Told { code, .. } = lab.run(&["pause-at", "queue", "First item"]);
    assert_eq!(code, 0);
    lab.run(&["start"]);
    let state = lab.t.join("state");
    let holds = holds_reader::read(&mut Kept::default(), &state);
    assert_eq!(
        holds.here.get("queue").map(String::as_str),
        Some("first-item")
    );
    assert_eq!(LaneMark::pause_here(&state, "queue"), "first-item");
}

#[test]
fn status_never_says_running_for_a_held_runner() {
    let lab = Lab::new("status", &["pr-watch-bugs", "pr-watch-tools-runner"]);
    lab.run(&["pause", "bugs"]);
    lab.put("holds.json", r#"{"paused": {"bugs": "t"}, "waiting": {"tools": "usage gate"}, "stopped": {"tests": {"at": "t", "why": ""}}}"#);
    let Told { code, out, .. } = lab.run(&["status"]);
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
fn resume_does_not_write_tools_standing_externally() {
    let flight = json!({
        "version": 1,
        "lane": "tools",
        "worker": "tools",
        "item": "x",
        "stage": "build",
        "since": 100,
        "pid": 0,
        "at": 100,
        "tools": {"held": {"build": 60}}
    })
    .to_string();
    let held = |lab: &Lab| -> Value {
        serde_json::from_str::<Value>(
            &fs::read_to_string(lab.state("standing-tools.json")).unwrap(),
        )
        .unwrap()["tools"]["held"]
            .clone()
    };
    let own = Lab::new("held-own", &[]);
    own.put("standing-tools.json", &flight);
    own.put(
        "holds.json",
        r#"{"paused": {"tools": "2026-10-07T17:32:00"}}"#,
    );
    own.run(&["resume", "tools"]);
    assert_eq!(held(&own), json!({"build": 60}));
}

#[test]
fn a_wrong_word_count_says_the_usage_and_exits_2() {
    let lab = Lab::new("usage", &[]);
    let Told { code, err, .. } = lab.run(&["pause", "bugs", "usage", "extra"]);
    assert_eq!((code, err.as_str()), (2, "usage: prw-dev run pause [all|queue|bugs|testfix|tools|refactor|tests|groom|dig|docsweep|docsfull|doctor|errors|finder|optimizer|release] [reason]\n"));
    assert_eq!(lab.run(&["pause-at"]).code, 2);
    assert_eq!(lab.run(&["status", "x"]).code, 2);
    assert_eq!(lab.run(&["pause", "nope"]).code, 2);
    assert_eq!(
        lab.run(&["health", "x"]),
        Told {
            code: 2,
            out: String::new(),
            err: "usage: prw-dev run health [--json]\n".to_string()
        }
    );
}

const UTILITY: &str = "/usr/sbin/taskpolicy -c utility caffeinate -i";

fn stopped_by_you() -> Value {
    json!({"at": "2026-10-07T17:00:00", "why": ""})
}

#[test]
fn start_starts_each_loop_that_does_not_run_in_order() {
    let lab = Lab::new("start-all", &["pr-watch-health"]);
    let all: Value = ["app", "bugs", "tests", "tools", "refactor"]
        .iter()
        .map(|id| (id.to_string(), stopped_by_you()))
        .collect();
    lab.put(
        "holds.json",
        &json!({"stopped": all, "waiting": {"bugs": "usage"}}).to_string(),
    );
    lab.put(".restarting", "");
    lab.put("sessions.json", r#"{"refactor": {"workers": 2}}"#);
    let Told { code, out, .. } = lab.run(&["start", "abc1234"]);
    let t = lab.t.display().to_string();
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            format!("started: prw-dev run attach pr-watch-queue (log: {t}/state/queue.log)\n")
                .as_str()
        )
    );
    assert_eq!(lab.calls(), vec![
        format!("start pr-watch-watchdog {UTILITY} {t}/board-window/target/release/prw-dev run watch"),
        format!("start pr-watch-errors /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run errors"),
        format!("start pr-watch-tests {UTILITY} {t}/board-window/target/release/prw-dev run tests"),
        format!("start pr-watch-bugs LANE=bugs FIRST= {UTILITY} {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-testfix LANE=testfix FIRST= {UTILITY} {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-tools-runner LANE=tools FIRST= {UTILITY} {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-refactor LANE=refactor FIRST= {UTILITY} {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-refactor-2 LANE=refactor WORKER=2 FIRST= {UTILITY} {t}/board-window/target/release/prw-dev run loop"),
        format!("start pr-watch-queue FIRST=abc1234 {UTILITY} {t}/board-window/target/release/prw-dev run loop"),
    ]);
    let holds = lab.holds();
    assert!(
        holds["stopped"].as_object().unwrap().is_empty()
            && holds["waiting"].as_object().unwrap().is_empty(),
        "{holds}"
    );
    assert!(
        !lab.state(".restarting").exists(),
        "no restart waits: its mark goes"
    );
    lab.run(&["start"]);
    assert_eq!(
        lab.calls().len(),
        9,
        "every one runs now: none starts again, no tenth"
    );
    let one = Lab::new("start-one-worker", &[]);
    one.run(&["start"]);
    assert_eq!(one.started().len(), 9);
    assert!(!one.started().contains(&"pr-watch-refactor-2".to_string()));
}

#[test]
fn restart_wait_leaves_a_worker_over_the_count_off() {
    let lab = Lab::new("wait-over", &[]);
    lab.put("sessions.json", r#"{"bugs": {"workers": 2}}"#);
    lab.put(".restart-pr-watch-bugs-3", "");
    lab.run(&["restart-wait"]);
    assert!(
        !lab.started().iter().any(|n| n.starts_with("pr-watch-bugs")),
        "{:?}",
        lab.calls()
    );
    assert!(!lab.state(".restart-pr-watch-bugs-3").exists());
}

#[test]
fn start_says_a_feature_runner_that_runs_and_keeps_a_waiting_restarts_mark() {
    let lab = Lab::new("start-running", &["pr-watch-queue", "pr-watch-restart"]);
    lab.put(
        "holds.json",
        &json!({"stopped": {"app": stopped_by_you()}}).to_string(),
    );
    lab.put(".restarting", "");
    let Told { code, out, .. } = lab.run(&["start"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "already running: prw-dev run attach pr-watch-queue\n")
    );
    assert!(lab.state(".restarting").exists());
    assert!(
        lab.holds()["stopped"].get("app").is_some(),
        "a runner that runs keeps its stop"
    );
}

#[test]
fn start_ends_a_stop_first_and_keeps_every_pause() {
    let lab = Lab::new("start-stopped", &["pr-watch-stop"]);
    lab.put("STOPPED", "2026-10-07T18:02:00 now\nending\n");
    lab.put(
        "holds.json",
        &json!({"stopped": {"app": stopped_by_you(), "bugs": stopped_by_you()},
        "paused": {"all": "2026-10-07T17:00:00", "bugs": "2026-10-07T17:00:00"}})
        .to_string(),
    );
    lab.on_sleep(|lab| {
        if lab.slept.borrow().len() == 2 {
            lab.put(
                "STOPPED",
                "2026-10-07T18:02:00 now\nending\nended 2026-10-07T18:03:00\n",
            );
        }
    });
    let Told { code, .. } = lab.run(&["start"]);
    assert_eq!(code, 0);
    assert_eq!(*lab.slept.borrow(), vec![1, 1]);
    assert_eq!(lab.calls()[0], "kill pr-watch-stop");
    assert!(!lab.state("STOPPED").exists());
    let holds = lab.holds();
    assert!(holds["stopped"].as_object().unwrap().is_empty(), "{holds}");
    assert_eq!(
        holds["paused"],
        json!({"all": "2026-10-07T17:00:00", "bugs": "2026-10-07T17:00:00"})
    );
    assert!(
        lab.log()
            .contains("stop: Start pressed: everything starts again"),
        "{}",
        lab.log()
    );
}

#[test]
fn boot_starts_nothing_while_stopped_by_you() {
    let lab = Lab::new("boot", &[]);
    lab.put(
        "STOPPED",
        "2026-10-07T18:02:00 now\nended 2026-10-07T18:03:00\n",
    );
    let Told { code, out, .. } = lab.run(&["boot"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "stopped by you: nothing started (Start starts it all)\n")
    );
    assert!(lab.calls().is_empty() && lab.state("STOPPED").exists());
    let free = Lab::new("boot-free", &[]);
    free.run(&["boot"]);
    assert_eq!(free.started().len(), 9);
    assert!(
        free.calls()
            .last()
            .unwrap()
            .starts_with("start pr-watch-queue FIRST= /usr/sbin/taskpolicy"),
        "{:?}",
        free.calls()
    );
}

#[test]
fn start_and_boot_create_a_missing_state_folder() {
    let lab = Lab::new("state-start", &[]);
    fs::remove_dir_all(lab.t.join("state")).unwrap();
    lab.run(&["start"]);
    assert!(lab.t.join("state").is_dir());
    let bare = Lab::new("state-boot", &[]);
    fs::remove_dir_all(bare.t.join("state")).unwrap();
    bare.run(&["boot"]);
    assert!(bare.t.join("state").is_dir());
}

#[test]
fn restart_marks_each_runner_that_runs_and_waits_in_its_own_session() {
    let lab = Lab::new(
        "restart",
        &[
            "pr-watch-bugs",
            "pr-watch-tools-runner",
            "pr-watch-watchdog",
        ],
    );
    let Told { code, out, .. } = lab.run(&["restart"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "restarts after its item: pr-watch-bugs pr-watch-tools-runner\n"
        )
    );
    let t = lab.t.display().to_string();
    assert_eq!(lab.calls(), vec![
        "kill pr-watch-watchdog".to_string(),
        format!("start pr-watch-watchdog {UTILITY} {t}/board-window/target/release/prw-dev run watch"),
        format!("start pr-watch-tests {UTILITY} {t}/board-window/target/release/prw-dev run tests"),
        format!("start pr-watch-restart n=0; until LANE= {t}/board-window/target/release/prw-dev run restart-wait; do n=$((n+1)); [ $n -ge 12 ] && break; sleep 10; done"),
    ]);
    for mark in [
        ".restart-pr-watch-bugs",
        ".restart-pr-watch-tools-runner",
        ".restarting",
    ] {
        assert!(lab.state(mark).exists(), "{mark}");
    }
    let stopped = lab.holds()["stopped"].clone();
    let why = json!({"at": "2026-10-07T18:02:00", "why": "a restart on new code"});
    assert_eq!(stopped, json!({"bugs": why, "tools": why}));
    let again = Lab::new("restart-again", &["pr-watch-bugs", "pr-watch-restart"]);
    again.run(&["restart"]);
    assert!(
        again.calls().contains(&"kill pr-watch-restart".to_string()),
        "{:?}",
        again.calls()
    );
    assert_eq!(
        again.started().last().map(String::as_str),
        Some("pr-watch-restart"),
        "an earlier wait runs the earlier files: it starts again"
    );
    let none = Lab::new("restart-none", &[]);
    let Told { out, .. } = none.run(&["restart"]);
    assert_eq!(out, "no runner runs: prw-dev run start starts them\n");
    assert_eq!(
        none.started(),
        vec!["pr-watch-tests"],
        "the tests job is started again whenever it is gone"
    );
}

#[test]
fn restart_with_a_list_it_could_not_read_says_so_and_restarts_nothing() {
    let lab = Lab::new(
        "restart-unlisted",
        &["pr-watch-bugs", "pr-watch-errors", "pr-watch-watchdog"],
    );
    *lab.host.fail.borrow_mut() = Some("ps: Resource temporarily unavailable".into());
    let Told { code, out, .. } = lab.run(&["restart"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "could not list the sessions (ps: Resource temporarily unavailable): nothing restarted, run it again\n"
        )
    );
    assert!(lab.calls().is_empty(), "{:?}", lab.calls());
    *lab.host.fail.borrow_mut() = None;
    let Told { out, .. } = lab.run(&["restart"]);
    assert_eq!(out, "restarts after its item: pr-watch-bugs\n");
}

#[test]
fn restart_leaves_a_runner_you_stopped_and_keeps_one_an_earlier_restart_marked() {
    let lab = Lab::new(
        "restart-stays",
        &["pr-watch-tests", "pr-watch-queue", "pr-watch-bugs"],
    );
    lab.put(
        "holds.json",
        &json!({"stopped": {"bugs": stopped_by_you()}}).to_string(),
    );
    let Told { out, .. } = lab.run(&["restart"]);
    assert_eq!(
        out,
        "restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs\n"
    );
    assert!(
        lab.state(".restart-pr-watch-queue").exists()
            && !lab.state(".restart-pr-watch-bugs").exists()
    );
    assert_eq!(
        lab.holds()["stopped"]["bugs"],
        stopped_by_you(),
        "its own stop is not turned into the restart's"
    );
    let all = Lab::new(
        "restart-all-stopped",
        &["pr-watch-tests", "pr-watch-bugs", "pr-watch-tools-runner"],
    );
    all.put(
        "holds.json",
        &json!({"stopped": {"bugs": stopped_by_you(), "tools": stopped_by_you()}}).to_string(),
    );
    let Told { out, .. } = all.run(&["restart"]);
    assert_eq!(out, "stays stopped: pr-watch-bugs pr-watch-tools-runner\n");
    assert!(
        all.calls().is_empty() && !all.state(".restarting").exists(),
        "no wait at all: {:?}",
        all.calls()
    );
    let twice = Lab::new(
        "restart-twice",
        &["pr-watch-tests", "pr-watch-bugs", "pr-watch-tools-runner"],
    );
    twice.run(&["restart"]);
    let Told { out, .. } = twice.run(&["restart"]);
    assert_eq!(
        out,
        "restarts after its item: pr-watch-bugs pr-watch-tools-runner\n"
    );
}

#[test]
fn restart_starts_the_loops_again_never_one_gone_or_turned_off() {
    let lab = Lab::new(
        "loops",
        &["pr-watch-bugs", "pr-watch-errors", "pr-watch-health"],
    );
    lab.run(&["restart"]);
    let t = lab.t.display().to_string();
    let calls = lab.calls();
    for call in [
        "kill pr-watch-errors",
        "kill pr-watch-health",
        &format!(
            "start pr-watch-errors /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run errors"
        ),
        &format!(
            "start pr-watch-health /usr/sbin/taskpolicy -c utility caffeinate -i {t}/board-window/target/release/prw-dev run health-loop"
        ),
    ] {
        assert!(calls.contains(&call.to_string()), "{call} in {calls:?}");
    }
    let gone = Lab::new("loops-gone", &["pr-watch-bugs"]);
    gone.run(&["restart"]);
    assert!(
        !gone
            .started()
            .iter()
            .any(|n| n == "pr-watch-errors" || n == "pr-watch-health"),
        "{:?}",
        gone.started()
    );
    let off = Lab::new("loops-off", &["pr-watch-bugs", "pr-watch-watchdog"]);
    off.put("holds.json", &json!({"waiting": {"suite": "switched off: start turns it on", "watchdog": "switched off: start turns it on"}}).to_string());
    off.run(&["restart"]);
    assert_eq!(off.started(), vec!["pr-watch-restart"], "{:?}", off.calls());
    let doctor = Lab::new("loops-doctor", &["pr-watch-bugs", "pr-watch-watchdog"]);
    doctor.running.set(true);
    doctor.run(&["restart"]);
    assert!(
        !doctor
            .calls()
            .contains(&"kill pr-watch-watchdog".to_string()),
        "{:?}",
        doctor.calls()
    );
    assert_eq!(
        *doctor.looked.borrow(),
        vec![format!(
            "{}/board-window/target/release/prw-dev run live [^ ]*-doctor.txt doctor",
            doctor.t.display()
        )]
    );
}

#[test]
fn restart_does_nothing_while_stopped() {
    let lab = Lab::new("restart-stopped", &["pr-watch-queue"]);
    lab.put("STOPPED", "2026-10-07T18:02:00 now\n");
    let Told { code, out, .. } = lab.run(&["restart"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "stopped by you: start starts everything on the new files\n"
        )
    );
    assert!(lab.calls().is_empty() && !lab.state(".restart-pr-watch-queue").exists());
}

#[test]
fn restart_killing_the_watchdog_logs_its_new_code_restart() {
    let lab = Lab::new("watchdog-log", &["pr-watch-bugs", "pr-watch-watchdog"]);
    lab.run(&["restart"]);
    let expected = format!("watchdog: {}", prw_dev::loops::passworld::NEW_CODE);
    assert!(
        lab.log().contains(&expected),
        "expected {expected:?} in {:?}",
        lab.log()
    );
    let doctor = Lab::new(
        "watchdog-log-doctor",
        &["pr-watch-bugs", "pr-watch-watchdog"],
    );
    doctor.running.set(true);
    doctor.run(&["restart"]);
    assert!(
        !doctor.log().contains(&expected),
        "unexpected {expected:?} in {:?}",
        doctor.log()
    );
}

#[test]
fn restart_wait_starts_each_runner_again_once_it_ended_then_the_watchdog() {
    let lab = Lab::new(
        "wait",
        &["pr-watch-tests", "pr-watch-queue", "pr-watch-watchdog"],
    );
    lab.put(".restart-pr-watch-queue", "");
    lab.put(".restart-pr-watch-tools-runner", "");
    lab.put(".restarting", "");
    lab.put(
        "holds.json",
        &json!({"stopped": {"app": stopped_by_you(), "tools": stopped_by_you()}}).to_string(),
    );
    lab.on_sleep(|lab| lab.host.kill("pr-watch-queue"));
    let Told { code, .. } = lab.run(&["restart-wait"]);
    assert_eq!(code, 0);
    assert_eq!(
        lab.started(),
        vec![
            "pr-watch-tools-runner",
            "pr-watch-queue",
            "pr-watch-watchdog"
        ]
    );
    assert_eq!(*lab.slept.borrow(), vec![3]);
    for gone in [
        ".restart-pr-watch-queue",
        ".restart-pr-watch-tools-runner",
        ".restarting",
    ] {
        assert!(!lab.state(gone).exists(), "{gone}");
    }
    assert!(lab.holds()["stopped"].as_object().unwrap().is_empty());
    let one = Lab::new("wait-one", &[]);
    one.put(".restart-pr-watch-refactor", "");
    one.put(".restart-pr-watch-refactor-2", "");
    one.run(&["restart-wait"]);
    assert_eq!(
        one.started()
            .iter()
            .filter(|n| n.starts_with("pr-watch-refactor"))
            .collect::<Vec<_>>(),
        vec!["pr-watch-refactor"],
        "the second worker stays off"
    );
    assert!(!one.state(".restart-pr-watch-refactor-2").exists());
    let taken = Lab::new("wait-taken", &["pr-watch-queue", "pr-watch-tests"]);
    taken.put(".restart-pr-watch-queue", "");
    taken.on_sleep(|lab| {
        lab.host.kill("pr-watch-queue");
        lab.remove("state/.restart-pr-watch-queue");
    });
    taken.run(&["restart-wait"]);
    assert!(
        !taken.started().contains(&"pr-watch-queue".to_string()),
        "{:?}",
        taken.calls()
    );
}

#[test]
fn restart_wait_starts_the_errors_and_health_loops_again_never_one_switched_off() {
    let asked = |name: &str| {
        let lab = Lab::new(name, &["pr-watch-errors", "pr-watch-health"]);
        lab.put(".restart-pr-watch-errors", "");
        lab.put(".restart-pr-watch-health", "");
        lab.on_sleep(|lab| {
            lab.host.kill("pr-watch-errors");
            lab.host.kill("pr-watch-health");
        });
        lab
    };
    let on = asked("wait-loops");
    on.run(&["restart-wait"]);
    let started = on.started();
    for name in ["pr-watch-errors", "pr-watch-health"] {
        assert!(started.contains(&name.to_string()), "{name}: {started:?}");
        assert!(!on.state(&format!(".restart-{name}")).exists());
    }
    let off = asked("wait-loops-off");
    off.put(
        "holds.json",
        &json!({"waiting": {"errors": "switched off: start turns it on"}}).to_string(),
    );
    off.run(&["restart-wait"]);
    assert!(!off.started().contains(&"pr-watch-errors".to_string()));
}

const LOOPS: [&str; 8] = [
    "pr-watch-queue",
    "pr-watch-bugs",
    "pr-watch-testfix",
    "pr-watch-tools-runner",
    "pr-watch-refactor",
    "pr-watch-tests",
    "pr-watch-errors",
    "pr-watch-watchdog",
];

fn kills(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| format!("kill {n}")).collect()
}

#[test]
fn stop_all_now_writes_stopped_and_starts_its_end() {
    let lab = Lab::new("stop-now", &[]);
    let Told { code, out, .. } = lab.run(&["stop-all", "now"]);
    assert_eq!((code, out.as_str()), (0, "stopping now (state/STOPPED)\n"));
    assert_eq!(
        fs::read_to_string(lab.state("STOPPED")).unwrap(),
        "2026-10-07T18:02:00 now\n"
    );
    assert_eq!(
        lab.calls(),
        vec![format!(
            "start pr-watch-stop LANE= {}/board-window/target/release/prw-dev run stop-wait",
            lab.t.display()
        )]
    );
    assert!(lab.log().contains("stop: Stop pressed (now): a push or a release under way finishes, then everything ends"), "{}", lab.log());
    assert!(
        lab.holds()["stopped"]
            .as_object()
            .is_none_or(serde_json::Map::is_empty),
        "no runner is held: {}",
        lab.holds()
    );
}

#[test]
fn stop_is_stop_after_and_holds_every_runner() {
    for words in [&["stop"][..], &["stop-all", "after"][..]] {
        let lab = Lab::new("stop-after", &[]);
        let Told { code, out, .. } = lab.run(words);
        assert_eq!(
            (code, out.as_str()),
            (0, "stopping after the current items (state/STOPPED)\n")
        );
        let mut held: Vec<String> = lab.holds()["stopped"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        held.sort();
        assert_eq!(held, ["app", "bugs", "refactor", "tests", "tools"]);
        assert_eq!(
            lab.holds()["stopped"]["app"],
            json!({"at": "2026-10-07T18:02:00", "why": "", "by": "you"})
        );
        assert!(
            lab.log()
                .contains("stop: Stop pressed (after the current items)"),
            "{}",
            lab.log()
        );
    }
    let lab = Lab::new("stop-soon", &[]);
    assert_eq!(
        lab.run(&["stop-all", "soon"]),
        Told {
            code: 2,
            out: "prw-dev run stop-all now|after\n".to_string(),
            err: String::new()
        }
    );
    assert!(!lab.state("STOPPED").exists() && lab.calls().is_empty());
    let ended = Lab::new("stop-ended", &[]);
    ended.put(
        "STOPPED",
        "2026-10-07T18:02:00 now\nending\nended 2026-10-07T18:03:00\n",
    );
    let Told { code, out, .. } = ended.run(&["stop-all", "now"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "stopped already: prw-dev run start starts everything\n")
    );
    assert_eq!(ended.calls(), Vec::<String>::new());
    let again = Lab::new("stop-runs", &["pr-watch-stop"]);
    again.run(&["stop-all", "now"]);
    assert!(
        again.calls().is_empty(),
        "its end runs already: {:?}",
        again.calls()
    );
}

#[test]
fn stop_all_now_refuses_when_mark_cannot_be_written() {
    let lab = Lab::new("stop-now-unwritable", &[]);
    fs::create_dir_all(lab.state("STOPPED")).unwrap();
    let Told { code, out, .. } = lab.run(&["stop-all", "now"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("Stop was not recorded"), "{out}");
    assert!(!lab.log().contains("Stop pressed"), "{}", lab.log());
    assert!(lab.calls().is_empty(), "{:?}", lab.calls());
}

#[test]
fn stop_all_after_refuses_when_mark_cannot_be_written() {
    let lab = Lab::new("stop-after-unwritable", &[]);
    fs::create_dir_all(lab.state("STOPPED")).unwrap();
    let Told { code, out, .. } = lab.run(&["stop-all", "after"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("Stop was not recorded"), "{out}");
    assert!(
        lab.holds()["stopped"]
            .as_object()
            .is_none_or(serde_json::Map::is_empty),
        "{}",
        lab.holds()
    );
    assert!(!lab.log().contains("Stop pressed"), "{}", lab.log());
    assert!(lab.calls().is_empty(), "{:?}", lab.calls());
}

#[test]
fn stop_wait_now_waits_for_the_push_then_ends_every_loop_and_only_the_sessions() {
    let alive: Vec<&str> = LOOPS
        .iter()
        .copied()
        .chain(["pr-watch-health", "pr-watch-refactor-2"])
        .collect();
    let lab = Lab::new("wait-now", &alive);
    lab.put("STOPPED", "2026-10-07T18:02:00 now\n");
    fs::create_dir_all(lab.state(".ship.lock")).unwrap();
    lab.put(".ship.lock/pid", "41\n");
    lab.put(".restart-pr-watch-bugs", "");
    lab.put(".restarting", "");
    lab.living.borrow_mut().extend([41, 701]);
    lab.sessions.borrow_mut().push(701);
    lab.on_sleep(|lab| {
        if lab.slept.borrow().len() == 2 {
            lab.living.borrow_mut().remove(&41);
        }
    });
    let Told { code, .. } = lab.run(&["stop-wait"]);
    assert_eq!(code, 0);
    let stopped = fs::read_to_string(lab.state("STOPPED")).unwrap();
    let lines: Vec<&str> = stopped.lines().collect();
    assert_eq!(
        lines[1..3],
        ["waits: a push or release under way", "ending"]
    );
    assert_eq!(lines.last(), Some(&"ended 2026-10-07T18:02:00"));
    let mut order = vec!["pr-watch-restart"];
    order.extend(LOOPS);
    order.extend([
        "pr-watch-health",
        "pr-watch-refactor-2",
        "pr-watch-groom-sweep",
        "pr-watch-docs-sweep",
        "pr-watch-dig",
        "pr-watch-optimizer",
    ]);
    assert_eq!(lab.calls(), kills(&order));
    assert!(!lab.state(".restart-pr-watch-bugs").exists() && !lab.state(".restarting").exists());
    assert_eq!(*lab.ended.borrow(), vec![701]);
    assert_eq!(*lab.slept.borrow(), vec![5, 5]);
    let log = lab.log();
    assert_eq!(
        log.matches("stop: waits: a push or release under way")
            .count(),
        1,
        "said once: {log}"
    );
    assert!(log.trim_end().ends_with("stop: everything ended (stopped by you); Start (prw-dev run start) starts it all again"), "{log}");
    let job: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("tests-job.json")).unwrap()).unwrap();
    assert_eq!(job, json!({"state": "off", "at": "2026-10-07T18:02:00"}));
    assert_eq!(
        *lab.freed.borrow(),
        vec![Vec::<String>::new()],
        "let go once, after every loop ended"
    );
}

#[test]
fn stop_wait_after_names_each_loop_and_a_start_ends_it() {
    let lab = Lab::new("wait-after", &["pr-watch-tests", "pr-watch-refactor-2"]);
    lab.put("STOPPED", "2026-10-07T18:02:00 after\n");
    lab.on_sleep(|lab| {
        lab.host.kill("pr-watch-tests");
        lab.host.kill("pr-watch-refactor-2");
    });
    lab.run(&["stop-wait"]);
    let stopped = fs::read_to_string(lab.state("STOPPED")).unwrap();
    assert_eq!(
        stopped.lines().nth(1),
        Some("waits: the tests job, the Refactor runner's worker 2, on their items")
    );
    assert_eq!(*lab.slept.borrow(), vec![5]);
    let started = Lab::new("wait-start", &["pr-watch-tests"]);
    started.put("STOPPED", "2026-10-07T18:02:00 after\n");
    started.on_sleep(|lab| lab.remove("state/STOPPED"));
    started.run(&["stop-wait"]);
    assert_eq!(
        started.calls(),
        kills(&["pr-watch-restart"]),
        "a Start meanwhile: nothing ended"
    );
}

#[test]
fn stop_wait_after_waits_while_the_sessions_could_not_be_listed() {
    let lab = Lab::new("wait-unlisted", &["pr-watch-refactor-2"]);
    lab.put("STOPPED", "2026-10-07T18:02:00 after\n");
    lab.living.borrow_mut().insert(701);
    lab.sessions.borrow_mut().push(701);
    *lab.host.fail.borrow_mut() = Some("ps: Resource temporarily unavailable".into());
    lab.on_sleep(|lab| {
        assert!(lab.ended.borrow().is_empty(), "{:?}", lab.ended.borrow());
        if lab.host.fail.borrow_mut().take().is_none() {
            lab.host.kill("pr-watch-refactor-2");
        } else {
            let holds = prw_dev::reader::holds::read(
                &mut prw_dev::reader::Kept::default(),
                &lab.t.join("state"),
            );
            assert_eq!(
                prw_dev::progress::holdwords::HoldWords(&holds).stop(),
                vec![
                    "after the current items, pressed at 18:02 · waits for the list of the sessions, which cannot be read now"
                ]
            );
        }
    });
    lab.run(&["stop-wait"]);
    let stopped = fs::read_to_string(lab.state("STOPPED")).unwrap();
    assert_eq!(
        stopped.lines().skip(1).take(3).collect::<Vec<_>>(),
        [
            "waits: the list of the sessions, which cannot be read now",
            "waits: the Refactor runner's worker 2, on their items",
            "ending"
        ]
    );
    assert_eq!(*lab.slept.borrow(), vec![5, 5]);
    assert_eq!(*lab.ended.borrow(), vec![701], "once worker 2 ended");
}

#[test]
fn the_end_keeps_each_work_folder_and_clears_the_tools_flight() {
    let lab = Lab::new("keeps", &[]);
    lab.put("STOPPED", "2026-10-07T18:02:00 now\n");
    lab.put(
        "standing-tools.json",
        r#"{"version":1,"lane":"tools","worker":"tools","item":"x","stage":"check","since":1,"pid":0,"at":1,"tools":{"by":"runner"}}"#,
    );
    lab.put("sessions.json", r#"{"refactor": {"workers": 2}}"#);
    lab.run(&["stop-wait"]);
    let names = [
        "dev",
        "bugs",
        "testfix",
        "refactor",
        "fix",
        "bugfix",
        "testfix-fix",
        "refactor-fix",
        "tools-fix",
        "tools",
        "refactor-2",
        "refactor-2-fix",
    ];
    let want: Vec<String> = names
        .iter()
        .map(|n| format!("/home/code/pr-watch-work/{n} {n} · Stopped by you"))
        .collect();
    assert_eq!(*lab.kept.borrow(), want);
    assert!(
        lab.log()
            .contains("stop: kept what dev had uncommitted: branch stopped/dev-20261007-180300"),
        "{}",
        lab.log()
    );
    assert!(lab.state("standing-tools.json").exists());
    let merged = Lab::new("keeps-live", &[]);
    merged.put("STOPPED", "x now\n");
    merged.put(
        "standing-tools.json",
        r#"{"version":1,"lane":"tools","worker":"tools","item":"x","stage":"live","since":1,"pid":0,"at":1,"tools":{"by":"runner"}}"#,
    );
    merged.run(&["stop-wait"]);
    assert!(
        merged.state("standing-tools.json").exists(),
        "merged: it waits for the restart, not built again"
    );
}

#[test]
fn the_end_keeps_the_folders_of_a_worker_above_the_count() {
    let lab = Lab::new("keeps-above", &["pr-watch-bugs-3"]);
    lab.put("STOPPED", "2026-10-07T18:02:00 now\n");
    lab.put("sessions.json", r#"{"bugs": {"workers": 2}}"#);
    lab.run(&["stop-wait"]);
    let names = [
        "dev",
        "bugs",
        "testfix",
        "refactor",
        "fix",
        "bugfix",
        "testfix-fix",
        "refactor-fix",
        "tools-fix",
        "tools",
        "bugs-2",
        "bugs-2-fix",
        "bugs-3",
        "bugs-3-fix",
    ];
    let want: Vec<String> = names
        .iter()
        .map(|n| format!("/home/code/pr-watch-work/{n} {n} · Stopped by you"))
        .collect();
    assert_eq!(*lab.kept.borrow(), want);
    assert!(lab.calls().contains(&"kill pr-watch-bugs-3".to_string()));
}

#[test]
fn only_a_runner_session_is_ended() {
    for command in ["claude -p build", "agy -p build", "/x/claude -p y"] {
        assert!(RealEnds::ours(command, 100, 100), "{command}");
    }
    for command in ["claude", "sleep 60", "sleep-not-a-session", "xclaude -p y"] {
        assert!(!RealEnds::ours(command, 100, 100), "{command}");
    }
    assert!(
        !RealEnds::ours("claude -p review", 60, 3660),
        "a pid file an hour older than its process: the pid is someone else's"
    );
}

fn git(repo: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn free_origin_drops_this_macs_lock_and_leaves_another_macs() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("control-origin-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "-q", "--bare", "origin.git"]);
    git(&base, &["clone", "-q", "origin.git", "repo"]);
    git(&base, &["clone", "-q", "origin.git", "other"]);
    let (repo, other) = (base.join("repo"), base.join("other"));
    let tools = repo.join("dev");
    fs::create_dir_all(tools.join("state")).unwrap();
    let queue = Queue::new(
        &tools,
        repo.clone(),
        PathBuf::from("/usr/bin/git"),
        std::time::Duration::from_secs(60),
    );
    let lock = || git(&repo, &["ls-remote", "origin", "refs/runner/lock"]);
    let take = |host: &str| {
        let tree = git(&other, &["mktree"]);
        let commit = git(
            &other,
            &[
                "commit-tree",
                &tree,
                "-m",
                &format!("{host} 2026-10-07T18:00:00Z"),
            ],
        );
        git(
            &other,
            &[
                "push",
                "-q",
                "--force",
                "origin",
                &format!("{commit}:refs/runner/lock"),
            ],
        );
        fs::write(tools.join("state/origin-lock.json"), "{}\n").unwrap();
    };
    take("mac-a");
    assert_ne!(lock(), "");
    let mac_a = Origin {
        q: queue,
        host: "mac-a".into(),
        now: 0,
    };
    mac_a.let_go();
    assert_eq!(lock(), "", "this Mac's lock is gone");
    assert!(!tools.join("state/origin-lock.json").exists());
    take("mac-b");
    mac_a.let_go();
    assert!(
        lock().contains("refs/runner/lock"),
        "another Mac's lock stays"
    );
    assert!(
        !tools.join("state/origin-lock.json").exists(),
        "the state file goes both times"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn stop_now_names_a_tools_merge_and_never_a_lock_whose_holder_is_gone() {
    let lab = Lab::new("wait-locks", &[]);
    lab.put("STOPPED", "2026-10-07T18:02:00 now\n");
    let (lock, pid) = (".ship.lock", "41");
    fs::create_dir_all(lab.state(lock)).unwrap();
    lab.put(&format!("{lock}/pid"), &format!("{pid}\n"));
    lab.living.borrow_mut().insert(41);
    lab.on_sleep(|lab| lab.living.borrow_mut().clear());
    lab.run(&["stop-wait"]);
    let stopped = fs::read_to_string(lab.state("STOPPED")).unwrap();
    assert_eq!(
        stopped.lines().nth(1),
        Some("waits: a push or release under way"),
        "{stopped}"
    );
}

fn keep_lab(name: &str) -> (PathBuf, PathBuf, Queue) {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("control-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    git(&base, &["init", "-q", "dev"]);
    let dev = base.join("dev");
    for (key, value) in [("user.name", "t"), ("user.email", "t@t")] {
        git(&dev, &["config", key, value]);
    }
    fs::write(dev.join("a.txt"), "one\n").unwrap();
    git(&dev, &["add", "-A"]);
    git(&dev, &["commit", "-q", "-m", "first"]);
    let queue = Queue::new(
        &base,
        dev.clone(),
        PathBuf::from("/usr/bin/git"),
        std::time::Duration::from_secs(60),
    );
    (base, dev, queue)
}

#[test]
fn keep_work_puts_what_is_uncommitted_on_a_branch_and_leaves_the_folder_clean() {
    let (base, dev, queue) = keep_lab("keep");
    let nothing = queue.branch.keep_work(&dev, "dev", "Stopped by you");
    assert!(matches!(nothing, Ok(None)), "nothing to keep: {nothing:?}");
    let none = queue
        .branch
        .keep_work(&base.join("nothing"), "dev", "Stopped by you");
    assert!(matches!(none, Ok(None)), "no folder: {none:?}");
    fs::write(dev.join("a.txt"), "two\n").unwrap();
    fs::write(dev.join("b.txt"), "new\n").unwrap();
    let branch = queue
        .branch
        .keep_work(&dev, "dev", "Stopped by you")
        .expect("kept")
        .expect("a branch");
    assert!(branch.starts_with("stopped/dev-"), "{branch}");
    assert_eq!(
        git(&dev, &["status", "--porcelain"]),
        "",
        "the folder is clean"
    );
    assert_eq!(
        git(&dev, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "HEAD",
        "left on a detached head"
    );
    assert_eq!(git(&dev, &["show", &format!("{branch}:a.txt")]), "two");
    assert_eq!(git(&dev, &["show", &format!("{branch}:b.txt")]), "new");
    assert_eq!(
        git(&dev, &["log", "-1", "--format=%s", &branch]),
        "Stopped by you: what the session left uncommitted"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn keep_work_whose_status_fails_says_it_could_not_keep() {
    let (base, dev, queue) = keep_lab("keep-broken-index");
    fs::write(dev.join(".git/index"), "not an index").unwrap();
    fs::write(dev.join("a.txt"), "two\n").unwrap();
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(&dev)
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    assert!(!status.status.success(), "the status must fail here");
    let said = String::from_utf8_lossy(&status.stderr)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();
    assert!(!said.is_empty(), "git says why its status failed");
    let kept = queue.branch.keep_work(&dev, "dev", "Stopped by you");
    assert!(
        matches!(&kept, Err(prw_dev::error::Error::Failed(why)) if *why == said),
        "{kept:?}"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn keep_work_that_cannot_make_its_branch_says_so_and_makes_none() {
    let (base, dev, queue) = keep_lab("keep-no-branch");
    git(&dev, &["branch", "stopped"]);
    fs::write(dev.join("a.txt"), "two\n").unwrap();
    let kept = queue.branch.keep_work(&dev, "dev", "Stopped by you");
    assert!(
        matches!(&kept, Err(prw_dev::error::Error::Failed(why)) if !why.is_empty()),
        "{kept:?}"
    );
    assert_eq!(git(&dev, &["branch", "--list", "stopped/*"]), "");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn start_on_a_lane_with_a_worker_down_starts_it_and_takes_your_stop_back() {
    let lab = Lab::new("worker-down", &["pr-watch-bugs"]);
    lab.put("sessions.json", r#"{"bugs": {"workers": 2}}"#);
    lab.put(
        "holds.json",
        r#"{"stopped": {"bugs": {"at": "x", "why": "", "by": "you"}}}"#,
    );
    lab.run(&["start-bugs"]);
    assert_eq!(lab.calls().len(), 1, "{:?}", lab.calls());
    assert!(
        lab.calls()[0].starts_with("start pr-watch-bugs-2 "),
        "{:?}",
        lab.calls()
    );
    let holds = lab.holds();
    assert!(holds["stopped"].get("bugs").is_none(), "{holds}");
}

#[test]
fn the_watchdogs_start_on_a_lane_with_a_worker_down_keeps_your_stop() {
    let lab = Lab::new("worker-down-scale", &["pr-watch-bugs"]);
    lab.put("sessions.json", r#"{"bugs": {"workers": 2}}"#);
    lab.put(
        "holds.json",
        r#"{"stopped": {"bugs": {"at": "x", "why": "", "by": "you"}}}"#,
    );
    lab.run_at(at(18, 2), Who::Autoscale, &["start-bugs"]);
    assert_eq!(lab.calls().len(), 1, "{:?}", lab.calls());
    assert!(
        lab.calls()[0].starts_with("start pr-watch-bugs-2 "),
        "{:?}",
        lab.calls()
    );
    let holds = lab.holds();
    assert_eq!(
        holds["stopped"]["bugs"],
        json!({"at": "x", "why": "", "by": "you"}),
        "{holds}"
    );
}

#[test]
fn start_on_a_lane_with_a_worker_down_keeps_the_restart_hold() {
    let lab = Lab::new("worker-down-restart", &["pr-watch-bugs"]);
    lab.put("sessions.json", r#"{"bugs": {"workers": 2}}"#);
    lab.put(
        "holds.json",
        r#"{"stopped": {"bugs": {"at": "x", "why": "a restart on new code"}}}"#,
    );
    lab.run(&["start-bugs"]);
    assert_eq!(lab.calls().len(), 1, "{:?}", lab.calls());
    assert!(
        lab.calls()[0].starts_with("start pr-watch-bugs-2 "),
        "{:?}",
        lab.calls()
    );
    let holds = lab.holds();
    assert_eq!(
        holds["stopped"]["bugs"],
        json!({"at": "x", "why": "a restart on new code"}),
        "{holds}"
    );
}

#[test]
fn the_end_ends_the_sweeps() {
    let lab = Lab::new(
        "wait-sweeps",
        &[
            "pr-watch-groom-sweep",
            "pr-watch-docs-sweep",
            "pr-watch-dig",
            "pr-watch-optimizer",
        ],
    );
    lab.put("STOPPED", "2026-10-07T18:02:00 now\n");
    let Told { code, .. } = lab.run(&["stop-wait"]);
    assert_eq!(code, 0);
    assert!(
        lab.host.alive.borrow().is_empty(),
        "left: {:?}",
        lab.host.alive.borrow()
    );
}

fn look_at(lab: &Lab, minutes_before: i64) {
    let when = std::time::SystemTime::from(
        (at(18, 2) - jiff::SignedDuration::from_mins(minutes_before)).timestamp(),
    );
    let file = fs::File::create(lab.state(".watchdog-up")).unwrap();
    file.set_modified(when).unwrap();
}

#[test]
fn the_tray_starts_a_dead_watchdog_once() {
    let lab = Lab::new("tray-dead", &[]);
    let said = lab.run(&["revive-watchdog"]);
    assert_eq!(said.code, 0);
    let calls = lab.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        calls[0].starts_with("start pr-watch-watchdog "),
        "{calls:?}"
    );
    let log = lab.log();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(
        lines[0].contains("tray: the watchdog was not running"),
        "{log}"
    );
    look_at(&lab, 0);
    lab.run(&["revive-watchdog"]);
    assert_eq!(lab.calls().len(), 1);
}

#[test]
fn the_tray_leaves_the_watchdog_alone_when_the_sessions_cannot_be_read() {
    let lab = Lab::new("tray-read-fail", &[]);
    *lab.host.fail.borrow_mut() = Some("ps: No such file or directory".into());
    let said = lab.run(&["revive-watchdog"]);
    assert_eq!(said.code, 0);
    assert!(lab.calls().is_empty(), "{:?}", lab.calls());
    assert!(lab.log().is_empty(), "{}", lab.log());
    assert!(!lab.t.join("state/.watchdog-up").exists());
}

#[test]
fn the_tray_leaves_a_stopped_or_switched_off_watchdog() {
    let lab = Lab::new("tray-held", &[]);
    lab.put("STOPPED", "");
    lab.run(&["revive-watchdog"]);
    assert_eq!(lab.calls(), Vec::<String>::new());
    lab.remove("state/STOPPED");
    lab.run(&["unwatch"]);
    lab.run(&["revive-watchdog"]);
    assert!(lab.started().is_empty(), "{:?}", lab.calls());
}

#[test]
fn the_tray_restarts_a_watchdog_with_no_look_in_10_min() {
    let lab = Lab::new("tray-stale", &["pr-watch-watchdog"]);
    look_at(&lab, 11);
    lab.run(&["revive-watchdog"]);
    let calls = lab.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0], "kill pr-watch-watchdog");
    assert!(
        calls[1].starts_with("start pr-watch-watchdog "),
        "{calls:?}"
    );
    assert!(
        lab.log().contains("made no look in 10 min"),
        "{}",
        lab.log()
    );
}

#[test]
fn the_tray_leaves_a_watchdog_that_runs_a_doctor() {
    let lab = Lab::new("tray-doctor", &["pr-watch-watchdog"]);
    look_at(&lab, 11);
    lab.running.set(true);
    lab.run(&["revive-watchdog"]);
    assert_eq!(lab.calls(), Vec::<String>::new());
}

#[test]
fn the_tray_leaves_a_running_watchdog() {
    let lab = Lab::new("tray-fine", &["pr-watch-watchdog"]);
    look_at(&lab, 2);
    lab.run(&["revive-watchdog"]);
    assert_eq!(lab.calls(), Vec::<String>::new());
}

#[test]
fn pause_pause_at_and_stop_after_keep_optional_reason() {
    let lab = Lab::new("pause-reason", &[]);
    let Told { code, .. } = lab.run(&["pause", "all", "usage"]);
    assert_eq!(code, 0);
    assert_eq!(
        lab.holds()["paused"]["all"],
        json!({"at": "2026-10-07T18:02:00", "why": "usage"})
    );
    assert!(lab.log().contains("usage"), "{}", lab.log());
    let Told { code, .. } = lab.run(&["pause", "bugs"]);
    assert_eq!(code, 0);
    assert_eq!(
        lab.holds()["paused"]["bugs"],
        json!({"at": "2026-10-07T18:02:00", "why": ""})
    );
    queued(&lab, "bugs", "b1", "First bug");
    let Told { code, .. } = lab.run(&["pause-at", "bugs", "b1", "waiting on CI"]);
    assert_eq!(code, 0);
    let lane: Value =
        serde_json::from_str(&fs::read_to_string(lab.state("lane-bugs.json")).unwrap()).unwrap();
    assert_eq!(
        lane["pause-here"],
        json!({"at": "b1", "why": "waiting on CI"})
    );
    assert!(lab.log().contains("waiting on CI"), "{}", lab.log());
    assert_eq!(
        prw_dev::cmds::lanemark::LaneMark::pause_here(&lab.t.join("state"), "bugs"),
        "b1"
    );
    let Told { code, .. } = lab.run(&["stop-tools", "a restart on new code"]);
    assert_eq!(code, 0);
    assert_eq!(
        lab.holds()["stopped"]["tools"],
        json!({"at": "2026-10-07T18:02:00", "why": "a restart on new code", "by": "you"})
    );
    let holds = Holds::read(&lab.t.join("state")).unwrap();
    assert!(holds.stopped["tools"].by_you);
    assert_eq!(
        holds.held(false, "tools").words(),
        "stopped by you: a restart on new code"
    );
    assert!(lab.log().contains("a restart on new code"), "{}", lab.log());
    let Told { code, .. } = lab.run(&["stop-all", "after", "done for today"]);
    assert_eq!(code, 0);
    assert_eq!(
        lab.holds()["stopped"]["app"],
        json!({"at": "2026-10-07T18:02:00", "why": "done for today", "by": "you"})
    );
    assert!(lab.log().contains("done for today"), "{}", lab.log());
}

#[test]
fn a_runner_the_watchdog_starts_for_more_workers_says_the_watchdog_started_it() {
    let lab = Lab::new("scale", &[]);
    lab.run_at(at(18, 2), Who::Autoscale, &["start-bugs"]);
    let log = lab.log();
    assert!(
        log.contains("[bugs] started: the bug runner runs, by the watchdog (more workers)"),
        "{log}"
    );
    assert!(!log.contains("by Claude"), "{log}");
}

#[test]
fn health_with_the_compact_marks_the_image_left_shows_no_compact_line() {
    let lab = Lab::new("stale-compact-marks", &[]);
    for (mark, text) in [
        ("builds-compact.want", ""),
        ("builds-compacted.at", ""),
        ("builds-compact.at", ""),
        ("builds-compact.failed", "hdiutil compact: failed"),
        ("builds-compact.stuck", "2"),
        ("builds-skip-said.at", ""),
    ] {
        lab.put(mark, text);
    }
    let told = lab.health();
    assert!(
        !told.out.contains("compact") && !told.out.contains("wastes"),
        "{}",
        told.out
    );
}

#[test]
fn pause_over_broken_holds_fails_keeps_file_ends_no_pid_and_logs_no_paused() {
    let lab = Lab::new("pause-broken-holds", &["pr-watch-bugs"]);
    let broken = "{\"paused\": {\"bugs\": ";
    lab.put("holds.json", broken);
    fs::write(lab.t.join("sessions/a.pid"), "4242\n").unwrap();
    fs::write(lab.t.join("sessions/a.how"), "x\ny\nbugs\n").unwrap();
    lab.living.borrow_mut().insert(4242);

    let Told { code, out, err } = lab.run(&["pause", "bugs"]);
    assert_eq!(code, 1, "out={out:?} err={err:?}");
    assert!(
        err.contains("not paused:") && err.contains("holds.json"),
        "err={err:?}"
    );
    assert!(lab.ended.borrow().is_empty(), "ended={:?}", lab.ended);
    assert!(
        !lab.log().contains("paused by you") && lab.log().contains("not paused:"),
        "log={}",
        lab.log()
    );
    assert_eq!(fs::read_to_string(lab.state("holds.json")).unwrap(), broken);
}

#[test]
fn resume_stop_after_and_stop_all_over_broken_holds_fail_and_keep_file() {
    let broken = "{\"paused\": {\"bugs\": ";

    let lab = Lab::new("resume-broken-holds", &["pr-watch-bugs"]);
    lab.put("holds.json", broken);
    let Told { code, err, .. } = lab.run(&["resume", "bugs"]);
    assert_eq!(code, 1, "err={err:?}");
    assert!(
        err.contains("not resumed:") && err.contains("holds.json"),
        "err={err:?}"
    );
    assert!(!lab.log().contains("resumed "), "log={}", lab.log());
    assert_eq!(fs::read_to_string(lab.state("holds.json")).unwrap(), broken);

    let lab = Lab::new("stop-after-broken-holds", &["pr-watch-bugs"]);
    lab.put("holds.json", broken);
    let Told { code, err, .. } = lab.run(&["stop-bugs"]);
    assert_eq!(code, 1, "err={err:?}");
    assert!(
        err.contains("not stopped:") && err.contains("holds.json"),
        "err={err:?}"
    );
    assert!(!lab.log().contains("stops after"), "log={}", lab.log());
    assert_eq!(fs::read_to_string(lab.state("holds.json")).unwrap(), broken);

    let lab = Lab::new("stop-all-broken-holds", &["pr-watch-bugs"]);
    lab.put("holds.json", broken);
    let Told { code, err, .. } = lab.run(&["stop-all", "after"]);
    assert_eq!(code, 1, "err={err:?}");
    assert!(
        err.contains("not stopped:") && err.contains("holds.json"),
        "err={err:?}"
    );
    assert!(!lab.state("STOPPED").exists());
    assert!(lab.calls().is_empty(), "calls={:?}", lab.calls());
    assert!(!lab.log().contains("Stop pressed"), "log={}", lab.log());
    assert_eq!(fs::read_to_string(lab.state("holds.json")).unwrap(), broken);
}

#[test]
fn start_over_broken_holds_still_starts_everything_and_says_stops_not_cleared() {
    let lab = Lab::new("start-broken-holds", &[]);
    let broken = "{\"stopped\": {\"bugs\": ";
    lab.put(
        "STOPPED",
        "2026-10-07T18:02:00 after\nended 2026-10-07T18:03:00\n",
    );
    lab.put("holds.json", broken);

    let Told { code, out, .. } = lab.run(&["start"]);
    assert_eq!(code, 0, "out={out:?}");
    assert!(!lab.state("STOPPED").exists());
    assert!(
        out.contains("the stops in state/holds.json could not be taken back:"),
        "out={out:?}"
    );
    assert!(
        lab.log()
            .contains("the stops in state/holds.json could not be taken back:"),
        "log={}",
        lab.log()
    );
    assert!(
        lab.calls()
            .iter()
            .any(|c| c.starts_with("start pr-watch-queue ")),
        "calls={:?}",
        lab.calls()
    );
    assert_eq!(fs::read_to_string(lab.state("holds.json")).unwrap(), broken);
}

#[test]
fn holds_set_keeps_broken_or_unwritable_file_and_writes_missing_or_empty() {
    let lab = Lab::new("holds-strict", &[]);
    let state = lab.t.join("state");
    let file = state.join("holds.json");

    Holds::set(
        &state,
        Kind::Paused,
        "bugs",
        &json!({"at": "t", "why": "w"}),
    )
    .unwrap();
    assert!(Holds::read(&state).unwrap().paused.contains_key("bugs"));

    fs::write(&file, "").unwrap();
    Holds::set(
        &state,
        Kind::Paused,
        "tools",
        &json!({"at": "t", "why": "w"}),
    )
    .unwrap();
    assert!(Holds::read(&state).unwrap().paused.contains_key("tools"));

    let cut = b"{\"paused\": {\"bugs\": ";
    fs::write(&file, cut).unwrap();
    assert!(Holds::set(&state, Kind::Paused, "app", &json!({"at": "t", "why": "w"})).is_err());
    assert_eq!(fs::read(&file).unwrap(), cut);
    assert!(Holds::set_text(&state, Kind::Paused, "bugs", "").is_err());
    assert_eq!(fs::read(&file).unwrap(), cut);

    let bad_utf8: &[u8] = &[0xff, 0xfe, 0x00];
    fs::write(&file, bad_utf8).unwrap();
    assert!(Holds::set(&state, Kind::Paused, "app", &json!({"at": "t", "why": "w"})).is_err());
    assert_eq!(fs::read(&file).unwrap(), bad_utf8);

    let array = b"[]";
    fs::write(&file, array).unwrap();
    assert!(Holds::set(&state, Kind::Paused, "app", &json!({"at": "t", "why": "w"})).is_err());
    assert_eq!(fs::read(&file).unwrap(), array);

    let blocked_state = lab.t.join("not-a-dir");
    fs::write(&blocked_state, "x").unwrap();
    let err = Holds::set(
        &blocked_state,
        Kind::Paused,
        "app",
        &json!({"at": "t", "why": "w"}),
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("holds.json"), "{err}");
}

#[test]
fn start_rejects_invalid_first_sha_with_shell_metachars() {
    let lab = Lab::new("bad-first-sha", &[]);
    for bad in ["abc1234; touch pwn", "$(id)", "abc123", "not-hex-sha"] {
        let Told { code, .. } = lab.run(&["start", bad]);
        assert_ne!(code, 0, "bad sha {bad:?} must fail");
        assert!(
            lab.calls().is_empty(),
            "bad sha {bad:?} started sessions: {:?}",
            lab.calls()
        );
    }
}
