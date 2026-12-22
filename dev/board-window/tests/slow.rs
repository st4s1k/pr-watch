mod unit;

use crate::common;
use common::World;
use prw_dev::live::{self, Reading};
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::{Kept, MomentEnv};
use prw_dev::slow::{self, Calls};
use prw_dev::Error;
use prw_dev::{Runner, Shell};
use serde_json::json;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

fn counting() -> impl Fn(&Path, &mut Kept) -> Reading + Send + 'static {
    let runs = AtomicI64::new(0);
    move |_, _| {
        Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot {
            now: (runs.fetch_add(1, Ordering::SeqCst) + 1).to_string(),
            ..prw_dev::snapshot::Snapshot::empty()
        }))
    }
}

const WAIT: &str = "while [ ! -e release ] && [ -e state ]; do sleep 0.1; done";

fn sh(script: &str) -> Vec<String> {
    ["sh", "-c", script].map(String::from).to_vec()
}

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
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("touch serieds"),
        list_dir: w.path().to_path_buf(),
        catalog: |_| Err(Error::Failed("no agy in a test".into())),
    };
    fs::write(
        w.path().join("ps.txt"),
        "    1     0 20-00:00:00 /sbin/launchd\n",
    )
    .unwrap();
    fs::write(w.path().join("panes.txt"), "").unwrap();
    let home = w.path().join("home");
    let env = MomentEnv {
        claude: home.join(".claude"),
        config: home.clone(),
        home,
        ps: Some(w.path().join("ps.txt")),
        panes: Some(w.path().join("panes.txt")),
        now: None,
    };
    let live = live::start_with(w.path(), None, move |t, k| live::read_from(t, k, &env));
    let _slow = slow::start_polling(w.path(), calls, live.wake.clone());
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
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh("printf '{\"Ok\":1}\\n'"),
        series: sh("echo '{\"s\":1}'"),
        list_dir: w.path().to_path_buf(),
        catalog: |_| Err(Error::Failed("no agy in a test".into())),
    };
    let live = live::start_with(w.path(), None, counting());
    let _slow = slow::start_polling(w.path(), calls, live.wake.clone());
    let state = w.path().join("state");
    let kept = |name: &str| fs::read_to_string(state.join(name)).unwrap_or_default();
    assert!(until(3, || kept(".progress-usage") == "{\"Ok\":1}"
        && kept(".progress-series") == "{\"s\":1}"));
    let end = Instant::now() + Duration::from_secs(6);
    let mut most = 0;
    while most < 2 && Instant::now() < end {
        if let Ok(r) = live.rx.recv_timeout(Duration::from_millis(200)) {
            most = most.max(r.unwrap().now.parse().unwrap());
        }
    }
    assert!(
        most >= 2,
        "the read was not woken by the usage call, n = {most}"
    );
    assert!(
        !w.path().join("fetched").exists(),
        "fetch finished before usage woke the read"
    );
    fs::write(w.path().join("release"), "").unwrap();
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
        list_dir: w.path().to_path_buf(),
        catalog: |_| Err(Error::Failed("no agy in a test".into())),
    };
    let (wake, _woken) = std::sync::mpsc::sync_channel(1);
    let _slow = slow::start_polling(w.path(), calls, wake);
    assert!(until(3, || lines(&w, "ran") == 1), "the first run");
    std::thread::sleep(Duration::from_millis(300));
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
    let calls = Calls {
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("true"),
        list_dir: w.path().to_path_buf(),
        catalog: |_| Ok(AgyCatalog::fallback("")),
    };
    let state = w.path().join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    let kept = || fs::read_to_string(state.join("agy-models.json")).ok();
    let now = || jiff::Timestamp::now().as_second();
    assert!(agy::stale(&state, now()), "no list is kept yet");
    let (wake, woken) = std::sync::mpsc::sync_channel(4);
    let _slow = slow::start_polling(w.path(), calls, wake);
    assert!(until(5, || kept().is_some()), "the list was not kept");
    let list = agy::cached(kept().as_deref());
    assert_eq!(
        (list.names().len(), list.why_fallback),
        (4, None),
        "a read that worked is agy's list"
    );
    assert!(!agy::stale(&state, now()));
    assert!(
        woken.recv_timeout(Duration::from_secs(5)).is_ok(),
        "the read was not woken"
    );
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
fn with_the_switch_off_a_stale_list_is_not_read() {
    let w = World::new("slow-list-off");
    let calls = Calls {
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("true"),
        list_dir: w.path().to_path_buf(),
        catalog: |_| Ok(AgyCatalog::fallback("")),
    };
    let state = w.path().join("state");
    let kept = || fs::read_to_string(state.join("agy-models.json")).ok();
    let (wake, woken) = std::sync::mpsc::sync_channel(4);
    let _slow = slow::start_polling(w.path(), calls, wake);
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
fn a_stale_list_is_not_read_while_every_antigravity_source_is_off() {
    let w = World::new("slow-list-store-off");
    let calls = Calls {
        fetch: sh(&format!("{WAIT}; touch fetched")),
        usage: sh(&format!("{WAIT}; touch used")),
        series: sh("true"),
        list_dir: w.path().to_path_buf(),
        catalog: |_| Ok(AgyCatalog::fallback("")),
    };
    let state = w.path().join("state");
    fs::write(state.join("antigravity.on"), "x").unwrap();
    fs::write(
        state.join("sources-on.json"),
        json!({
            "subscription": true,
            "api": true,
            "antigravity-claude-subscription": false,
            "antigravity-gemini-subscription": false,
            "antigravity-claude-api": false,
            "antigravity-gemini-api": false,
        })
        .to_string(),
    )
    .unwrap();
    let kept = || fs::read_to_string(state.join("agy-models.json")).ok();
    let (wake, woken) = std::sync::mpsc::sync_channel(4);
    let _slow = slow::start_polling(w.path(), calls, wake);
    assert!(!until(2, || kept().is_some()), "every source is off");
    fs::write(w.path().join("release"), "").unwrap();
    assert!(woken.recv_timeout(Duration::from_secs(10)).is_ok());
    assert!(until(10, || ["fetched", "used"]
        .iter()
        .all(|m| w.path().join(m).exists())));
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
