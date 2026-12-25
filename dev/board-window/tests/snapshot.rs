use crate::common;
use eframe::egui;
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::snapshot::Snapshot;
use prw_dev::{live, Board};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EXPECTED_LABELS: [&str; 547] = [
    "#",
    "#",
    "#",
    "#",
    "#",
    "5h",
    "About Fall back on usage gate",
    "Add a worker",
    "Add a worker",
    "Add a worker",
    "Add a worker",
    "Add a worker",
    "Ahead at most",
    "Ahead at most down",
    "Ahead at most up",
    "Antigravity Claude API",
    "Antigravity Claude subscription",
    "Antigravity Gemini API",
    "Antigravity Gemini subscription",
    "At first",
    "At first down",
    "At first up",
    "Auto-scale workers",
    "Auto-scale workers",
    "Billing",
    "Build",
    "Build usage source",
    "Claude API credit",
    "Claude subscription",
    "Clean up",
    "Clear done",
    "Commit",
    "Commit",
    "Commit",
    "Commit",
    "Commit",
    "Corner",
    "Day",
    "Discuss",
    "Discuss",
    "Discuss",
    "Discuss",
    "Discuss",
    "Dismiss",
    "Dismiss",
    "Done 6",
    "Done when the runners restart on the new build. Nothing to open.",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Effort",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Est.",
    "Fall back on usage gate",
    "Follow pace to reset",
    "How far ahead of the calendar's line the builds may go before they pause.",
    "How far under the pause point the builds must fall before they go on.",
    "How many times the calendar's pace the builds may go at first.",
    "How the curve turns where it meets the calendar: 0 is sharp, 10 is softest.",
    "Kind",
    "Kind",
    "Kind",
    "Kind",
    "Kind",
    "Level",
    "Lift the pause line until a lane is empty or a time, then slope back over 12 hours.",
    "Load meter",
    "Log",
    "Log",
    "Lower to go on",
    "Lower to go on down",
    "Lower to go on up",
    "Mark all seen",
    "Mark all seen",
    "Mark all seen",
    "Mark all seen",
    "Mark all seen",
    "Mark all seen",
    "Mirror Plan",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Model",
    "Move down",
    "Move down",
    "Move down",
    "Move down",
    "Move down",
    "Move down",
    "Move up",
    "Move up",
    "Move up",
    "Move up",
    "Move up",
    "Move up",
    "Name",
    "Name",
    "Name",
    "Name",
    "Name",
    "Name",
    "Name",
    "Name",
    "Name",
    "Name",
    "Pause",
    "Pause",
    "Pause",
    "Pause",
    "Pause",
    "Pause all",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause job",
    "Pause runner",
    "Pause runner",
    "Pause runner",
    "Pause runner",
    "Pause runner",
    "Plan step 1 source",
    "Plan step 2 source",
    "Plan step 3 source",
    "Plan step 4 source",
    "Plan step 5 source",
    "Plan step 6 source",
    "Priority",
    "Priority",
    "Priority",
    "Priority",
    "Priority",
    "Read again",
    "Remove a worker",
    "Remove a worker",
    "Remove a worker",
    "Remove a worker",
    "Remove a worker",
    "Remove step",
    "Remove step",
    "Remove step",
    "Remove step",
    "Remove step",
    "Remove step",
    "Resize #",
    "Resize #",
    "Resize #",
    "Resize #",
    "Resize #",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Effort",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Est.",
    "Resize Level",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Model",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Name",
    "Resize Priority",
    "Resize Priority",
    "Resize Priority",
    "Resize Priority",
    "Resize Priority",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Size",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Title",
    "Resize Used",
    "Resize Used",
    "Resize Used",
    "Resize Used",
    "Resize Used",
    "Resize Version",
    "Resize What happened",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Resize When",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Right-click: Park, Priority, Pause here",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Run now",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Session",
    "Size",
    "Size",
    "Size",
    "Size",
    "Size",
    "Size",
    "Size",
    "Size",
    "Size",
    "Size",
    "Sources use",
    "Spend now",
    "Spend now down",
    "Spend now up",
    "State",
    "Status",
    "Stop all",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Title",
    "Used",
    "Used",
    "Used",
    "Used",
    "Used",
    "Version",
    "Waits for",
    "Waits for",
    "Waits for",
    "Waits for",
    "Waits for",
    "Waits for room until 17:35",
    "Waits for room until 17:35",
    "Waits for room until 17:35",
    "Week",
    "Week 80.0 %",
    "What",
    "What happened",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "When",
    "bugs build effort",
    "bugs build model",
    "bugs plan effort",
    "bugs plan model",
    "builds may use",
    "by size build l effort",
    "by size build l model",
    "by size build m effort",
    "by size build m model",
    "by size build s effort",
    "by size build s model",
    "by size build xl effort",
    "by size build xl model",
    "by size plan l effort",
    "by size plan l model",
    "by size plan m effort",
    "by size plan m model",
    "by size plan s effort",
    "by size plan s model",
    "by size plan xl effort",
    "by size plan xl model",
    "by size review l effort",
    "by size review l model",
    "by size review m effort",
    "by size review m model",
    "by size review xl effort",
    "by size review xl model",
    "by size source",
    "dig effort",
    "dig model",
    "docsfull effort",
    "docsfull model",
    "docsweep effort",
    "docsweep model",
    "doctor effort",
    "doctor model",
    "finder effort",
    "finder model",
    "fold 7 other sessions on this Mac",
    "fold App bugs",
    "fold App features",
    "fold Done",
    "fold Done",
    "fold Done",
    "fold Done",
    "fold Done",
    "fold Errors",
    "fold Estimates",
    "fold In flight",
    "fold In flight",
    "fold In flight",
    "fold In flight",
    "fold In flight",
    "fold Jobs",
    "fold Jobs settings",
    "fold Lanes",
    "fold Later",
    "fold Later",
    "fold Later",
    "fold Later",
    "fold Later",
    "fold Notifications",
    "fold Parked",
    "fold Parked",
    "fold Parked",
    "fold Parked",
    "fold Parked",
    "fold Queue",
    "fold Queue",
    "fold Queue",
    "fold Queue",
    "fold Queue",
    "fold Refactor",
    "fold Released",
    "fold Runners",
    "fold Sessions",
    "fold Settings",
    "fold Sources",
    "fold Test runs",
    "fold Tests",
    "fold Text",
    "fold Tools",
    "fold Usage",
    "groom effort",
    "groom model",
    "jobs source",
    "normal",
    "optimizer effort",
    "optimizer model",
    "queue-add effort",
    "queue-add model",
    "refactor build effort",
    "refactor build model",
    "refactor plan effort",
    "refactor plan model",
    "retry effort",
    "retry model",
    "runner build effort",
    "runner build model",
    "runner plan effort",
    "runner plan model",
    "runs on bugs",
    "runs on refactor",
    "runs on runner",
    "runs on testfix",
    "runs on tools",
    "source bugs",
    "source dig",
    "source docsfull",
    "source docsweep",
    "source doctor",
    "source finder",
    "source groom",
    "source optimizer",
    "source refactor",
    "source runner",
    "source testfix",
    "source tools",
    "source triage",
    "spend until",
    "testfix build effort",
    "testfix build model",
    "testfix plan effort",
    "testfix plan model",
    "tools build effort",
    "tools build model",
    "tools plan effort",
    "tools plan model",
    "triage effort",
    "triage model",
    "workflows bugs",
    "workflows refactor",
    "workflows runner",
    "workflows testfix",
    "workflows tools",
];

#[test]
fn snapshot_cards_match_recorded_world() {
    let mut board = Board::new(common::saved());
    board.folded.clear();
    let h = common::drawn_from(board, common::WIDE);
    let mut labels: Vec<String> = h
        .query_all(By::new())
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    labels.sort();
    assert_eq!(labels, EXPECTED_LABELS);
}

fn large_reading() -> serde_json::Value {
    let mut big = common::saved();
    let log_line = "2026-12-17 12:00:00 [queue] built example item for trace performance check in pr-watch devboard live reader\n";
    let logs: Vec<&str> = std::iter::repeat_n(log_line, 120_000).collect();
    big["log"] = serde_json::json!({ "Ok": logs });
    let md = "2026-12-17 12:00:00 [queue] built example item\n".repeat(40);
    let done_rows: Vec<_> = (0..200)
        .map(|i| {
            serde_json::json!({
                "day": "12-17 12:00",
                "title": format!("Item {i}"),
                "sha": "0123456",
                "md": md,
            })
        })
        .collect();
    big["done"]["queue"] = serde_json::json!({ "Ok": done_rows });
    let quota_rows: Vec<_> = (0..10_000)
        .map(|i| {
            serde_json::json!({
                "at": 1797000000_i64 + i * 60,
                "limits": [{"pool": "Claude", "span": "Week", "left": 50.0, "refill": "2026-12-20T00:00:00Z"}]
            })
        })
        .collect();
    big["quota_history"] = serde_json::json!(quota_rows);
    let bytes = serde_json::to_vec(&big).unwrap().len();
    assert!(bytes >= 14_000_000, "expected ~15 MB reading, got {bytes}");
    big
}

#[test]
fn a_done_part_of_the_wrong_shape_keeps_its_words() {
    let mut r = common::saved();
    r["done"]["queue"] = serde_json::json!({ "Ok": "nope" });
    let s = Snapshot::of(&r);
    assert_eq!(
        s.lane("queue").unwrap().done,
        Err("invalid type: string \"nope\", expected a sequence".to_string())
    );
}

#[test]
fn a_queues_part_of_the_wrong_shape_keeps_its_words() {
    let mut r = common::saved();
    r["queues"]["queue"] = serde_json::json!({ "rows": "nope" });
    let s = Snapshot::of(&r);
    let queue = &s.lane("queue").unwrap().queue;
    assert_eq!(queue.rows.len(), 0);
    assert_eq!(
        queue.bad,
        ["queues: invalid type: string \"nope\", expected a sequence"]
    );
}

#[test]
fn a_stuck_part_of_the_wrong_shape_keeps_its_words() {
    let mut r = common::saved();
    r["stuck"] = serde_json::json!({ "key": "x" });
    let s = Snapshot::of(&r);
    assert_eq!(
        s.stuck.as_ref().as_ref().map_err(ToString::to_string).err(),
        Some("stuck: invalid type: map, expected a sequence".to_string())
    );
}

#[derive(Clone, Copy)]
struct FrameTime {
    cpu: Duration,
    wall: Duration,
}

fn time_frame(work: impl FnOnce()) -> FrameTime {
    let t0 = Instant::now();
    let c0 = prw_types::computer::Computer::thread_cpu();
    work();
    let wall = t0.elapsed();
    let cpu = prw_types::computer::Computer::thread_cpu_since(c0).unwrap_or(wall);
    FrameTime { cpu, wall }
}

fn sixty_frame_times(reading: &serde_json::Value) -> Vec<FrameTime> {
    let first = Arc::new(Snapshot::of(reading));
    let (tx, rx) = live::latest();
    let (wake, _woken) = std::sync::mpsc::sync_channel(1);
    let wake_again = wake.clone();
    let mut board = Board::new(serde_json::Value::Null);
    board.follow(live::Live {
        rx,
        news: wake.clone(),
        wake,
        slow: None,
        took: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        frames: Arc::new(prw_types::seen::Seen::clocked(
            Duration::MAX,
            Box::new(move || {
                let _ = wake_again.try_send(());
            }),
        )),
    });
    tx.put(Ok(Arc::clone(&first))).unwrap();

    let times = Arc::new(Mutex::new(Vec::<FrameTime>::new()));
    let times_in = Arc::clone(&times);
    let mut h = Harness::builder()
        .with_size(egui::vec2(common::WIDE, 900.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            move |ui, b: &mut Board| {
                let frame = time_frame(|| {
                    b.take();
                    b.ui(ui);
                });
                times_in.lock().unwrap().push(frame);
            },
            board,
        );
    h.run_steps(1);
    times.lock().unwrap().clear();

    for i in 0..60 {
        if i % 10 == 0 {
            let next = Arc::new(Snapshot {
                now: format!("frame-{i}"),
                ..(*first).clone()
            });
            tx.put(Ok(next)).unwrap();
        }
        h.run_steps(1);
    }
    let times = times.lock().unwrap().clone();
    times
}

fn large_frames_verdict(large: &[Duration], small: &[Duration]) -> Result<(), String> {
    let slowest = |frames: &[Duration]| frames.iter().max().copied().unwrap_or_default();
    let (worst, ordinary) = (slowest(large), slowest(small));
    let bound = Duration::from_millis(50).max(ordinary * 3);
    if worst < bound {
        Ok(())
    } else {
        Err(format!(
            "slowest tick+draw took {worst:?}, the bound is {bound:?} \
             (50 ms, or three of the small reading's slowest frame, {ordinary:?})"
        ))
    }
}

fn wall_frames_verdict(frames: &[Duration]) -> Result<(), String> {
    let mut sorted = frames.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let sixth = sorted.get(5).or(sorted.last()).copied().unwrap_or_default();
    let bound = Duration::from_millis(500);
    if sixth <= bound {
        Ok(())
    } else {
        Err(format!(
            "6th slowest tick+draw took {sixth:?} by wall clock, the bound is {bound:?}"
        ))
    }
}

fn ms(each: &[u64]) -> Vec<Duration> {
    each.iter().copied().map(Duration::from_millis).collect()
}

#[test]
fn a_large_pass_with_one_200ms_frame_is_too_slow() {
    let mut large = ms(&[30; 60]);
    large[30] += Duration::from_millis(200);
    assert!(large_frames_verdict(&large, &ms(&[30; 60])).is_err());
}

#[test]
fn a_large_pass_of_30ms_frames_is_fast_enough() {
    assert_eq!(large_frames_verdict(&ms(&[30; 60]), &ms(&[30; 60])), Ok(()));
}

#[test]
fn a_large_frame_under_three_slow_small_frames_is_fast_enough() {
    let mut large = ms(&[30; 60]);
    large[10] = Duration::from_millis(80);
    assert_eq!(large_frames_verdict(&large, &ms(&[30; 60])), Ok(()));
}

#[test]
fn a_large_frame_over_three_slow_small_frames_is_too_slow() {
    let mut large = ms(&[30; 60]);
    large[10] = Duration::from_millis(100);
    assert!(large_frames_verdict(&large, &ms(&[30; 60])).is_err());
}

#[test]
fn a_large_frame_at_50ms_is_too_slow_when_small_frames_are_quick() {
    assert!(large_frames_verdict(&ms(&[50; 60]), &ms(&[10; 60])).is_err());
}

#[test]
fn sleeping_frame_costs_under_5ms_by_frame_timer() {
    let frame = time_frame(|| std::thread::sleep(Duration::from_millis(30)));
    assert!(
        frame.cpu < Duration::from_millis(5),
        "sleeping 30 ms cost {:?} by the frame timer",
        frame.cpu
    );
}

#[test]
fn a_frame_over_500ms_wall_fails_wall_bound() {
    let mut frames = ms(&[30; 60]);
    for i in (0..60).step_by(10) {
        frames[i] = Duration::from_millis(600);
    }
    assert!(wall_frames_verdict(&frames).is_err());
    let mut spike = ms(&[30; 60]);
    spike[10] = Duration::from_millis(600);
    assert_eq!(wall_frames_verdict(&spike), Ok(()));
    assert_eq!(wall_frames_verdict(&ms(&[500; 60])), Ok(()));
}

#[test]
fn sixty_frames_with_large_reading_stay_under_50ms() {
    let small = sixty_frame_times(&common::saved());
    let large = sixty_frame_times(&large_reading());
    let small_cpu: Vec<Duration> = small.iter().map(|f| f.cpu).collect();
    let large_cpu: Vec<Duration> = large.iter().map(|f| f.cpu).collect();
    let large_wall: Vec<Duration> = large.iter().map(|f| f.wall).collect();
    if let Err(why) = large_frames_verdict(&large_cpu, &small_cpu) {
        panic!("{why}");
    }
    if let Err(why) = wall_frames_verdict(&large_wall) {
        panic!("{why}");
    }
}

#[test]
fn snapshot_same_detects_load_limit_change() {
    let a = Snapshot::of(&common::saved());
    let mut b = a.clone();
    b.load_limit = Some(12.0);
    assert!(
        !a.same(&b),
        "changing load_limit from None to Some must count as different"
    );
    let mut c = b.clone();
    c.load_limit = Some(16.0);
    assert!(
        !b.same(&c),
        "changing load_limit value must count as different"
    );
    assert!(b.same(&b));
}
