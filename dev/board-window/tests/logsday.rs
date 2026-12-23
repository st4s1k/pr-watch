use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::control::agyconversations::AgyConversations;
use prw_dev::control::logs::LogDay;
use std::fs;
use std::os::unix::fs::PermissionsExt;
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

fn rotate_with(tools: &Path, agy: &AgyConversations) -> Option<String> {
    LogDay {
        tools,
        now: &now(),
        agy,
    }
    .rotate()
    .unwrap()
}

fn rotate(tools: &Path) -> Option<String> {
    let none = AgyConversations {
        program: None,
        brain: tools.join("no-agy/brain"),
        limit: Duration::from_secs(1),
    };
    rotate_with(tools, &none)
}

#[test]
fn yesterdays_log_moves_and_the_log_is_there_again_empty() {
    let t = tools("move");
    aged(&t.join("state/queue.log"), "old line\n", 1);
    rotate(&t);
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
    rotate(&t);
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
    rotate(&t);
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
    rotate(&t);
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
    rotate(&t);
    fs::write(t.join("state/queue.log"), "today\n").unwrap();
    let before = said(&t);
    rotate(&t);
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
    rotate(&t);
    assert_eq!(
        names(&s),
        ["a", "ten.txt.sid"],
        "the folder b with nothing left goes too"
    );
    assert_eq!(names(&s.join("a")), ["new.txt"]);
    assert!(said(&t).contains("removed 3 old files"), "{}", said(&t));
}

#[test]
fn the_trace_moves_with_the_logs_and_its_day_is_handed_over() {
    let t = tools("trace");
    aged(&t.join("state/trace.log"), "a span\n", 1);
    assert_eq!(rotate(&t).as_deref(), Some("2026-10-28"));
    assert_eq!(names(&t.join("state/archive")), ["trace-2026-10-28.log"]);
    assert_eq!(
        fs::read_to_string(t.join("state/trace.log")).unwrap(),
        "",
        "the trace is there again, empty"
    );
    assert_eq!(rotate(&t), None, "once a day");
}

struct FakeAgy {
    tools: PathBuf,
    agy: AgyConversations,
}

impl FakeAgy {
    fn new(name: &str, then: &str) -> Self {
        let tools = tools(name);
        let program = tools.join("agy");
        let asked = tools.join("asked");
        fs::write(
            &program,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\n{then}\n", asked.display()),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let agy = AgyConversations {
            program: Some(program),
            brain: tools.join("antigravity-cli/brain"),
            limit: Duration::from_secs(20),
        };
        Self { tools, agy }
    }

    fn conversation(&self, id: &str) {
        aged(&self.agy.brain.join(id).join("transcript"), "x", 40);
        self.written(&format!("{id}.db"), 40);
    }

    fn written(&self, file: &str, days: u64) {
        let saved = self.tools.join("antigravity-cli/conversations");
        aged(&saved.join(file), "x", days);
    }

    fn session(&self, stamp: &str, id: &str, days: u64) {
        aged(
            &self.tools.join(format!("sessions/{stamp}-build.txt.sid")),
            &format!("{id}\n"),
            days,
        );
    }

    fn rotate(&self) {
        rotate_with(&self.tools, &self.agy);
    }

    fn asked(&self) -> String {
        fs::read_to_string(self.tools.join("asked")).unwrap_or_default()
    }

    fn brains(&self) -> Vec<String> {
        names(&self.agy.brain)
    }
}

#[test]
fn a_runners_agy_conversation_goes_after_14_days() {
    let f = FakeAgy::new("agy-old", "exit 0");
    for (stamp, id, days) in [
        ("a", "conv-15", 15),
        ("b", "conv-14", 14),
        ("c", "conv-13", 13),
    ] {
        f.conversation(id);
        f.session(stamp, id, days);
    }
    f.rotate();
    assert_eq!(f.asked(), "conversations clean --yes conv-15\n");
    assert_eq!(f.brains(), ["conv-13", "conv-14"]);
    let log = said(&f.tools);
    assert!(
        log.contains("logs: moved 0 to archive, removed 0 old files, 1 agy conversations"),
        "{log}"
    );
}

#[test]
fn a_conversation_the_runner_did_not_start_stays_however_old() {
    let f = FakeAgy::new("agy-own", "exit 0");
    f.conversation("conv-mine");
    f.conversation("conv-runner");
    f.session("a", "conv-runner", 15);
    f.rotate();
    assert_eq!(f.asked(), "conversations clean --yes conv-runner\n");
    assert_eq!(f.brains(), ["conv-mine"]);
}

#[test]
fn a_claude_sessions_id_is_never_named_to_agy() {
    let f = FakeAgy::new("agy-claude", "exit 0");
    f.conversation("conv-mine");
    f.session("a", "claude-uuid", 15);
    f.rotate();
    assert_eq!(f.asked(), "");
    assert!(
        said(&f.tools).ends_with("removed 0 old files\n"),
        "{}",
        said(&f.tools)
    );
}

#[test]
fn an_old_conversation_a_newer_session_goes_on_with_stays() {
    let f = FakeAgy::new("agy-resumed", "exit 0");
    f.conversation("conv-resumed");
    f.session("a", "conv-resumed", 20);
    f.session("b", "conv-resumed", 2);
    f.rotate();
    assert_eq!(f.asked(), "");
    assert_eq!(f.brains(), ["conv-resumed"]);
}

#[test]
fn an_old_conversation_written_to_outside_the_runner_stays() {
    for file in ["conv-used.db", "conv-used.db-wal"] {
        let f = FakeAgy::new(&format!("agy-used-{file}"), "exit 0");
        f.conversation("conv-used");
        f.written(file, 2);
        f.session("a", "conv-used", 20);
        f.rotate();
        assert_eq!(f.asked(), "", "{file}");
        assert_eq!(f.brains(), ["conv-used"], "{file}");
    }
}

#[test]
fn an_old_write_ahead_file_keeps_nothing() {
    let f = FakeAgy::new("agy-old-wal", "exit 0");
    f.conversation("conv-old");
    f.written("conv-old.db-wal", 15);
    f.session("a", "conv-old", 20);
    f.rotate();
    assert_eq!(f.asked(), "conversations clean --yes conv-old\n");
    assert_eq!(f.brains(), Vec::<String>::new());
}

#[test]
fn a_sessions_folder_that_cannot_be_read_stops_the_clean() {
    let f = FakeAgy::new("agy-locked", "exit 0");
    f.conversation("conv-old");
    f.session("a", "conv-old", 20);
    f.session("locked/b", "conv-old", 2);
    let locked = f.tools.join("sessions/locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let root_reads_it_anyway = fs::read_dir(&locked).is_ok();
    f.rotate();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(f.asked(), "");
    assert_eq!(f.brains(), ["conv-old"]);
    if root_reads_it_anyway {
        return;
    }
    let log = said(&f.tools);
    let why = format!("logs: a clean-up failed: {}", locked.display());
    assert!(log.contains(&why), "{log}");
}

#[test]
fn a_clean_agy_refuses_keeps_the_folders_and_the_other_steps_run() {
    let f = FakeAgy::new("agy-fails", "echo 'Error: the store is locked' >&2\nexit 1");
    f.conversation("conv-old");
    f.session("a", "conv-old", 15);
    aged(&f.tools.join("sessions/old.txt"), "x", 8);
    aged(
        &f.tools.join("state/archive/queue-2026-10-01.log.gz"),
        "x",
        28,
    );
    f.rotate();
    assert_eq!(f.brains(), ["conv-old"]);
    let log = said(&f.tools);
    assert!(log.contains("Error: the store is locked"), "{log}");
    assert!(log.ends_with("removed 2 old files\n"), "{log}");
    assert_eq!(names(&f.tools.join("sessions")), ["a-build.txt.sid"]);
}

#[test]
fn a_hung_agy_is_ended_at_its_limit_and_no_folder_goes() {
    let mut f = FakeAgy::new("agy-hangs", "exec sleep 60");
    f.agy.limit = Duration::from_millis(500);
    f.conversation("conv-old");
    f.session("a", "conv-old", 15);
    f.rotate();
    assert_eq!(f.brains(), ["conv-old"]);
    let log = said(&f.tools);
    assert!(log.contains("agy did not answer"), "{log}");
}

#[test]
fn agy_is_asked_for_at_most_500_conversations_at_once() {
    let f = FakeAgy::new("agy-lots", "exit 0");
    for n in 0..=500 {
        let id = format!("conv-{n:03}");
        f.conversation(&id);
        f.session(&format!("{n:03}"), &id, 15);
    }
    f.rotate();
    let asked: Vec<usize> = f
        .asked()
        .lines()
        .map(|l| l.matches("conv-").count())
        .collect();
    assert_eq!(asked, [500, 1]);
    assert_eq!(f.brains(), Vec::<String>::new());
}

#[test]
fn a_folder_left_behind_by_a_deleted_conversation_goes_without_asking_agy() {
    let f = FakeAgy::new("agy-leftover", "exit 1");
    aged(&f.agy.brain.join("conv-old/transcript"), "x", 40);
    f.session("a", "conv-old", 15);
    f.rotate();
    assert_eq!(f.asked(), "");
    assert_eq!(f.brains(), Vec::<String>::new());
}

#[test]
fn without_agy_installed_nothing_runs_and_nothing_is_said() {
    let mut f = FakeAgy::new("agy-none", "exit 0");
    f.agy.program = None;
    f.conversation("conv-old");
    f.session("a", "conv-old", 15);
    f.rotate();
    assert_eq!(f.brains(), ["conv-old"]);
    assert_eq!(said(&f.tools).lines().count(), 1, "{}", said(&f.tools));
    assert!(said(&f.tools).ends_with("removed 0 old files\n"));
}

#[test]
fn old_temp_files_in_state_and_usage_go_at_the_daily_clean_up() {
    let t = tools("tmp-old");
    aged(&t.join("state/.usage-x.json.123.0.tmp"), "x", 2);
    aged(&t.join("state/old.json.99.tmp"), "x", 2);
    aged(&t.join("usage/.usage-cache.json.123.4.tmp"), "x", 2);
    rotate(&t);
    assert!(!t.join("state/.usage-x.json.123.0.tmp").exists());
    assert!(!t.join("state/old.json.99.tmp").exists());
    assert!(!t.join("usage/.usage-cache.json.123.4.tmp").exists());
    let log = said(&t);
    assert!(log.contains("removed 3 old files"), "{log}");
}

#[test]
fn recent_temp_files_non_temp_files_folders_and_nested_temp_files_stay() {
    let t = tools("tmp-keep");
    aged(&t.join("state/.fresh.json.1.0.tmp"), "x", 1);
    aged(&t.join("state/holds.json"), "x", 40);
    fs::create_dir_all(t.join("state/x.tmp")).unwrap();
    aged(&t.join("state/sub/nested.tmp"), "x", 2);
    rotate(&t);
    assert!(t.join("state/.fresh.json.1.0.tmp").exists());
    assert!(t.join("state/holds.json").exists());
    assert!(t.join("state/x.tmp").is_dir());
    assert!(t.join("state/sub/nested.tmp").exists());
    let log = said(&t);
    assert!(log.contains("removed 0 old files"), "{log}");
}
