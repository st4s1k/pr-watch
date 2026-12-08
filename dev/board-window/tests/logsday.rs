use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::control::logs::{DaySpans, LogDay};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

fn now() -> Zoned {
    date(2026, 10, 29)
        .at(12, 0, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}

fn tools(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("logsday-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("state")).unwrap();
    dir
}

fn aged(file: &Path, text: &str, days: u64) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
    let at = SystemTime::from(now().timestamp()) - Duration::from_secs(days * 86400);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    all.sort();
    all
}

fn said(tools: &Path) -> String {
    fs::read_to_string(tools.join("state/queue.log")).unwrap_or_default()
}

#[test]
fn yesterdays_log_moves_and_the_log_is_there_again_empty() {
    let t = tools("move");
    aged(&t.join("state/queue.log"), "old line\n", 1);
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    assert_eq!(
        fs::read_to_string(t.join("state/archive/queue-2026-10-28.log")).unwrap(),
        "old line\n"
    );
    let log = said(&t);
    assert!(
        log.contains("logs: moved 1 to archive, removed 0 old files"),
        "{log}"
    );
    assert_eq!(
        log.lines().count(),
        1,
        "the log is there again, with only that line in it"
    );
    assert_eq!(
        fs::read_to_string(t.join("state/.logs-day")).unwrap(),
        "2026-10-29\n"
    );
}

#[test]
fn a_plain_archive_is_zipped_the_day_after_and_a_second_member_is_read() {
    let t = tools("zip");
    fs::create_dir_all(t.join("state/archive")).unwrap();
    fs::write(t.join("state/archive/queue-2026-10-27.log"), "one\n").unwrap();
    fs::write(t.join("state/archive/boot-2026-10-27.log"), "boot\n").unwrap();
    let zero = t.join("zero.txt");
    fs::write(&zero, "zero\n").unwrap();
    let zipped = Command::new("/usr/bin/gzip")
        .arg("-c")
        .arg(&zero)
        .output()
        .unwrap()
        .stdout;
    fs::write(t.join("state/archive/queue-2026-10-27.log.gz"), zipped).unwrap();
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    assert_eq!(
        names(&t.join("state/archive")),
        ["boot-2026-10-27.log.gz", "queue-2026-10-27.log.gz"]
    );
    let out = Command::new("/usr/bin/gzip")
        .arg("-dc")
        .arg(t.join("state/archive/queue-2026-10-27.log.gz"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "zero\none\n");
}

#[test]
fn archives_past_the_keep_days_go() {
    let t = tools("keep");
    let archive = t.join("state/archive");
    fs::create_dir_all(&archive).unwrap();
    for day in ["2026-10-20", "2026-10-21", "2026-10-22"] {
        fs::write(archive.join(format!("queue-{day}.log.gz")), "x").unwrap();
    }
    for day in ["2026-10-21", "2026-10-22"] {
        fs::write(archive.join(format!("trace-{day}.log.gz")), "x").unwrap();
    }
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    assert_eq!(
        names(&archive),
        ["queue-2026-10-22.log.gz", "trace-2026-10-22.log.gz"],
        "8 days old goes with keep 7, 7 days old stays"
    );
    assert!(said(&t).contains("removed 3 old files"), "{}", said(&t));
    let t = tools("keep-10");
    let archive = t.join("state/archive");
    fs::create_dir_all(&archive).unwrap();
    fs::write(archive.join("queue-2026-10-21.log.gz"), "x").unwrap();
    fs::write(t.join("state/sessions.json"), "{\"keepLogsDays\": 10}").unwrap();
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    assert_eq!(
        names(&archive),
        ["queue-2026-10-21.log.gz"],
        "keepLogsDays 10 keeps 8 days"
    );
}

#[test]
fn a_second_call_the_same_day_changes_nothing() {
    let t = tools("twice");
    aged(&t.join("state/queue.log"), "old line\n", 1);
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    fs::write(t.join("state/queue.log"), "today\n").unwrap();
    let before = said(&t);
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    assert_eq!(
        fs::read_to_string(t.join("state/queue.log")).unwrap(),
        "today\n"
    );
    assert_eq!(said(&t), before);
    assert_eq!(names(&t.join("state/archive")), ["queue-2026-10-28.log"]);
}

#[test]
fn old_session_files_go_and_a_txt_sid_stays_28_days() {
    let t = tools("sessions");
    let s = t.join("sessions");
    aged(&s.join("a/old.txt"), "x", 8);
    aged(&s.join("a/new.txt"), "x", 6);
    aged(&s.join("b/c/gone.log"), "x", 10);
    aged(&s.join("ten.txt.sid"), "x", 10);
    aged(&s.join("thirty.txt.sid"), "x", 30);
    LogDay {
        tools: &t,
        now: &now(),
    }
    .rotate()
    .unwrap();
    assert_eq!(
        names(&s),
        ["a", "ten.txt.sid"],
        "the folder b with nothing left goes too"
    );
    assert_eq!(names(&s.join("a")), ["new.txt"]);
    assert!(said(&t).contains("removed 3 old files"), "{}", said(&t));
}

#[test]
fn the_trace_moves_with_the_logs_and_its_text_is_handed_over() {
    let t = tools("trace");
    aged(&t.join("state/trace.log"), "a span\n", 1);
    let rotate = || {
        LogDay {
            tools: &t,
            now: &now(),
        }
        .rotate()
        .unwrap()
    };
    assert_eq!(
        rotate(),
        Some(DaySpans {
            day: "2026-10-28".into(),
            text: "a span\n".into()
        })
    );
    assert_eq!(names(&t.join("state/archive")), ["trace-2026-10-28.log"]);
    assert_eq!(
        fs::read_to_string(t.join("state/trace.log")).unwrap(),
        "",
        "the trace is there again, empty"
    );
    assert_eq!(rotate(), None, "once a day");
}
