use std::time::Duration;

use prw_core::spans::Spans;
use prw_core::started::Started;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use prw_window::effort::Effort;
use prw_window::frames::{Frames, Step};

fn unknown() -> Effort {
    Effort {
        own: None,
        load: 0.0,
        busy: false,
    }
}

#[test]
fn a_slow_frame_writes_one_line() {
    let dir = fresh_dir("prw-frames");
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Frames::after(
            Duration::from_millis(15),
            Duration::ZERO,
            None,
            None,
            unknown,
        );
        Frames::after(
            Duration::from_millis(3),
            Duration::from_millis(20),
            None,
            None,
            unknown,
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
    let dir = fresh_dir("prw-frames-gap");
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
    let dir = fresh_dir("prw-frames-step");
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
    let dir = fresh_dir("prw-frames-version");
    Started::keep(first_then_second);
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Started::keep(first_then_second);
        Frames::after(
            Duration::from_millis(3),
            Duration::from_millis(20),
            None,
            None,
            unknown,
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
    let dir = fresh_dir(&format!("prw-frames-pane-{logic}-{ui}"));
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Frames::after(
            Duration::from_millis(logic),
            Duration::from_millis(ui),
            slowest,
            pane,
            unknown,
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

fn worked(ui: u64, own: Option<u64>) -> serde_json::Map<String, serde_json::Value> {
    let dir = fresh_dir(&format!("prw-frames-effort-{ui}-{own:?}"));
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        Frames::after(
            Duration::ZERO,
            Duration::from_millis(ui),
            None,
            None,
            || Effort {
                own: own.map(Duration::from_millis),
                load: 37.7,
                busy: true,
            },
        );
    });
    lines[0].clone()
}

#[test]
fn an_over_budget_frame_carries_its_own_time_and_the_load() {
    let line = worked(140, Some(9));
    assert_eq!(line["own_ms"], 9.0, "{line:?}");
    assert_eq!(line["load"], 37.7, "{line:?}");
    assert_eq!(line["busy"], true, "{line:?}");
}

#[test]
fn a_frame_within_budget_carries_no_own_time_and_no_load() {
    let line = worked(23, Some(9));
    for field in ["own_ms", "load", "busy"] {
        assert!(!line.contains_key(field), "{field}: {line:?}");
    }
}

#[test]
fn a_frame_whose_own_time_is_unknown_leaves_it_out() {
    let line = worked(140, None);
    assert!(!line.contains_key("own_ms"), "{line:?}");
    assert_eq!(line["load"], 37.7, "{line:?}");
    assert_eq!(line["busy"], true, "{line:?}");
}

#[cfg(unix)]
#[test]
fn a_frame_that_only_waits_has_little_time_of_its_own() {
    let dir = fresh_dir("prw-frames-own");
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        let mut frames = Frames::default();
        frames.begin();
        frames.pause();
        frames.resume();
        std::thread::sleep(Duration::from_millis(120));
        frames.end();
    });
    let own = lines[0]["own_ms"].as_f64().expect("the own time is known");
    println!("own_ms {own}");
    assert!(own < 100.0, "a sleeping thread uses no processor: {own}");
}

#[test]
fn a_computer_above_its_core_count_is_busy_for_a_frame() {
    assert!(Effort::at(Some(Duration::from_millis(16)), 12.4, 10).busy);
    assert!(!Effort::at(Some(Duration::from_millis(16)), 10.0, 10).busy);
    assert!(!Effort::at(Some(Duration::from_millis(16)), 4.0, 10).busy);
}

#[test]
fn a_frame_with_an_injected_clock_measures_only_that_clock() {
    let dir = fresh_dir("prw-frames-clock");
    let now = std::sync::Arc::new(std::sync::Mutex::new(Duration::ZERO));
    let read = std::sync::Arc::clone(&now);
    let mut frames = Frames::with_clock(move || *read.lock().unwrap());
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || {
        frames.begin();
        frames.pause();
        frames.resume();
        *now.lock().unwrap() += Duration::from_millis(120);
        frames.step("tray_icon");
        frames.step("draw_frame");
        frames.end();
    });
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["step"], "tray_icon", "{lines:?}");
    assert_eq!(lines[0]["step_ms"], 120.0, "{lines:?}");
    assert_eq!(lines[0]["ms"], 120.0, "{lines:?}");
}
