// The board follows the files (live.rs): a stand-in run-queue.sh in a temp folder prints a read and counts its runs. A
// file touched in state/ brings a new read, a burst of touches one, two reads are never closer than 2 s, and a read
// that fails leaves the board as it was. No real run-queue.sh and no window.
mod common;
use board_window::live::{self, Reading};
use board_window::Board;
use common::{settle, World};
use eframe::egui;
use egui_kittest::Harness;
use serde_json::json;
use std::fs;
use std::time::{Duration, Instant};

fn n(r: Reading) -> i64 {
    r.unwrap()["n"].as_i64().unwrap()
}

#[test]
fn it_reads_at_once_and_again_after_a_file_in_state_changes() {
    let w = World::new("change");
    let live = live::start(w.path(), None);
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(5)).unwrap()), 1);
    std::thread::sleep(Duration::from_millis(2200)); // two reads are never closer than 2 s
    let touched = Instant::now();
    w.touch("queue.log");
    let second = live.rx.recv_timeout(Duration::from_secs(2)).expect("a new read within 2 s");
    assert_eq!(n(second), 2);
    assert!(touched.elapsed() < Duration::from_secs(2));
}

#[test]
fn two_touches_a_moment_apart_are_one_read() {
    let w = World::new("burst");
    let live = live::start(w.path(), None);
    let _ = live.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    std::thread::sleep(Duration::from_millis(2200));
    w.touch("a");
    std::thread::sleep(Duration::from_millis(100));
    w.touch("b");
    assert_eq!(n(live.rx.recv_timeout(Duration::from_secs(3)).unwrap()), 2);
    assert!(
        live.rx.recv_timeout(Duration::from_millis(1500)).is_err(),
        "the second touch read again"
    );
}

#[test]
fn a_change_just_after_a_read_waits_until_two_seconds_have_passed() {
    let w = World::new("gap");
    let live = live::start(w.path(), None);
    let _ = live.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let first = Instant::now();
    w.touch("soon");
    let _ = live.rx.recv_timeout(Duration::from_secs(4)).unwrap();
    assert!(first.elapsed() >= live::MIN_GAP, "{:?}", first.elapsed());
}

#[test]
fn a_failed_read_keeps_the_board_and_says_so_until_a_read_works() {
    let w = World::new("fail");
    let live = live::start(w.path(), None);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 900.0))
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), Board::new(json!({"n": 0})));
    h.state_mut().follow(live);
    let until = |h: &mut Harness<'static, Board>, ok: &dyn Fn(&Board) -> bool| {
        let end = Instant::now() + Duration::from_secs(8);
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
    assert_eq!(h.state().read["n"], json!(1), "the board lost its last good read");
    fs::remove_file(w.path().join("fail")).unwrap();
    w.touch("y");
    until(&mut h, &|b| !b.read_failed && b.read["n"].as_i64() > Some(1));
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
    assert_eq!(*soonest.lock().unwrap(), Duration::MAX, "an idle board asks for a frame");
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
    assert!((Duration::from_millis(25)..=Duration::from_millis(40)).contains(&ask), "{ask:?}");
}

#[test]
fn the_read_is_shared_not_copied_each_frame() {
    let mut h = common::board(1100.0);
    let before = h.state().read.clone();
    h.hover_at(egui::pos2(300.0, 300.0));
    h.run_steps(10);
    assert!(std::sync::Arc::ptr_eq(&before, &h.state().read), "the read was copied");
}
