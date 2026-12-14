use prw_dev::cmds::digwait::DigWait;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("prw-digwait-{name}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn dig_start_alone_does_not_end_wait() {
    let dir = temp_dir("start-only");
    let log = dir.join("queue.log");
    fs::write(&log, "2026-12-09 20:00 dig start: slow\n").unwrap();
    let got = DigWait::wait(
        &log,
        "slow",
        Duration::from_millis(40),
        Duration::from_millis(10),
    );
    assert_eq!(got, None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn appended_dig_done_ends_wait_and_returns_line() {
    let dir = temp_dir("done");
    let log = dir.join("queue.log");
    fs::write(&log, "2026-12-09 20:00 dig start: slow\n").unwrap();
    let writer_log = log.clone();
    let handle = thread::spawn(move || {
        thread::sleep(Duration::from_millis(30));
        let mut f = OpenOptions::new().append(true).open(&writer_log).unwrap();
        writeln!(f, "2026-12-09 20:05 dig done: slow").unwrap();
    });
    let got = DigWait::wait(
        &log,
        "slow",
        Duration::from_secs(2),
        Duration::from_millis(10),
    );
    handle.join().unwrap();
    assert_eq!(got.as_deref(), Some("2026-12-09 20:05 dig done: slow"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn parked_and_dropped_end_wait() {
    assert!(DigWait::is_end_line(
        "2026-12-09 20:05 dig parked: slow (no \"## Dig\" after 3 tries)",
        "slow"
    ));
    assert!(DigWait::is_end_line(
        "2026-12-09 20:05 dig dropped: topic slow settled",
        "slow"
    ));
    assert!(DigWait::is_end_line(
        "2026-12-09 20:05 dig dropped: topic slow closed",
        "slow"
    ));
    assert!(DigWait::is_end_line(
        "2026-12-09 20:05 dig dropped: topic slow gone",
        "slow"
    ));
}

#[test]
fn cut_off_does_not_end_wait() {
    assert!(!DigWait::is_end_line(
        "2026-12-09 20:05 dig cut off: slow, again later",
        "slow"
    ));
    assert!(!DigWait::is_end_line(
        "2026-12-09 20:05 dig start: slow",
        "slow"
    ));
}

#[test]
fn empty_or_missing_log_does_not_end_wait() {
    let dir = temp_dir("missing");
    let missing = dir.join("queue.log");
    assert_eq!(
        DigWait::wait(
            &missing,
            "slow",
            Duration::from_millis(30),
            Duration::from_millis(10),
        ),
        None
    );
    fs::write(&missing, "").unwrap();
    assert_eq!(
        DigWait::wait(
            &missing,
            "slow",
            Duration::from_millis(30),
            Duration::from_millis(10),
        ),
        None
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn other_topic_or_older_done_does_not_end_wait() {
    assert!(!DigWait::is_end_line("2026-12-09 20:05 dig done: a", "ab"));
    assert!(!DigWait::is_end_line("2026-12-09 20:05 dig done: ab", "a"));
    assert!(!DigWait::is_end_line(
        "2026-12-09 20:05 dig parked: ab (no \"## Dig\" after 2 tries)",
        "a"
    ));
    assert!(!DigWait::is_end_line(
        "2026-12-09 20:05 dig dropped: topic ab settled",
        "a"
    ));

    let dir = temp_dir("older");
    let log = dir.join("queue.log");
    fs::write(&log, "2026-12-09 19:00 dig done: slow\n").unwrap();
    let got = DigWait::wait(
        &log,
        "slow",
        Duration::from_millis(40),
        Duration::from_millis(10),
    );
    assert_eq!(got, None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn main_exits_nonzero_at_limit_and_2_on_bad_args() {
    let dir = temp_dir("main");
    let tools = dir.join("dev");
    fs::create_dir_all(tools.join("state")).unwrap();
    fs::write(
        tools.join("state/queue.log"),
        "2026-12-09 20:00 dig start: slow\n",
    )
    .unwrap();
    assert_eq!(
        DigWait::main(&tools, &["slow".into(), "--minutes".into(), "0".into()]),
        1
    );
    assert_eq!(DigWait::main(&tools, &[]), 2);
    assert_eq!(
        DigWait::main(&tools, &["slow".into(), "--minutes".into(), "bad".into()]),
        2
    );
    let _ = fs::remove_dir_all(&dir);
}
