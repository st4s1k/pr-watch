// The slow calls (slow.rs) never hold the read: stand-in calls in a temp folder sleep or print, and the window's read
// goes on. The usage call's second line and the series are kept in state/ for the read, each run wakes the read, and a
// change of gate.json runs the usage call again. No real git, no real run-queue.sh and no window.
mod common;
use board_window::live;
use board_window::slow::{self, Calls};
use common::World;
use std::fs;
use std::time::{Duration, Instant};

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
fn a_read_never_waits_on_fetch_or_usage() {
    let w = World::new("slow-wait");
    let calls = Calls {
        fetch: sh("sleep 10; touch fetched"),
        usage: sh("sleep 10; touch used"),
        series: sh("touch serieds"), // runs after the usage call
        newer: |_| false,
    };
    let live = live::start(w.path(), None);
    let _slow = slow::start(w.path(), calls, live.wake.clone(), Default::default());
    let started = Instant::now();
    live.rx.recv_timeout(Duration::from_secs(2)).expect("the first read within 2 s").unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    std::thread::sleep(Duration::from_millis(2200));
    w.touch("x");
    live.rx.recv_timeout(Duration::from_secs(2)).expect("a second read within 2 s").unwrap();
    // no sleep is left behind for the check's left-behind test
    let markers = ["fetched", "used", "serieds"];
    assert!(until(12, || markers.iter().all(|m| w.path().join(m).exists())));
}

#[test]
fn usage_s_second_line_is_kept_and_wakes_the_read() {
    let w = World::new("slow-keep");
    let calls = Calls {
        fetch: sh("sleep 4; touch fetched"), // slow, so only the usage call can wake the read in 3 s
        usage: sh("printf 'head\\nline two\\n'"),
        series: sh("echo '{\"s\":1}'"),
        newer: |_| false,
    };
    let live = live::start(w.path(), None);
    let _slow = slow::start(w.path(), calls, live.wake.clone(), Default::default());
    let state = w.path().join("state");
    let kept = |name: &str| fs::read_to_string(state.join(name)).unwrap_or_default();
    assert!(until(3, || kept(".progress-usage") == "line two" && kept(".progress-series") == "{\"s\":1}"));
    let end = Instant::now() + Duration::from_secs(3);
    let mut most = 0;
    while most < 2 && Instant::now() < end {
        if let Ok(r) = live.rx.recv_timeout(Duration::from_millis(200)) {
            most = most.max(r.unwrap()["n"].as_i64().unwrap());
        }
    }
    assert!(most >= 2, "the read was not woken by the usage call, n = {most}");
    assert!(until(6, || w.path().join("fetched").exists()), "no sleep is left behind");
}

#[test]
fn a_gate_change_runs_usage_again() {
    let w = World::new("slow-gate");
    let calls = Calls {
        fetch: sh("true"),
        usage: sh("echo x >> ran; printf 'a\\nb\\n'"),
        series: sh("true"),
        newer: |_| false,
    };
    let (wake, _woken) = std::sync::mpsc::channel();
    let _slow = slow::start(w.path(), calls, wake, Default::default());
    assert!(until(3, || lines(&w, "ran") == 1), "the first run");
    std::thread::sleep(Duration::from_millis(300)); // the watcher is up
    w.touch("gate.json");
    assert!(until(2, || lines(&w, "ran") == 2), "a second run within 1.5 s of the change");
}
