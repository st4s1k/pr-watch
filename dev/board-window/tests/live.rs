// The board follows the files (live.rs): the window reads the board itself, from the files. A reader that counts its runs
// (or fails on demand) stands in for the read: a file touched in state/ brings a new read, a burst of touches one, two reads
// are never closer than MIN_GAP, and a read that fails leaves the board as it was. And the real read of a temp folder shows
// a changed file (and, run by hand, within half a second). No real state and no window.
mod common;
use common::{settle, Tools, World};
use eframe::egui;
use egui_kittest::Harness;
use prw_dev::live::{self, Reading};
use prw_dev::reader::Kept;
use prw_dev::{Board, Error};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

fn n(r: Reading) -> i64 {
    r.unwrap()["n"].as_i64().unwrap()
}

/// A read that counts its runs and fails while the file `fail` is in the folder
fn counting(fail: PathBuf) -> impl Fn(&Path, &mut Kept) -> Reading + Send + 'static {
    let runs = AtomicI64::new(0);
    move |_, _| {
        if fail.exists() {
            return Err(Error::Failed("read broke".into()));
        }
        Ok(json!({"n": runs.fetch_add(1, Ordering::SeqCst) + 1}))
    }
}

const PAUSE: Duration = Duration::from_millis(350); // longer than MIN_GAP

#[test]
fn it_reads_at_once_and_again_after_a_file_in_state_changes() {
    let w = World::new("change");
    let live = live::start_with(w.path(), None, counting(w.path().join("fail")));
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    std::thread::sleep(PAUSE); // two reads are never closer than MIN_GAP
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
        w.touch(&format!("f{i}")); // back to back: a busy Mac may split the burst, never into one read each
    }
    let _ = live
        .rx
        .recv_timeout(Duration::from_secs(20))
        .expect("a read for the burst"); // a busy Mac is slow to say it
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
    // each read carries its own time: a late-waking test thread cannot shorten the gap it measures
    let times = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let seen = times.clone();
    let timed = move |_: &Path, _: &mut Kept| -> Reading {
        let mut all = seen.lock().unwrap();
        all.push(Instant::now());
        Ok(json!({"n": all.len()}))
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

/// The real read of a temp folder, past its first read and its idle gap, then one line added to the log: the time from the
/// write to the new read, and that read
fn write_then_read(name: &str) -> (Duration, serde_json::Value) {
    let t = Tools::new(name);
    t.file("state/queue.log", "2026-10-31 09:00 start: The item\n");
    t.file("ps.txt", "    1     0 20-00:00:00 /sbin/launchd\n"); // this Mac's processes are not what is timed
    t.file("panes.txt", "");
    std::env::set_var("PRW_PS", t.path().join("ps.txt"));
    std::env::set_var("PRW_PANES", t.path().join("panes.txt"));
    std::env::set_var("CLAUDE_CONFIG_DIR", t.path().join("claude")); // nor this Mac's Claude Code records
    let live = live::start_with(t.path(), None, live::read);
    let started = Instant::now();
    let first = live
        .rx
        .recv_timeout(Duration::from_secs(10))
        .expect("a first read")
        .unwrap();
    assert!(
        first["log"]["Ok"].to_string().contains("The item"),
        "the real read: {}",
        first["log"]
    );
    std::thread::sleep(PAUSE.max(started.elapsed() * 2));
    while live.rx.try_recv().is_ok() {}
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
        second["log"]["Ok"].to_string().contains("A bug"),
        "the new line is in the read"
    );
}

// The speed goal is not in the check (a busy Mac fails any wall-clock limit): `cargo nextest run --run-ignored only` runs it
#[test]
#[ignore = "speed goal, run by hand"]
fn a_changed_file_shows_within_half_a_second() {
    let (took, _) = write_then_read("live-speed");
    assert!(took < Duration::from_millis(500), "{:?}", took);
}

#[test]
fn a_read_that_panics_is_a_failed_read_not_a_stopped_thread() {
    let failed = live::guarded(|| panic!("a file was odd"));
    assert_eq!(
        failed.unwrap_err().to_string(),
        "the read broke: a file was odd"
    );
    assert_eq!(live::guarded(|| json!({"a": 1})).unwrap(), json!({"a": 1}));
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
    until(&mut h, &|b| b.read["n"] == json!(1) && !b.read_failed);
    fs::write(w.path().join("fail"), "").unwrap();
    w.touch("x");
    until(&mut h, &|b| b.read_failed);
    assert_eq!(
        h.state().read["n"],
        json!(1),
        "the board lost its last good read"
    );
    fs::remove_file(w.path().join("fail")).unwrap();
    w.touch("y");
    until(&mut h, &|b| {
        !b.read_failed && b.read["n"].as_i64() > Some(1)
    });
}

#[test]
fn an_idle_board_asks_for_no_frame_sooner_than_a_second_and_a_new_read_asks_at_once() {
    use std::sync::{Arc, Mutex};
    let mut h = common::drawn_from(Board::new(json!({})), 1100.0); // nothing runs, nothing turns
    let soonest = Arc::new(Mutex::new(Duration::MAX));
    let seen = soonest.clone();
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
    // a running lane turns its mark: thirty frames a second at most, never one a frame
    let mut busy = common::board(1100.0);
    let turning = Arc::new(Mutex::new(Duration::MAX));
    let seen = turning.clone();
    busy.ctx.set_request_repaint_callback(move |i| {
        let mut s = seen.lock().unwrap();
        *s = (*s).min(i.delay);
    });
    busy.run_steps(120);
    let ask = *turning.lock().unwrap();
    assert!(
        (Duration::from_millis(25)..=Duration::from_millis(40)).contains(&ask),
        "{ask:?}"
    );
}

#[test]
fn the_read_is_shared_not_copied_each_frame() {
    let mut h = common::board(1100.0);
    let before = h.state().read.clone();
    h.hover_at(egui::pos2(300.0, 300.0));
    h.run_steps(10);
    assert!(
        std::sync::Arc::ptr_eq(&before, &h.state().read),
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
    let seen = starts.clone();
    let slow = move |_: &Path, _: &mut Kept| -> Reading {
        let mut all = seen.lock().unwrap();
        all.push(Instant::now());
        let n = all.len();
        drop(all);
        std::thread::sleep(Duration::from_millis(200)); // a read that takes 200 ms
        Ok(json!({"n": n}))
    };
    let live = live::start_with(w.path(), None, slow);
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    w.touch("queue.log");
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 2);
    let starts = starts.lock().unwrap();
    // 200 ms of the first read, then twice its time (400 ms) from its end: the next starts 600 ms after the first
    assert!(
        starts[1] - starts[0] >= Duration::from_millis(550),
        "{:?}",
        starts[1] - starts[0]
    );
}
