use crate::common;
use common::{settle, Tools, World};
use eframe::egui;
use egui_kittest::Harness;
use prw_dev::live::{self, Reading};
use prw_dev::reader::{Kept, MomentEnv};
use prw_dev::{Board, Error};
use prw_types::seen::Passed;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn snap_now(now: impl Into<String>) -> Arc<prw_dev::snapshot::Snapshot> {
    Arc::new(prw_dev::snapshot::Snapshot {
        now: now.into(),
        ..prw_dev::snapshot::Snapshot::empty()
    })
}

fn n(r: Reading) -> i64 {
    r.unwrap().now.parse().unwrap()
}

fn counting(fail: PathBuf) -> impl Fn(&Path, &mut Kept) -> Reading + Send + 'static {
    let runs = AtomicI64::new(0);
    move |_, _| {
        if fail.exists() {
            return Err(Error::Failed("read broke".into()));
        }
        Ok(snap_now(
            (runs.fetch_add(1, Ordering::SeqCst) + 1).to_string(),
        ))
    }
}

const PAUSE: Duration = Duration::from_millis(350);

#[test]
fn it_reads_at_once_and_again_after_a_file_in_state_changes() {
    let w = World::new("change");
    let live = live::start_with(w.path(), None, counting(w.path().join("fail")));
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    std::thread::sleep(PAUSE);
    w.touch("queue.log");
    let second = live
        .rx
        .recv_timeout(Duration::from_secs(5))
        .expect("a new read");
    assert_eq!(n(second), 2);
}

#[test]
fn a_burst_of_touches_is_a_few_reads_at_most_not_one_each() {
    let w = World::new("burst");
    let live = live::start_with(w.path(), None, counting(w.path().join("fail")));
    let _ = live.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    std::thread::sleep(PAUSE);
    for i in 0..8 {
        w.touch(&format!("f{i}"));
    }
    let _ = live
        .rx
        .recv_timeout(Duration::from_secs(20))
        .expect("a read for the burst");
    let mut reads = 1;
    while live.rx.recv_timeout(Duration::from_millis(1500)).is_ok() {
        reads += 1;
    }
    assert!((1..=3).contains(&reads), "{reads} reads for one burst");
}

#[test]
fn a_change_just_after_a_read_waits_until_the_gap_has_passed() {
    use std::sync::{Arc, Mutex};
    let w = World::new("gap");
    let times = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let seen = Arc::clone(&times);
    let timed = move |_: &Path, _: &mut Kept| -> Reading {
        let mut all = seen.lock().unwrap();
        all.push(Instant::now());
        Ok(snap_now(all.len().to_string()))
    };
    let live = live::start_with(w.path(), None, timed);
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(20)).unwrap()), 1);
    w.touch("soon");
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(20)).unwrap()), 2);
    let times = times.lock().unwrap();
    assert!(
        times[1] - times[0] >= live::MIN_GAP,
        "{:?}",
        times[1] - times[0]
    );
}

fn stand_ins(t: &Tools) -> MomentEnv {
    MomentEnv {
        home: t.path().join("home"),
        claude: t.path().join("claude"),
        config: t.path().join("claude"),
        ps: Some(t.path().join("ps.txt")),
        panes: Some(t.path().join("panes.txt")),
        now: None,
    }
}

fn write_then_read(name: &str) -> (Duration, Arc<prw_dev::snapshot::Snapshot>) {
    let t = Tools::new(name);
    t.file("state/queue.log", "2026-10-31 09:00 start: The item\n");
    t.file("ps.txt", "    1     0 20-00:00:00 /sbin/launchd\n");
    t.file("panes.txt", "");
    let env = stand_ins(&t);
    let live = live::start_with(t.path(), None, move |t, k| live::read_from(t, k, &env));
    let started = Instant::now();
    let first = live
        .rx
        .recv_timeout(Duration::from_secs(10))
        .expect("a first read")
        .unwrap();
    assert!(
        first
            .log
            .as_ref()
            .as_ref()
            .is_ok_and(|lines| lines.iter().any(|l| l.contains("The item"))),
        "the real read: {:?}",
        first.log
    );
    std::thread::sleep(PAUSE.max(started.elapsed() * 2));
    let _ = live.rx.try_take();
    let wrote = Instant::now();
    let mut log = fs::read_to_string(t.path().join("state/queue.log")).unwrap();
    log.push_str("2026-10-31 09:05 [bugs] start: A bug\n");
    fs::write(t.path().join("state/queue.log"), log).unwrap();
    let second = live
        .rx
        .recv_timeout(Duration::from_secs(10))
        .expect("a new read")
        .unwrap();
    (wrote.elapsed(), second)
}

#[test]
fn a_changed_file_brings_a_new_read_with_the_change_in_it() {
    let (_, second) = write_then_read("live-real");
    assert!(
        second
            .log
            .as_ref()
            .as_ref()
            .is_ok_and(|lines| lines.iter().any(|l| l.contains("A bug"))),
        "the new line is in the read"
    );
}

#[test]
#[ignore = "speed goal, run by hand"]
fn a_changed_file_shows_within_half_a_second() {
    let (took, _) = write_then_read("live-speed");
    assert!(took < Duration::from_millis(500), "{took:?}");
}

#[test]
fn a_read_that_panics_is_a_failed_read_not_a_stopped_thread() {
    let failed = live::guarded(|| panic!("a file was odd"));
    assert_eq!(
        failed.unwrap_err().to_string(),
        "the read broke: a file was odd"
    );
    assert_eq!(live::guarded(|| snap_now("1")).unwrap().now, "1");
}

#[test]
fn a_failed_read_keeps_the_board_and_says_so_until_a_read_works() {
    let w = World::new("fail");
    let live = live::start_with(w.path(), None, counting(w.path().join("fail")));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 900.0))
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), Board::new(json!({"n": 0})));
    h.state_mut().follow(live);
    let until = |h: &mut Harness<'static, Board>, ok: &dyn Fn(&Board) -> bool| {
        let end = Instant::now() + Duration::from_secs(25);
        while !ok(h.state()) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
            settle(h);
        }
        assert!(ok(h.state()), "the board did not get there");
    };
    until(&mut h, &|b| b.snap.now == "1" && !b.read_failed);
    fs::write(w.path().join("fail"), "").unwrap();
    w.touch("x");
    until(&mut h, &|b| b.read_failed);
    assert_eq!(h.state().snap.now, "1", "the board lost its last good read");
    fs::remove_file(w.path().join("fail")).unwrap();
    w.touch("y");
    until(&mut h, &|b| {
        !b.read_failed && b.snap.now.parse::<i64>().is_ok_and(|n| n > 1)
    });
}

#[test]
fn an_idle_board_asks_for_no_frame_sooner_than_a_second_and_a_new_read_asks_at_once() {
    use std::sync::{Arc, Mutex};
    let mut h = common::drawn_from(Board::new(json!({})), 1100.0);
    h.run_steps(12);
    let soonest = Arc::new(Mutex::new(Duration::MAX));
    let seen = Arc::clone(&soonest);
    h.ctx.set_request_repaint_callback(move |i| {
        let mut s = seen.lock().unwrap();
        *s = (*s).min(i.delay);
    });
    h.run_steps(120);
    assert_eq!(
        *soonest.lock().unwrap(),
        Duration::MAX,
        "an idle board asks for a frame"
    );
    let mut busy = common::board(1100.0);
    busy.run_steps(12);
    let turning = Arc::new(Mutex::new(Duration::MAX));
    let seen = Arc::clone(&turning);
    busy.ctx.set_request_repaint_callback(move |i| {
        let mut s = seen.lock().unwrap();
        *s = (*s).min(i.delay);
    });
    busy.run_steps(120);
    let ask = *turning.lock().unwrap();
    assert!(
        (Duration::from_millis(90)..=Duration::from_millis(110)).contains(&ask),
        "{ask:?}"
    );
}

#[test]
fn the_read_is_shared_not_copied_each_frame() {
    let mut h = common::board(1100.0);
    let before = Arc::clone(&h.state().snap);
    h.hover_at(egui::pos2(300.0, 300.0));
    h.run_steps(10);
    assert!(
        std::sync::Arc::ptr_eq(&before, &h.state().snap),
        "the read was copied"
    );
}

#[test]
fn a_session_writing_at_every_step_wakes_no_read() {
    for name in [
        "live.log",
        "2026-10-31-1554-build.txt.live",
        "suite-abc1234.log",
        "suite-abc1234.log.rerun",
        ".progress-usage",
        ".board-shares.json",
        ".board-seen.json",
        "x.tmp",
        "quick-0123abc.log.lints",
    ] {
        assert!(
            live::its_own(Path::new("/t/state").join(name).as_path()),
            "{name} would keep the window reading"
        );
    }
    for name in [
        "queue.log",
        "tests-job.json",
        "holds.json",
        "STOPPED",
        "20261031-141100-build.txt.pid",
    ] {
        assert!(
            !live::its_own(Path::new("/t/state").join(name).as_path()),
            "{name} is news"
        );
    }
}

#[test]
fn two_reads_are_never_closer_than_twice_what_a_read_took() {
    use std::sync::{Arc, Mutex};
    let w = World::new("gap-slow");
    let starts = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let seen = Arc::clone(&starts);
    let slow = move |_: &Path, _: &mut Kept| -> Reading {
        let mut all = seen.lock().unwrap();
        all.push(Instant::now());
        let n = all.len();
        drop(all);
        std::thread::sleep(Duration::from_millis(200));
        Ok(snap_now(n.to_string()))
    };
    let live = live::start_with(w.path(), None, slow);
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    w.touch("queue.log");
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 2);
    let starts = starts.lock().unwrap();
    assert!(
        starts[1] - starts[0] >= Duration::from_millis(550),
        "{:?}",
        starts[1] - starts[0]
    );
}

#[test]
fn board_reading_does_no_disk_reads_and_live_read_populates_topics_digs_chart() {
    let t = Tools::new("reading-no-disk");
    t.file(
        "topics/alpha.md",
        "# Alpha\n\nFirst topic.\n\nState: open. Opened: 2026-12-01\n",
    );
    t.file(
        "queue/digs/alpha.json",
        r#"{"topic":"alpha","brief":"check","queued":"2026-12-01","tries":0,"state":"queued"}"#,
    );
    t.file(
        "state/.progress-series",
        r#"{"points":[[0.0,0.0],[1.0,10.0]],"opens":1.0,"days":["Mon","Tue","Wed","Thu","Fri","Sat","Sun"],"start":"2026-12-08T00:00:00Z","builds":[],"prwatch":[]}"#,
    );
    t.file("ps.txt", "    1     0 20-00:00:00 /sbin/launchd\n");
    t.file("panes.txt", "");

    let mut kept = Kept::default();
    let read = live::read_from(t.path(), &mut kept, &stand_ins(&t)).expect("live read");
    assert_eq!(
        read.topics.as_ref().as_ref().map(Vec::len),
        Some(1),
        "live::read fills topics"
    );
    assert!(
        read.digs.as_ref().as_ref().is_some_and(|d| !d.is_empty()),
        "live::read fills digs"
    );
    assert!(!read.usage.chart.is_null(), "live::read fills usage.chart");

    let mut board = Board::new(json!({}));
    board.tools = Some(t.path().to_path_buf());
    board.reading(Ok(read));
    assert_eq!(board.topics.as_ref().map(Vec::len), Some(1));

    fs::remove_file(t.path().join("topics/alpha.md")).unwrap();
    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(
        &common::saved(),
    ))));
    assert_eq!(
        board.topics.as_ref().map(Vec::len),
        Some(1),
        "Board::reading must not read topics from disk"
    );
}

#[test]
fn board_reading_keeps_prefilled_chart_when_settings_differ_from_previous() {
    let mut read = common::saved();
    read["usage"]["chart"] = json!({"sentinel": true});
    let mut board = Board::new(serde_json::Value::Null);
    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&read))));
    assert_eq!(
        board.snap.usage.chart,
        json!({"sentinel": true}),
        "Board::reading must not recompute a chart that live::read already filled"
    );
}

#[test]
fn board_take_skips_stale_queued_readings() {
    let (tx, rx) = live::latest();
    let (wake, _woken) = std::sync::mpsc::sync_channel(1);
    let wake_again = wake.clone();
    let mut stale = common::saved();
    stale["usage"]["chart"] = json!({"from": "stale"});
    stale["topics"] = json!([]);
    let mut latest = common::saved();
    latest["usage"]["chart"] = json!({"from": "latest"});

    tx.put(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&stale))))
        .unwrap();
    tx.put(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&latest))))
        .unwrap();

    let mut board = Board::new(serde_json::Value::Null);
    board.tools = Some(std::path::PathBuf::from("/nonexistent"));
    board.follow(live::Live {
        rx,
        news: wake.clone(),
        wake,
        slow: None,
        took: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        frames: Arc::new(prw_types::seen::Seen::clocked(
            Duration::MAX,
            Box::new(move || {
                let _ = wake_again.try_send(());
            }),
        )),
    });
    board.take();
    assert_eq!(board.snap.usage.chart, json!({"from": "latest"}));
    assert!(
        board.topics.is_none(),
        "Board::take must skip stale queued readings instead of applying each one"
    );
}

#[test]
fn board_reading_skips_chart_fill_when_series_is_absent() {
    let mut read = common::saved();
    read["usage"]["series"] = serde_json::Value::Null;
    read["usage"]["chart"] = serde_json::Value::Null;
    let sentinel = prw_dev::reader::usage::Usage {
        line: Err("sentinel".into()),
        ..Default::default()
    };
    read["pace"] = serde_json::json!(sentinel);
    let mut board = Board::new(serde_json::Value::Null);
    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&read))));
    assert_eq!(
        board.snap.pace.as_ref().as_ref().map(|u| &u.line),
        Some(&Err("sentinel".into())),
        "Board::reading must not rerun Chart::fill when usage.series is absent"
    );
}

#[test]
fn board_reading_checks_draft_spend_without_deserializing_usage() {
    let mut read = common::saved();
    read["usage"]["series"] = json!({"Err": "offline"});
    read["usage"]["chart"] = serde_json::Value::Null;
    read["usage"]["gate"]["spend"] = json!(0.0);
    let sentinel = prw_dev::reader::usage::Usage {
        line: Err("sentinel".into()),
        ..Default::default()
    };
    read["pace"] = serde_json::json!(sentinel);
    let mut board = Board::new(serde_json::Value::Null);
    board.picks.insert("spend until".into(), "tomorrow".into());
    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&read))));
    assert_eq!(
        board.snap.pace.as_ref().as_ref().map(|u| &u.line),
        Some(&Err("sentinel".into())),
    );
    assert_eq!(
        board.picks.get("spend until").map(String::as_str),
        Some("tomorrow")
    );

    read["usage"]["gate"]["spend"] = json!(5.0);
    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&read))));
    assert!(!board.picks.contains_key("spend until"));
}

#[test]
fn board_reading_skips_settings_reparse_when_pace_already_filled_as_null() {
    let mut read = common::saved();
    read["usage"]["series"] = serde_json::Value::Null;
    read["usage"]["chart"] = serde_json::Value::Null;
    prw_dev::chart::Chart::fill(&mut read);
    assert_eq!(
        read.get("pace"),
        Some(&serde_json::Value::Null),
        "Chart::fill must keep an explicit null pace key when no Antigravity pool is active"
    );
    read["settings"] = json!({
        "on": { "app": "antigravity" },
        "lanes": { "": { "plan": { "source": { "Ok": "AgyClaude" } } } }
    });
    let mut board = Board::new(serde_json::Value::Null);
    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot::of(&read))));
    assert!(
        board.snap.has_pace && board.snap.pace.is_none(),
        "Board::reading must not reparse settings or rerun Chart::fill when pace is already marked null"
    );
}

struct Stall(Receiver<()>);

impl Drop for Stall {
    fn drop(&mut self) {
        let _ = self.0.recv();
    }
}

struct Reached(Sender<()>);

impl Drop for Reached {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

#[test]
fn a_new_reading_leaves_freeing_the_old_one_to_another_thread() {
    let mut board = Board::new(json!({"now": "1"}));
    let old = Arc::downgrade(&board.snap);
    let (release, stalled) = channel();
    let (reached, freed) = channel();
    board.discard.later(Stall(stalled));

    board.reading(Ok(Arc::new(prw_dev::snapshot::Snapshot {
        now: "2".into(),
        ..prw_dev::snapshot::Snapshot::empty()
    })));
    assert!(
        old.upgrade().is_some(),
        "the frame freed the old reading itself"
    );

    board.discard.later(Reached(reached));
    release.send(()).unwrap();
    freed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(old.upgrade().is_none());
}

#[test]
fn latest_slot_holds_at_most_one_value() {
    let (tx, rx) = live::latest::<(usize, Arc<()>)>();
    let marker = Arc::new(());
    for i in 0..1_000 {
        tx.put((i, Arc::clone(&marker))).unwrap();
        assert!(Arc::strong_count(&marker) <= 2);
    }
    assert_eq!(Arc::strong_count(&marker), 2);
    let (got, held) = rx.try_take().unwrap();
    assert_eq!(got, 999);
    drop(held);
    assert_eq!(Arc::strong_count(&marker), 1);
    assert!(rx.try_take().is_none());

    tx.put((1_000, Arc::clone(&marker))).unwrap();
    assert_eq!(Arc::strong_count(&marker), 2);
    assert_eq!(rx.try_take().unwrap().0, 1_000);
    assert!(rx.try_take().is_none());
}

#[test]
fn latest_slot_drops_replaced_value_on_sender_thread() {
    #[derive(Debug)]
    struct DropOn {
        drops: Arc<std::sync::Mutex<Vec<std::thread::ThreadId>>>,
    }
    impl Drop for DropOn {
        fn drop(&mut self) {
            self.drops.lock().unwrap().push(std::thread::current().id());
        }
    }

    let (tx, rx) = live::latest::<DropOn>();
    let drops = Arc::new(std::sync::Mutex::new(Vec::new()));
    let taker_id = std::thread::current().id();
    let drops_in = Arc::clone(&drops);
    let sender_id = std::thread::spawn(move || {
        tx.put(DropOn {
            drops: Arc::clone(&drops_in),
        })
        .unwrap();
        tx.put(DropOn { drops: drops_in }).unwrap();
        std::thread::current().id()
    })
    .join()
    .unwrap();

    let recorded = drops.lock().unwrap().clone();
    assert_eq!(recorded, vec![sender_id]);
    assert_ne!(sender_id, taker_id);
    drop(rx.try_take());
}

#[test]
fn unread_readings_do_not_pile_up_when_nobody_takes_them() {
    let w = World::new("no-pile");
    let count = Arc::new(AtomicI64::new(0));
    let seen = Arc::clone(&count);
    let live = live::start_with(w.path(), None, move |_, _| {
        let n = seen.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(snap_now(n.to_string()))
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    while count.load(Ordering::SeqCst) < 5 && Instant::now() < deadline {
        let _ = live.wake.send(());
        std::thread::sleep(Duration::from_millis(80));
    }
    let last = count.load(Ordering::SeqCst);
    assert!(last >= 5, "only {last} reads ran");
    let got = n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap());
    assert_eq!(got, last);
    assert!(live.rx.try_take().is_none());
}

#[test]
fn dropping_live_ends_the_reader_thread() {
    let w = World::new("drop-live");
    let (done_tx, done_rx) = channel();
    let guard = Reached(done_tx);
    let runs = AtomicI64::new(0);
    let live = live::start_with(w.path(), None, move |_, _| {
        let _keep = &guard;
        let n = runs.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(snap_now(n.to_string()))
    });
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    drop(live);
    std::thread::sleep(PAUSE);
    w.touch("after-drop");
    done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("reader thread should exit when Live is dropped");
}

const QUIET_FILES: [&str; 11] = [
    "ship.lock",
    "ship.lock.d/pid",
    ".watchdog-up",
    ".watchdog-pids",
    ".mac-sleep",
    ".mac-dark",
    ".gate-ask",
    "health.json",
    "health-logins.json",
    "standing-health.json",
    ".watchdog-held",
];

fn put(w: &World, name: &str, text: &str) {
    let path = w.path().join("state").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn lock_and_heartbeat_events_wake_no_read_and_news_and_mixed_events_do() {
    for name in QUIET_FILES {
        let path = Path::new("/t/state").join(name);
        assert!(!live::wakes(&[path]), "{name} would wake the reader");
    }
    for (folder, name) in [
        ("state", "queue.log"),
        ("queue/tools", "an-item.md"),
        ("sessions", "2026-12-17-1000-build.txt"),
        ("topics", "x.md"),
        ("state", "ship.lock.txt"),
        ("state", "health.jsonl"),
        ("state", "standing-bugs.json"),
        ("sessions", "quick-0123abc.log"),
    ] {
        let path = Path::new("/t").join(folder).join(name);
        assert!(live::wakes(&[path]), "{folder}/{name} is news");
    }
    let mixed = [
        PathBuf::from("/t/state/.watchdog-up"),
        PathBuf::from("/t/state/queue.log"),
    ];
    assert!(live::wakes(&mixed));
    let own_and_quiet = [
        PathBuf::from("/t/state/.watchdog-up"),
        PathBuf::from("/t/state/live.log"),
    ];
    assert!(!live::wakes(&own_and_quiet));
}

#[test]
fn touching_lock_and_heartbeat_files_wakes_no_read() {
    let w = World::new("quiet-touch");
    for name in QUIET_FILES {
        put(&w, name, "first");
    }
    let live = live::start_with(w.path(), None, counting(w.path().join("fail")));
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    std::thread::sleep(PAUSE);
    for name in QUIET_FILES {
        put(&w, name, "beat");
    }
    assert!(
        live.rx.recv_timeout(Duration::from_millis(1500)).is_err(),
        "a lock or heartbeat file woke a read"
    );
    w.touch("queue.log");
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 2);
}

#[test]
fn each_quiet_file_is_read_again_within_the_net() {
    let net = Duration::from_millis(600);
    let w = World::new("quiet-net");
    for name in QUIET_FILES {
        put(&w, name, "old");
    }
    let files: Vec<PathBuf> = QUIET_FILES
        .iter()
        .map(|name| w.path().join("state").join(name))
        .collect();
    let live = live::start_paced(
        w.path(),
        None,
        live::Pace {
            net,
            seen_for: Duration::MAX,
        },
        Dial::new().passed(),
        move |_: &Path, _: &mut Kept| -> Reading {
            let joined = files
                .iter()
                .map(|f| fs::read_to_string(f).unwrap_or_default())
                .collect::<Vec<_>>()
                .join(",");
            Ok(snap_now(joined))
        },
    );
    let all = |word: &str| vec![word; QUIET_FILES.len()].join(",");
    let first = live.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(first.unwrap().now, all("old"));
    std::thread::sleep(PAUSE);
    for name in QUIET_FILES {
        put(&w, name, "new");
    }
    let want = all("new");
    let end = Instant::now() + net * 4;
    let mut saw = String::new();
    while saw != want && Instant::now() < end {
        let left = end.saturating_duration_since(Instant::now());
        let Ok(next) = live.rx.recv_timeout(left) else {
            break;
        };
        saw = next.unwrap().now.clone();
    }
    assert_eq!(saw, want, "quiet files are not read again within the net");
}

const SEEN_FOR: Duration = Duration::from_millis(150);

struct Dial(Arc<AtomicU64>);

impl Dial {
    fn new() -> Dial {
        Dial(Arc::new(AtomicU64::new(0)))
    }

    fn passed(&self) -> Passed {
        let millis = Arc::clone(&self.0);
        Box::new(move || Duration::from_millis(millis.load(Ordering::SeqCst)))
    }

    fn pass(&self, by: Duration) {
        let millis = u64::try_from(by.as_millis()).unwrap();
        self.0.fetch_add(millis, Ordering::SeqCst);
    }
}

fn unseen_live(w: &World, net: Duration, ctx: Option<egui::Context>) -> (live::Live, Dial) {
    let dial = Dial::new();
    let live = live::start_paced(
        w.path(),
        ctx,
        live::Pace {
            net,
            seen_for: SEEN_FOR,
        },
        dial.passed(),
        counting(w.path().join("fail")),
    );
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    dial.pass(SEEN_FOR * 3);
    assert!(!live.frames.is_seen());
    (live, dial)
}

#[test]
fn an_unseen_board_reads_at_most_once_per_net_however_often_a_file_changes() {
    let w = World::new("unseen-net");
    let net = Duration::from_millis(1200);
    let (live, _dial) = unseen_live(&w, net, None);
    let began = Instant::now();
    let mut reads = 0;
    let mut i = 0;
    while began.elapsed() < net * 3 + net / 4 {
        w.touch(&format!("f{i}"));
        i += 1;
        if live.rx.recv_timeout(Duration::from_millis(100)).is_ok() {
            reads += 1;
            assert!(
                began.elapsed() >= net / 2,
                "a change woke a read of an unseen board"
            );
        }
    }
    assert!((2..=4).contains(&reads), "{reads} reads in 3 nets");
}

#[test]
fn a_press_reads_at_once_even_when_the_board_is_unseen() {
    let w = World::new("unseen-press");
    let (live, _dial) = unseen_live(&w, Duration::from_secs(20), None);
    live.wake.send(()).unwrap();
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(3)).unwrap()), 2);
}

#[test]
fn the_first_drawn_frame_after_unseen_wakes_one_read_at_once_and_no_more() {
    let w = World::new("unseen-edge");
    let (live, _dial) = unseen_live(&w, Duration::from_secs(20), None);
    live.frames.mark();
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(3)).unwrap()), 2);
    live.frames.mark();
    live.frames.mark();
    assert!(live.rx.recv_timeout(Duration::from_millis(800)).is_err());
}

fn slow(
    read: impl Fn(&Path, &mut Kept) -> Reading + Send + 'static,
    by: Duration,
) -> impl Fn(&Path, &mut Kept) -> Reading + Send + 'static {
    move |path, kept| {
        std::thread::sleep(by);
        read(path, kept)
    }
}

#[test]
fn a_drawn_board_reads_a_change_at_once_not_at_the_net() {
    let w = World::new("seen-change");
    let dial = Dial::new();
    let live = live::start_paced(
        w.path(),
        None,
        live::Pace {
            net: Duration::from_secs(3600),
            seen_for: SEEN_FOR,
        },
        dial.passed(),
        slow(
            counting(w.path().join("fail")),
            SEEN_FOR + Duration::from_millis(50),
        ),
    );
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(30)).unwrap()), 1);
    dial.pass(SEEN_FOR * 3);
    live.frames.mark();
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(60)).unwrap()), 2);
    w.touch("queue.log");
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(60)).unwrap()), 3);
}

#[test]
fn a_change_while_unseen_asks_the_window_for_a_frame_so_an_idle_open_window_is_not_late() {
    let w = World::new("unseen-asks");
    let mut window = common::drawn_from(Board::new(json!({})), 1100.0);
    window.run_steps(5);
    let ctx = window.ctx.clone();
    let _live = unseen_live(&w, Duration::from_secs(20), Some(ctx.clone()));
    window.run_steps(5);
    assert!(!ctx.has_requested_repaint());
    w.touch("queue.log");
    let end = Instant::now() + Duration::from_secs(3);
    while !ctx.has_requested_repaint() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(ctx.has_requested_repaint(), "no frame was asked for");
}

#[test]
fn a_board_taking_its_reading_counts_as_drawn() {
    let w = World::new("take-marks");
    let (live, _dial) = unseen_live(&w, Duration::from_secs(20), None);
    let frames = Arc::clone(&live.frames);
    let mut board = Board::new(serde_json::Value::Null);
    board.follow(live);
    board.take();
    assert!(frames.is_seen());
}

#[test]
fn news_from_the_slow_calls_waits_for_the_net_while_unseen_and_reads_at_once_when_seen() {
    let w = World::new("unseen-news");
    let (live, dial) = unseen_live(&w, Duration::from_secs(20), None);
    for _ in 0..10 {
        let _ = live.news.try_send(());
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(
        live.rx.recv_timeout(Duration::from_millis(800)).is_err(),
        "news woke a read of an unseen board"
    );
    dial.pass(Duration::from_secs(25));
    live.frames.mark();
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(3)).unwrap()), 2);
    let _ = live.news.try_send(());
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(3)).unwrap()), 3);
}

#[test]
fn a_covered_board_reads_at_most_once_per_30_s() {
    assert_eq!(live::Pace::LIVE.net, Duration::from_secs(30));
}

#[test]
fn a_frame_of_a_covered_or_minimized_window_is_not_seen_and_a_shown_one_is() {
    let w = World::new("covered-frame");
    let (live, dial) = unseen_live(&w, Duration::from_secs(20), None);
    let frames = Arc::clone(&live.frames);
    let mut board = Board::new(serde_json::Value::Null);
    board.follow(live);
    let mut window = common::drawn_from(board, 1100.0);
    let show = |window: &mut Harness<'static, Board>, minimized, occluded| {
        let root = window
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default();
        root.minimized = minimized;
        root.occluded = occluded;
        dial.pass(SEEN_FOR * 3);
        window.run_steps(2);
        frames.is_seen()
    };
    assert!(
        !show(&mut window, Some(false), Some(true)),
        "a covered frame counts as seen"
    );
    assert!(
        !show(&mut window, Some(true), Some(false)),
        "a minimized frame counts as seen"
    );
    assert!(
        show(&mut window, Some(false), Some(false)),
        "a shown frame is not seen"
    );
}
