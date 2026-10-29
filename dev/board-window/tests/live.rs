// The board follows the files (live.rs): a stand-in run-queue.sh in a temp folder prints a read and counts its runs. A
// file touched in state/ brings a new read, a burst of touches one, two reads are never closer than 2 s, and a read
// that fails leaves the board as it was. No real run-queue.sh and no window.
mod common;
use board_window::live::{self, Reading};
use board_window::Board;
use common::settle;
use eframe::egui;
use egui_kittest::Harness;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A tools folder with the watched folders and a run-queue.sh that prints {"n": <the run's number>}, or fails while a
/// file called fail is there
struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = std::env::temp_dir().join(format!("board-window-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["state", "queue", "sessions", "inbox"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        fs::write(
            dir.join("run-queue.sh"),
            "#!/bin/bash\ndir=$(cd \"$(dirname \"$0\")\" && pwd)\n\
             if [ -e \"$dir/fail\" ]; then echo 'read broke' >&2; exit 1; fi\n\
             n=$(( $(cat \"$dir/count\" 2>/dev/null || echo 0) + 1 ))\n\
             echo $n > \"$dir/count\"\necho \"{\\\"n\\\": $n}\"\n",
        )
        .unwrap();
        World(dir)
    }

    fn touch(&self, name: &str) {
        fs::write(self.0.join("state").join(name), Instant::now().elapsed().as_nanos().to_string()).unwrap();
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
