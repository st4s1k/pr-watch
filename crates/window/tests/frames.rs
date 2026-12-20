use std::time::Duration;

use prw_core::spans::Spans;
use prw_core::started::Started;
use prw_types::statedir::StateDir;
use prw_window::frames::{Frames, Step};

#[test]
fn a_slow_frame_writes_one_line() {
    let dir = std::env::temp_dir().join(format!("prw-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Frames::after(Duration::from_millis(15), Duration::ZERO, None, None);
        Frames::after(
            Duration::from_millis(3),
            Duration::from_millis(20),
            None,
            None,
        );
    });
    assert_eq!(lines.len(), 1, "only the frame of 16 ms or more is written");
    assert_eq!(lines[0]["span"], "window.frame");
    assert_eq!(lines[0]["ms"], 23.0);
    assert_eq!(lines[0]["logic_ms"], 3.0);
    assert_eq!(lines[0]["ui_ms"], 20.0);
}

#[test]
fn the_wait_between_logic_and_drawing_is_not_a_slow_frame() {
    let dir = std::env::temp_dir().join(format!("prw-frames-gap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        let mut frames = Frames::default();
        frames.begin();
        frames.pause();
        std::thread::sleep(Duration::from_millis(40));
        frames.resume();
        frames.end();
    });
    assert!(lines.is_empty(), "the wait is not work: {lines:?}");
}

#[test]
fn a_slow_step_inside_a_slow_frame_is_named_with_its_time() {
    let dir = std::env::temp_dir().join(format!("prw-frames-step-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        let mut frames = Frames::default();
        frames.begin();
        frames.step("menu");
        frames.pause();
        frames.resume();
        std::thread::sleep(Duration::from_millis(120));
        frames.step("poll_errors");
        frames.step("bars");
        frames.end();
    });
    assert_eq!(lines[0]["step"], "poll_errors", "{lines:?}");
    assert!(lines[0]["step_ms"].as_f64() >= Some(120.0), "{lines:?}");
    assert!(lines[0]["ui_ms"].as_f64() >= Some(120.0), "{lines:?}");
    assert!(lines[0]["logic_ms"].as_f64() < Some(100.0), "{lines:?}");
}

fn first_then_second() -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static READS: AtomicUsize = AtomicUsize::new(0);
    if READS.fetch_add(1, Ordering::SeqCst) == 0 {
        "v1.442.1".into()
    } else {
        "v1.442.2".into()
    }
}

#[test]
fn a_slow_frame_carries_the_version_that_was_running_at_the_start() {
    let dir = std::env::temp_dir().join(format!("prw-frames-version-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Started::keep(first_then_second);
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Started::keep(first_then_second);
        Frames::after(
            Duration::from_millis(3),
            Duration::from_millis(20),
            None,
            None,
        );
    });
    assert_eq!(lines[0]["v"], "v1.442.1", "{lines:?}");
}

fn step(name: &'static str, ms: u64) -> Step {
    Step {
        name,
        took: Duration::from_millis(ms),
    }
}

fn written(
    logic: u64,
    ui: u64,
    slowest: Option<Step>,
    pane: Option<Step>,
) -> serde_json::Map<String, serde_json::Value> {
    let dir = std::env::temp_dir().join(format!(
        "prw-frames-pane-{}-{logic}-{ui}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Frames::after(
            Duration::from_millis(logic),
            Duration::from_millis(ui),
            slowest,
            pane,
        );
    });
    lines[0].clone()
}

#[test]
fn an_over_budget_frame_slow_in_draw_frame_names_its_slowest_pane() {
    let line = written(
        10,
        100,
        Some(step("draw_frame", 78)),
        Some(step("Sessions", 70)),
    );
    assert_eq!(line["pane"], "Sessions", "{line:?}");
    assert_eq!(line["pane_ms"], 70.0, "{line:?}");
}

#[test]
fn a_frame_slow_in_another_step_names_no_pane() {
    let line = written(
        10,
        100,
        Some(step("poll_errors", 78)),
        Some(step("Sessions", 70)),
    );
    assert!(
        line.get("pane").is_none_or(serde_json::Value::is_null),
        "{line:?}"
    );
}

#[test]
fn a_frame_within_budget_names_no_pane() {
    let line = written(
        3,
        20,
        Some(step("draw_frame", 18)),
        Some(step("Sessions", 17)),
    );
    assert!(
        line.get("pane").is_none_or(serde_json::Value::is_null),
        "{line:?}"
    );
}
