use notify::event::{AccessKind, Flag, ModifyKind};
use notify::{Event, EventKind};
use prw_dev::session::holdwake::HoldWake;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-holdwake-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_change_to_a_hold_or_a_stop_wakes_and_other_files_do_not() {
    let state = Path::new("/tmp/claude-1000/state");
    let one = |name: &str| HoldWake::wakes(&[state.join(name)]);
    assert!(one("holds.json"));
    assert!(one("STOPPED"));
    assert!(one(".restart-bugs"));
    assert!(HoldWake::wakes(&[
        state.join(".holds.json.123.0.tmp"),
        state.join("holds.json"),
    ]));
    assert!(!one(".holds.json.123.0.tmp"));
    assert!(!one("gate.json"));
    assert!(!one(".bugs-idle"));
}

#[test]
fn dropped_events_stir_though_they_name_no_file() {
    let rescan = Event::new(EventKind::Other).set_flag(Flag::Rescan);
    assert!(HoldWake::stirs(&Ok(rescan)));
}

#[test]
fn an_error_of_the_watcher_stirs() {
    assert!(HoldWake::stirs(&Err(notify::Error::generic("x"))));
}

#[test]
fn a_change_of_the_holds_stirs_and_a_read_or_another_file_does_not() {
    let stirs = |kind: EventKind, name: &str| {
        let path = Path::new("/tmp/claude-1000/state").join(name);
        HoldWake::stirs(&Ok(Event::new(kind).add_path(path)))
    };
    let change = EventKind::Modify(ModifyKind::Any);
    assert!(stirs(change, "holds.json"));
    assert!(!stirs(change, "gate.json"));
    assert!(!stirs(EventKind::Access(AccessKind::Any), "holds.json"));
}

#[test]
fn holds_written_by_a_rename_end_a_long_wait() {
    let state = folder("rename");
    let wake = HoldWake::on(&state);
    let writer = {
        let state = state.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            let temp = state.join(".holds.json.123.0.tmp");
            fs::write(&temp, r#"{"stopped": {"bugs": {"at": "", "why": ""}}}"#).unwrap();
            fs::rename(&temp, state.join("holds.json")).unwrap();
        })
    };
    let start = Instant::now();
    wake.wait(30);
    let took = start.elapsed();
    writer.join().unwrap();
    let _ = fs::remove_dir_all(&state);
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn another_file_in_the_folder_keeps_the_wait() {
    let state = folder("other");
    let wake = HoldWake::on(&state);
    let writer = {
        let state = state.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            fs::write(state.join("gate.json"), "{}").unwrap();
        })
    };
    let start = Instant::now();
    wake.wait(1);
    let took = start.elapsed();
    writer.join().unwrap();
    let _ = fs::remove_dir_all(&state);
    assert!(took >= Duration::from_secs(1), "took {took:?}");
}

#[test]
fn a_wait_with_no_one_to_tell_sleeps_its_full_time() {
    let (_, heard) = sync_channel(1);
    let wake = HoldWake {
        heard,
        _watcher: None,
    };
    let start = Instant::now();
    wake.wait(1);
    assert!(start.elapsed() >= Duration::from_secs(1));
}

#[test]
fn a_folder_that_cannot_be_watched_sleeps_its_full_time() {
    let base = folder("missing");
    let wake = HoldWake::on(&base.join("state"));
    let start = Instant::now();
    wake.wait(1);
    let took = start.elapsed();
    let _ = fs::remove_dir_all(&base);
    assert!(took >= Duration::from_secs(1), "took {took:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_read_of_the_holds_keeps_the_wait() {
    let state = folder("read");
    fs::write(state.join("holds.json"), "{}").unwrap();
    let wake = HoldWake::on(&state);
    let reader = {
        let state = state.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            fs::read_to_string(state.join("holds.json")).unwrap();
        })
    };
    let start = Instant::now();
    wake.wait(1);
    let took = start.elapsed();
    reader.join().unwrap();
    let _ = fs::remove_dir_all(&state);
    assert!(took >= Duration::from_secs(1), "took {took:?}");
}
