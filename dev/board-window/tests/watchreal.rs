use prw_dev::control::SessionHost;
use prw_dev::error::Error;
use prw_dev::watchdog::autoscale::{LaneInfo, PRIORITY_LANES};
use prw_dev::watchdog::daily::OPTIMIZER_TRIED;
use prw_dev::watchdog::dark::DARK_FILE;
use prw_dev::watchdog::flowlook;
use prw_dev::watchdog::health::Health as _;
use prw_dev::watchdog::pressure::{self, PressureWorld};
use prw_dev::watchdog::sleep::SLEEP_FILE;
use prw_dev::watchdog::state::WatchState as _;
use prw_dev::watchdog::watch::Watch;
use prw_dev::watchdog::world::Real;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

struct AllUp(Rc<RefCell<Vec<String>>>);

impl SessionHost for AllUp {
    fn has(&self, _name: &str) -> bool {
        true
    }
    fn start(&self, name: &str, _command: &str) {
        self.0.borrow_mut().push(format!("start {name}"));
    }
    fn kill(&self, name: &str) {
        self.0.borrow_mut().push(format!("kill {name}"));
    }
    fn list(&self) -> Vec<String> {
        [
            "queue",
            "bugs",
            "testfix",
            "tools-runner",
            "refactor",
            "refactor-2",
        ]
        .iter()
        .map(|n| format!("pr-watch-{n}"))
        .collect()
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("watchreal-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn json(path: &Path) -> Value {
    serde_json::from_str(
        &fs::read_to_string(path).unwrap_or_else(|why| panic!("{}: {why}", path.display())),
    )
    .unwrap()
}

#[test]
fn the_marks_land_in_the_lanes_files_by_their_ids_and_the_lanes_seen_running_in_watchdog_up() {
    let dir = temp("marks");
    let (tools, state) = (dir.join("dev"), dir.join("dev/state"));
    fs::create_dir_all(&state).unwrap();
    std::env::set_var("HOME", &dir);
    std::env::set_var("PATH", "/usr/bin:/bin");
    fs::write(state.join(".lane-ids"), "").unwrap();
    fs::write(state.join("sessions.json"), r#"{"refactor":{"workers":2}}"#).unwrap();
    fs::write(
        state.join("holds.json"),
        r#"{"paused": {"all": "2026-11-12T10:00:00"}}"#,
    )
    .unwrap();
    let log = [
        "2026-11-12 10:00 start: A feature.",
        "2026-11-12 10:01 tests v1.2.3: the full suite, beside the builds",
        "2026-11-12 10:20 tests v1.2.3: passed",
        "2026-11-12 10:21 [refactor 2] start: A cut.",
    ];
    fs::write(state.join("queue.log"), log.join("\n") + "\n").unwrap();
    let calls = Rc::new(RefCell::new(vec![]));
    let mut w = Real::with(&tools, Box::new(AllUp(Rc::clone(&calls))));
    (w.ps, w.panes) = (Vec::new, Vec::new);
    let calm = Load {
        count: Cell::new(0),
        workers: vec![],
    };
    Watch::new(&w, &w, &w, &w, &w, &calm).first_marks();
    assert_eq!(
        json(&state.join("lane-app.json"))["seen"],
        "2026-11-12 10:00 start: A feature.\n"
    );
    assert_eq!(
        json(&state.join("lane-suite.json"))["seen"],
        "2026-11-12 10:20 tests v1.2.3: passed\n"
    );
    assert_eq!(
        json(&state.join("lane-refactor2.json"))["seen"],
        "2026-11-12 10:21 start: A cut.\n",
        "its tag taken off"
    );
    assert_eq!(
        json(&state.join("lane-bugs.json"))["seen"],
        "0\n",
        "a lane with no line yet"
    );
    assert!(
        !Watch::new(&w, &w, &w, &w, &w, &calm).look_once(),
        "nothing is wrong"
    );
    assert_eq!(
        fs::read_to_string(state.join(".watchdog-up")).unwrap(),
        "pr-watch-tests\npr-watch-errors\npr-watch-health\n",
        "the runners wait for Resume"
    );
    assert!(calls.borrow().is_empty(), "nothing started, nothing killed");
    assert_eq!(
        fs::read_to_string(state.join("queue.log"))
            .unwrap()
            .lines()
            .count(),
        log.len(),
        "and nothing said"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_files_time_by_a_path_with_a_star_is_the_newest_file_that_fits() {
    let dir = temp("star");
    fs::write(dir.join("suite-a.log"), "x").unwrap();
    fs::write(dir.join("other.log"), "x").unwrap();
    let own = Real::file_mtime(&dir.join("suite-a.log").display().to_string());
    assert!(own.is_some_and(|ms| ms > 1_700_000_000_000));
    assert_eq!(
        Real::file_mtime(&dir.join("suite-*.log").display().to_string()),
        own
    );
    assert_eq!(
        Real::file_mtime(&dir.join("none-*.log").display().to_string()),
        None
    );
    assert_eq!(
        Real::file_mtime(&dir.join("no-such.log").display().to_string()),
        None
    );
    let _ = fs::remove_dir_all(&dir);
}

fn at_home(name: &str) -> (PathBuf, Real) {
    let dir = temp(name);
    fs::create_dir_all(dir.join("dev/state")).unwrap();
    std::env::set_var("HOME", &dir);
    std::env::set_var("PATH", "/usr/bin:/bin");
    let w = Real::with(&dir.join("dev"), Box::new(AllUp(Rc::default())));
    (dir, w)
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/bash\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn the_prw_reads_pass_their_words_and_give_their_json_and_a_failing_prw_is_a_reason() {
    let (dir, w) = at_home("prw");
    assert_eq!(
        w.tables().map_err(|e| e.to_string()),
        Err("prw is not found".to_string())
    );
    let prw = dir.join(".local/bin/prw");
    script(
        &prw,
        &format!(
            "echo \"$@\" >> \"{}/prw.args\"\necho '{{\"version\":1,\"tables\":[]}}'",
            dir.display()
        ),
    );
    assert_eq!(
        w.tables().map_err(|e| e.to_string()),
        Ok(json!({"version": 1, "tables": []}))
    );
    assert_eq!(
        w.moves("2026-11-02").map_err(|e| e.to_string()),
        Ok(json!({"version": 1, "tables": []}))
    );
    assert_eq!(
        fs::read_to_string(dir.join("prw.args")).unwrap(),
        "tables --json\nstate moves --since 2026-11-02 --json\n"
    );
    script(&prw, "echo oops >&2; exit 2");
    assert_eq!(
        w.tables().map_err(|e| e.to_string()),
        Err("prw tables --json failed (exit 2): oops".to_string())
    );
    script(&prw, "echo '{\"version\":2}'");
    assert_eq!(
        w.moves("2026-11-02").map_err(|e| e.to_string()),
        Err(
            "prw state moves --since 2026-11-02 --json is version 2, the dev tools read 1"
                .to_string()
        )
    );
    assert!(
        !w.yields(),
        "a read of the Mac's waits that fails holds nothing"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn checks_are_manual_when_the_apps_settings_say_check_interval_0() {
    let (dir, w) = at_home("manual");
    let app = dir.join("Library/Application Support/PR Watch");
    fs::create_dir_all(&app).unwrap();
    assert!(!w.manual_checks(), "no settings");
    for (config, manual) in [
        (r#"{"check_interval": 0}"#, true),
        (r#"{"check_interval": 60}"#, false),
        ("{}", false),
        ("not json", false),
    ] {
        fs::write(app.join("config.json"), config).unwrap();
        assert_eq!(w.manual_checks(), manual, "{config}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_mark_or_a_state_file_that_cannot_be_kept_ends_the_look_before_any_doctor() {
    let dir = temp("unkept");
    fs::create_dir_all(dir.join("dev")).unwrap();
    fs::write(dir.join("dev/state"), "no folder").unwrap();
    let w = Real::with(&dir.join("dev"), Box::new(AllUp(Rc::default())));
    let failed = |run: &mut dyn FnMut()| {
        catch_unwind(AssertUnwindSafe(run))
            .err()
            .map(|panic| panic.downcast_ref::<String>().cloned().unwrap_or_default())
    };
    let tries = failed(&mut || w.set_lane_mark("bugs", "tries", "1800000000"))
        .expect("a look that goes on would send a doctor a minute");
    assert!(
        tries.starts_with("the tries mark of bugs was not kept: "),
        "{tries}"
    );
    let stuck = failed(&mut || w.write(".watchdog-stuck", "bugs Check 102 abc\n"))
        .expect("a look that goes on forgets what it did");
    assert!(
        stuck.starts_with("state/.watchdog-stuck was not written: "),
        "{stuck}"
    );
    let _ = fs::remove_dir_all(&dir);
}

struct Load {
    count: Cell<u32>,
    workers: Vec<(LaneInfo, u32)>,
}

impl PressureWorld for Load {
    fn count(&self) -> Option<(u32, u32)> {
        Some((self.count.get(), 100))
    }
    fn top(&self) -> String {
        String::new()
    }
    fn workers(&self) -> Vec<(LaneInfo, u32)> {
        self.workers.clone()
    }
    fn set_workers(&self, _lane: LaneInfo, _workers: u32) -> Result<(), Error> {
        Ok(())
    }
    fn sweep(&self) {}
}

fn second_name(file: &Path) -> PathBuf {
    let old = file.with_file_name("second-name");
    fs::hard_link(file, &old).unwrap();
    old
}

fn high_then_calm(name: &str, file: &str) -> (PathBuf, String, String) {
    let (dir, w) = at_home(name);
    let load = Load {
        count: Cell::new(65),
        workers: vec![(PRIORITY_LANES[0], 3)],
    };
    pressure::tick(&w, &load);
    let old = second_name(&dir.join("dev/state").join(file));
    load.count.set(10);
    pressure::tick(&w, &load);
    let texts = (
        fs::read_to_string(&old).unwrap(),
        fs::read_to_string(dir.join("dev/state").join(file)).unwrap(),
    );
    (dir, texts.0, texts.1)
}

#[test]
fn the_pressure_level_is_replaced_whole_and_an_emptied_level_still_reads_calm() {
    let (dir, old, now) = high_then_calm("level-whole", ".process-high");
    beat(&dir.join("dev/state"), 0);
    let calm = !pressure::held_in(&dir.join("dev/state"));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        (old.as_str(), now.as_str()),
        ("high", ""),
        "a reader that opened the file while the load was high keeps reading high"
    );
    assert!(calm, "the emptied level reads calm");
}

fn beat(state: &Path, minutes_ago: u64) {
    let up = state.join(".watchdog-up");
    fs::write(&up, "").unwrap();
    let at = std::time::SystemTime::now() - std::time::Duration::from_secs(minutes_ago * 60);
    fs::File::open(&up).unwrap().set_modified(at).unwrap();
}

fn crowded_with_heartbeat(name: &str, mark: &str, age: Option<u64>) -> bool {
    let dir = temp(name);
    fs::write(dir.join(".process-high"), mark).unwrap();
    if let Some(minutes_ago) = age {
        beat(&dir, minutes_ago);
    }
    let held = pressure::held_in(&dir);
    let _ = fs::remove_dir_all(&dir);
    held
}

#[test]
fn a_high_mark_whose_watchdog_made_no_look_in_10_min_holds_nothing() {
    assert!(!crowded_with_heartbeat("stale-high", "high", Some(11)));
}

#[test]
fn a_severe_mark_with_no_watchdog_heartbeat_holds_nothing() {
    assert!(!crowded_with_heartbeat("no-heartbeat", "severe", None));
}

#[test]
fn a_high_mark_whose_watchdog_looked_a_minute_ago_holds() {
    assert!(crowded_with_heartbeat("fresh-high", "high", Some(1)));
}

#[test]
fn a_calm_mark_with_a_fresh_heartbeat_holds_nothing() {
    assert!(!crowded_with_heartbeat("fresh-calm", "", Some(0)));
}

#[test]
fn the_pressure_kept_workers_are_replaced_whole() {
    let (dir, old, now) = high_then_calm("kept-whole", ".process-workers");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(old, format!("{}=3\n", PRIORITY_LANES[0].id));
    assert_eq!(now, "");
}

fn written_twice(name: &str, file: &str, first: &str, second: &str) -> (String, String) {
    let (dir, w) = at_home(name);
    w.write(file, first);
    let old = second_name(&dir.join("dev/state").join(file));
    w.write(file, second);
    let texts = (
        fs::read_to_string(&old).unwrap(),
        fs::read_to_string(dir.join("dev/state").join(file)).unwrap(),
    );
    let _ = fs::remove_dir_all(&dir);
    texts
}

#[test]
fn a_watchdog_time_mark_is_replaced_whole() {
    assert_eq!(
        written_twice(
            "mark-whole",
            OPTIMIZER_TRIED,
            "1800000000\n",
            "1800000600\n"
        ),
        ("1800000000\n".to_string(), "1800000600\n".to_string())
    );
}

#[test]
fn the_watchdog_list_of_running_lanes_is_replaced_whole() {
    assert_eq!(
        written_twice(
            "up-whole",
            ".watchdog-up",
            "pr-watch-tests\npr-watch-errors\n",
            "pr-watch-tests\n"
        ),
        (
            "pr-watch-tests\npr-watch-errors\n".to_string(),
            "pr-watch-tests\n".to_string()
        )
    );
}

#[test]
fn a_watchdog_look_is_replaced_whole() {
    let first = "{\n \"at\": 1800000000,\n \"failed\": \"\",\n \"signals\": []\n}\n";
    let second =
        "{\n \"at\": 1800000600,\n \"failed\": \"prw tables timed out\",\n \"signals\": []\n}\n";
    assert_eq!(
        written_twice("look-whole", flowlook::FILE, first, second),
        (first.to_string(), second.to_string())
    );
}

#[test]
fn the_watchdog_notes_of_the_macs_sleep_and_dark_are_replaced_whole() {
    for file in [SLEEP_FILE, DARK_FILE] {
        assert_eq!(
            written_twice(
                &format!("mac-whole{file}"),
                file,
                "1800000000 60 0\n",
                "1800000600 120 300\n"
            ),
            (
                "1800000000 60 0\n".to_string(),
                "1800000600 120 300\n".to_string()
            ),
            "{file}"
        );
    }
}
