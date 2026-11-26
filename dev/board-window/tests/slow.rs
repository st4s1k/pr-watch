// The slow calls (slow.rs) never hold the read or a button: stand-in calls in a temp folder sleep or print, and the window's
// read goes on and a press (run.rs) runs at once. The usage call's figures and the series are kept in state/ for the read, each run wakes the read, and a
// change of gate.json runs the usage call again. No real git, no real command and no window.
mod common;
use common::World;
use prw_dev::live::{self, Reading};
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::Kept;
use prw_dev::slow::{self, Calls};
use prw_dev::Error;
use prw_dev::{Runner, Shell};
use serde_json::json;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

/// A read that counts its runs
fn counting() -> impl Fn(&Path, &mut Kept) -> Reading + Send + 'static {
    let runs = AtomicI64::new(0);
    move |_, _| Ok(json!({"n": runs.fetch_add(1, Ordering::SeqCst) + 1}))
}

/// Waits until the test writes `release`, or its folder is gone (a test that failed before the release leaves no loop behind)
const WAIT: &str = "while [ ! -e release ] && [ -e state ]; do sleep 0.1; done";

fn sh(script: &str) -> Vec<String> {
    ["sh", "-c", script].map(String::from).to_vec()
}

/// Waits until `ok` says so, at most `secs` seconds
fn until(secs: u64, ok: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while !ok() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    ok()
}

fn lines(w: &World, name: &str) -> usize {
    fs::read_to_string(w.path().join(name)).map_or(0, |s| s.lines().count())
}

#[test]
fn ten_second_stand_ins_hold_nothing() {
    let w = World::new("slow-wait");
    let calls = Calls {
        // the calls sleep until the test lets them go, not a guessed 10 s: a busy Mac may take longer than that to get here
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("touch serieds"), // runs after the usage call
        quota_dir: w.path().to_path_buf(),
        catalog: |_| Err(Error::Failed("no agy in a test".into())),
        newer: |_| false,
    };
    fs::write(
        w.path().join("ps.txt"),
        "    1     0 20-00:00:00 /sbin/launchd\n",
    )
    .unwrap(); // this Mac's processes are not what is timed
    fs::write(w.path().join("panes.txt"), "").unwrap();
    std::env::set_var("PRW_PS", w.path().join("ps.txt"));
    std::env::set_var("PRW_PANES", w.path().join("panes.txt"));
    let live = live::start_with(w.path(), None, live::read);
    let _slow = slow::start_polling(w.path(), calls, live.wake.clone(), Default::default());
    live.rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the first reading while the calls sleep")
        .unwrap();
    std::thread::sleep(Duration::from_millis(350));
    w.touch("queue.log");
    fs::write(
        w.path().join("state/queue.log"),
        "2026-10-31 09:00 start: x\n",
    )
    .unwrap();
    live.rx
        .recv_timeout(Duration::from_secs(30))
        .expect("a second reading while the calls sleep")
        .unwrap();
    // a press runs at once, while both calls still sleep: they have not ended when its answer is in
    let said = Shell {
        tools: w.path().to_path_buf(),
    }
    .run(&["ping".to_string()])
    .expect("the press");
    assert!(said.contains("\"n\""), "{said}");
    assert!(
        !w.path().join("fetched").exists() && !w.path().join("used").exists(),
        "the press waited for a call"
    );
    // no sleep is left behind for the check's left-behind test
    fs::write(w.path().join("release"), "").unwrap();
    let markers = ["fetched", "used", "serieds"];
    assert!(until(60, || markers
        .iter()
        .all(|m| w.path().join(m).exists())));
}

#[test]
fn usage_figures_are_kept_whole_and_wake_the_read() {
    let w = World::new("slow-keep");
    let calls = Calls {
        fetch: sh("sleep 8; touch fetched"), // slow, so only the usage call can wake the read in 6 s
        usage: sh("printf '{\"Ok\":1}\\n'"),
        series: sh("echo '{\"s\":1}'"),
        quota_dir: w.path().to_path_buf(),
        catalog: |_| Err(Error::Failed("no agy in a test".into())),
        newer: |_| false,
    };
    let live = live::start_with(w.path(), None, counting());
    let _slow = slow::start_polling(w.path(), calls, live.wake.clone(), Default::default());
    let state = w.path().join("state");
    let kept = |name: &str| fs::read_to_string(state.join(name)).unwrap_or_default();
    assert!(until(3, || kept(".progress-usage") == "{\"Ok\":1}"
        && kept(".progress-series") == "{\"s\":1}"));
    let end = Instant::now() + Duration::from_secs(6);
    let mut most = 0;
    while most < 2 && Instant::now() < end {
        if let Ok(r) = live.rx.recv_timeout(Duration::from_millis(200)) {
            most = most.max(r.unwrap()["n"].as_i64().unwrap());
        }
    }
    assert!(
        most >= 2,
        "the read was not woken by the usage call, n = {most}"
    );
    assert!(
        until(10, || w.path().join("fetched").exists()),
        "no sleep is left behind"
    );
}

#[test]
fn a_gate_change_runs_usage_again() {
    let w = World::new("slow-gate");
    let calls = Calls {
        fetch: sh("true"),
        usage: sh("echo x >> ran; printf 'a\\nb\\n'"),
        series: sh("true"),
        quota_dir: w.path().to_path_buf(),
        catalog: |_| Err(Error::Failed("no agy in a test".into())),
        newer: |_| false,
    };
    let (wake, _woken) = std::sync::mpsc::channel();
    let _slow = slow::start_polling(w.path(), calls, wake, Default::default());
    assert!(until(3, || lines(&w, "ran") == 1), "the first run");
    std::thread::sleep(Duration::from_millis(300)); // the watcher is up
    w.touch("gate.json");
    assert!(
        until(2, || lines(&w, "ran") == 2),
        "a second run within 1.5 s of the change"
    );
}

#[test]
fn a_stale_list_is_read_and_kept() {
    use prw_dev::reader::agy;
    let w = World::new("slow-list");
    // the other calls wait until the test lets them go, so the only wake is the list's
    let calls = Calls {
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("true"),
        quota_dir: w.path().to_path_buf(),
        catalog: |_| Ok(AgyCatalog::fallback("")), // what a read of agy gave
        newer: |_| false,
    };
    let state = w.path().join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let kept = || fs::read_to_string(state.join("agy-models.json")).ok();
    let now = || jiff::Timestamp::now().as_second();
    assert!(agy::stale(&state, now()), "no list is kept yet");
    let (wake, woken) = std::sync::mpsc::channel();
    let _slow = slow::start_polling(w.path(), calls, wake, Default::default());
    assert!(until(5, || kept().is_some()), "the list was not kept");
    let list = agy::cached(kept().as_deref());
    assert_eq!(
        (list.names().len(), list.why_fallback),
        (2, None),
        "a read that worked is agy's list"
    );
    assert!(!agy::stale(&state, now()));
    assert!(
        woken.recv_timeout(Duration::from_secs(5)).is_ok(),
        "the read was not woken"
    );
    fs::write(w.path().join("release"), "").unwrap(); // no sleep is left behind: both end before the folder goes
    assert!(
        woken.recv_timeout(Duration::from_secs(10)).is_ok(),
        "the other calls did not end"
    );
    assert!(
        until(10, || ["fetched", "used"]
            .iter()
            .all(|m| w.path().join(m).exists())),
        "a call was left waiting"
    );
}

#[test]
fn with_the_switch_off_a_stale_list_is_not_read() {
    let w = World::new("slow-list-off");
    let calls = Calls {
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("true"),
        quota_dir: w.path().to_path_buf(),
        catalog: |_| Ok(AgyCatalog::fallback("")),
        newer: |_| false,
    };
    let state = w.path().join("state");
    let kept = || fs::read_to_string(state.join("agy-models.json")).ok();
    let (wake, woken) = std::sync::mpsc::channel();
    let _slow = slow::start_polling(w.path(), calls, wake, Default::default());
    assert!(!until(2, || kept().is_some()), "the switch is off");
    fs::write(w.path().join("release"), "").unwrap();
    assert!(
        woken.recv_timeout(Duration::from_secs(10)).is_ok(),
        "the other calls did not end"
    );
    assert!(
        until(10, || ["fetched", "used"]
            .iter()
            .all(|m| w.path().join(m).exists())),
        "a call was left waiting"
    );
}

#[test]
fn the_series_call_is_prw_dev() {
    let tools = Path::new("/x/tools");
    let calls = Calls::of(tools);
    for (call, last) in [(calls.series, "--series"), (calls.usage, "--figures")] {
        assert_eq!(call[0], "/x/tools/board-window/target/release/prw-dev");
        assert_eq!(
            call[1..],
            ["run", "usage", last],
            "the built program, not bash and run-queue.sh: no node starts each minute"
        );
        assert!(call
            .iter()
            .all(|word| word != "bash" && !word.ends_with("run-queue.sh")));
    }
}
