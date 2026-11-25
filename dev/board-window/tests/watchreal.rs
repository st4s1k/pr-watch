// The watchdog's real world (src/watchdog/world.rs) on a temp tools folder: the lanes' marks land in the files the devboard
// reads (named by the lane ids once state/.lane-ids is there), the lanes it saw running in state/.watchdog-up, a file's time
// by a path with a star, the prw reads with the words they pass, and Manual checks from the app's settings. The tmux, the
// processes and the panes are made up; HOME is the temp folder and `prw` is a made-up script or not on the PATH, so nothing
// of this Mac's is read, and no session and no tmux session starts. The prw reads and Manual checks were tests of
// runner/ts/tests/flowworld.test.mjs.
use prw_dev::control::Tmux;
use prw_dev::watchdog::watch::Watch;
use prw_dev::watchdog::world::Real;
use prw_dev::watchdog::WatchWorld;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A tmux where every session runs; what was started or killed in it
struct AllUp(Rc<RefCell<Vec<String>>>);

impl Tmux for AllUp {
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
    std::env::set_var("HOME", &dir); // each test is a process of its own (nextest)
    std::env::set_var("PATH", "/usr/bin:/bin");
    fs::write(state.join(".lane-ids"), "").unwrap();
    fs::write(
        state.join("sessions.json"),
        r#"{"refactor":{"builders":2}}"#,
    )
    .unwrap(); // builder 2 is a lane of its own
    fs::write(
        state.join("holds.json"),
        r#"{"paused": {"all": "2026-11-12T10:00:00"}}"#,
    )
    .unwrap(); // the top Pause: no health check runs
    let log = [
        "2026-11-12 10:00 start: A feature.",
        "2026-11-12 10:01 tests v1.2.3: the full suite, beside the builds",
        "2026-11-12 10:20 tests v1.2.3: passed",
        "2026-11-12 10:21 [refactor 2] start: A cut.",
    ];
    fs::write(state.join("queue.log"), log.join("\n") + "\n").unwrap();
    let calls = Rc::new(RefCell::new(vec![]));
    let mut w = Real::with(&tools, Box::new(AllUp(calls.clone())));
    (w.ps, w.panes) = (Vec::new, Vec::new);
    Watch::first_marks(&mut w);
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
    assert!(!Watch::look_once(&mut w), "nothing is wrong");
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

/// A world on a temp folder that is HOME too, with no program of this Mac's on the PATH but git's
fn at_home(name: &str) -> (PathBuf, Real) {
    let dir = temp(name);
    fs::create_dir_all(dir.join("dev/state")).unwrap();
    std::env::set_var("HOME", &dir); // each test is a process of its own (nextest)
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
    let (dir, mut w) = at_home("prw");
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
    let (dir, mut w) = at_home("manual");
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
    fs::write(dir.join("dev/state"), "no folder").unwrap(); // state is a file: nothing can be written under it
    let mut w = Real::with(&dir.join("dev"), Box::new(AllUp(Rc::default())));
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
