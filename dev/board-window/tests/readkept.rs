// The reader keeps files in memory and reads one again only when it changes; queue.log is read with its archive days, a
// day gzipped included. Made-up state folders, no real state and no window.
mod common;
use common::World;
use prw_dev::reader::log::PastLog;
use prw_dev::reader::{Kept, Moment};
use serde_json::json;
use std::fs;
use std::process::Command;

fn put(w: &World, name: &str, text: &str) {
    fs::write(w.path().join("state").join(name), text).unwrap();
}

#[test]
fn a_file_is_read_again_only_when_it_changes() {
    let w = World::new("reader-kept");
    put(&w, "sessions.json", r#"{"bugs": {"workflows": true}}"#);
    let mut kept = Kept::default();
    let mut read = json!({});
    let home = w.path().join("home"); // not the real one: Claude Code may write its .claude.json any time
    let claude = home.join(".claude");
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(&mut kept, &mut read);
    let first = kept.reads;
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(&mut kept, &mut read);
    assert_eq!(kept.reads, first, "nothing changed: nothing read");
    put(
        &w,
        "sessions.json",
        r#"{"bugs": {"workflows": false, "x": 1}}"#,
    );
    Moment::now(w.path())
        .in_claude(&home, &claude)
        .overlay(&mut kept, &mut read);
    assert_eq!(kept.reads, first + 1);
    assert_eq!(read["settings"]["lanes"]["bugs"]["workflows"], false);
}

#[test]
fn queue_log_with_its_archive_days() {
    let w = World::new("reader-log");
    let state = w.path().join("state");
    let archive = state.join("archive");
    fs::create_dir_all(&archive).unwrap();
    fs::write(state.join("queue.log"), "today 1\r\ntoday 2\n").unwrap();
    fs::write(archive.join("queue-2026-10-29.log"), "yesterday\n").unwrap();
    fs::write(archive.join("queue-2026-10-20.log"), "too old\n").unwrap();
    fs::write(archive.join("live-2026-10-29.log"), "another log\n").unwrap();
    let zipped = archive.join("queue-2026-10-28.log");
    fs::write(&zipped, "two days ago\nsecond\n").unwrap();
    assert!(Command::new("gzip")
        .arg(&zipped)
        .status()
        .unwrap()
        .success());
    let mut kept = Kept::default();
    let path = state.join("queue.log");
    let want = ["two days ago", "second", "yesterday", "today 1", "today 2"];
    assert_eq!(PastLog { path: &path }.lines(&mut kept, "2026-10-30"), want);
    let first = kept.reads;
    assert_eq!(PastLog { path: &path }.lines(&mut kept, "2026-10-30"), want);
    assert_eq!(
        kept.reads, first,
        "nothing changed: nothing read, nothing unzipped"
    );
}
