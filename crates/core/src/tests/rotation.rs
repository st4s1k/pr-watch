use std::fs::OpenOptions;

use super::*;
use crate::log::{ACTIONS, DASHBOARD, EVENTS};

fn state_with_spans(name: &str, text: &str) -> StateDir {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-{name}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.archive()).unwrap();
    std::fs::write(state.log(SPANS), text).unwrap();
    state
}

#[test]
fn rotate_reads_the_spans_day_just_before_the_move() {
    let state = state_with_spans(
        "spans-day",
        "2026-12-07T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n\
         2026-12-07T10:00:05Z {\"ms\":60.0,\"span\":\"github.call\"}\n",
    );
    std::fs::write(
        state.archive().join("spans-2026-12-06.log.gz"),
        "2026-12-06T10:00:00Z {\"ms\":1.0,\"span\":\"github.call\"}\n",
    )
    .unwrap();
    let now = clock::parse("2026-12-09").unwrap();
    let rotated = Rotation::new(&state, 7, now).run();
    let day = rotated.spans.expect("the day's spans were read");
    assert_eq!(day.day.as_deref(), Some("2026-12-07"));
    assert_eq!(day.spans.len(), 1);
    assert_eq!(day.spans[0].count, 2, "the archive's lines do not count");
    assert!(!state.log(SPANS).exists());
    assert!(state.archive().join("spans-2026-12-07.log.gz").exists());
}

#[test]
fn a_spans_file_of_today_is_not_read_or_moved() {
    let state = state_with_spans(
        "spans-today",
        "2026-12-09T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n",
    );
    let now = clock::parse("2026-12-09").unwrap() + 3600;
    let rotated = Rotation::new(&state, 7, now).run();
    assert!(rotated.spans.is_none());
    assert!(state.log(SPANS).exists());
}

#[test]
fn the_8th_day_s_spans_archive_goes() {
    let state = state_with_spans("spans-old", "");
    for day in ["2026-12-01", "2026-12-02"] {
        std::fs::write(state.archive().join(format!("spans-{day}.log.gz")), "x").unwrap();
    }
    let now = clock::parse("2026-12-09").unwrap();
    let rotated = Rotation::new(&state, 7, now).run();
    assert_eq!(rotated.deleted, 1);
    assert!(!state.archive().join("spans-2026-12-01.log.gz").exists());
    assert!(state.archive().join("spans-2026-12-02.log.gz").exists());
}

fn rotated_at_noon_of_the_9th(test: &str, text: &[u8], changed: &str) -> (StateDir, Rotated) {
    let state = StateDir::new(prw_types::fresh_dir(&format!("prw-log-{test}")));
    std::fs::create_dir_all(state.logs()).unwrap();
    let path = state.log(DASHBOARD);
    std::fs::write(&path, text).unwrap();
    let changed = u64::try_from(clock::parse(changed).unwrap()).unwrap();
    let file = OpenOptions::new().append(true).open(&path).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(changed))
        .unwrap();
    let noon = clock::parse("2026-12-09T12:00:00Z").unwrap();
    let rotated = Rotation::new(&state, 7, noon).run();
    (state, rotated)
}

fn assert_put_away_under(day: &str, state: &StateDir, rotated: &Rotated) {
    assert_eq!(rotated.archived, 1);
    assert!(!state.log(DASHBOARD).exists());
    let archive = state.archive().join(format!("{DASHBOARD}-{day}.log.gz"));
    assert!(archive.exists(), "{}", archive.display());
}

fn assert_stays(state: &StateDir, rotated: &Rotated) {
    assert_eq!(rotated.archived, 0);
    assert!(state.log(DASHBOARD).exists());
}

#[test]
fn a_log_goes_by_its_first_dated_line_when_older_lines_have_no_date() {
    let (state, rotated) = rotated_at_noon_of_the_9th(
        "undated-then-yesterday",
        b"Quit: app stopped\n2026-12-08T10:00:00Z x\n2026-12-09T10:00:00Z y\n",
        "2026-12-09T10:00:00Z",
    );
    assert_put_away_under("2026-12-08", &state, &rotated);
}

#[test]
fn a_log_whose_first_dated_line_is_of_today_stays() {
    let (state, rotated) = rotated_at_noon_of_the_9th(
        "undated-then-today",
        b"Quit: app stopped\n2026-12-09T10:00:00Z x\n",
        "2026-12-08T10:00:00Z",
    );
    assert_stays(&state, &rotated);
}

#[test]
fn a_log_with_no_date_goes_by_the_day_of_its_last_change() {
    let text = b"Quit: app stopped\nrelaunch failed\n";
    let (state, rotated) =
        rotated_at_noon_of_the_9th("undated-yesterday", text, "2026-12-08T10:00:00Z");
    assert_put_away_under("2026-12-08", &state, &rotated);
    let (state, rotated) =
        rotated_at_noon_of_the_9th("undated-today", text, "2026-12-09T10:00:00Z");
    assert_stays(&state, &rotated);
}

#[test]
fn a_log_with_bytes_that_are_no_utf8_is_put_away() {
    let (state, rotated) = rotated_at_noon_of_the_9th(
        "no-utf8",
        b"Quit: \xff\xfe\n2026-12-08T10:00:00Z x\n",
        "2026-12-09T10:00:00Z",
    );
    assert_put_away_under("2026-12-08", &state, &rotated);
}

#[test]
fn an_empty_log_has_nothing_to_put_away() {
    let (state, rotated) = rotated_at_noon_of_the_9th("empty", b"", "2026-12-08T10:00:00Z");
    assert_stays(&state, &rotated);
}

#[test]
fn a_spans_line_that_is_no_utf8_does_not_hide_the_day_s_other_spans() {
    let state = state_with_spans("spans-no-utf8", "");
    std::fs::write(
        state.log(SPANS),
        b"\xff\n2026-12-07T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n",
    )
    .unwrap();
    let now = clock::parse("2026-12-09").unwrap();
    let day = Rotation::new(&state, 7, now).run().spans;
    let day = day.expect("the day's spans were read");
    assert_eq!(day.day.as_deref(), Some("2026-12-07"));
    assert_eq!(day.spans.len(), 1);
    assert_eq!(day.spans[0].count, 1);
}

struct Sandbox {
    state: StateDir,
}

const NOON_OF_THE_9TH: &str = "2026-12-09T12:00:00Z";

impl Sandbox {
    fn new(test: &str) -> Sandbox {
        let state = StateDir::new(prw_types::fresh_dir(&format!("prw-rotation-{test}")));
        std::fs::create_dir_all(state.archive()).unwrap();
        Sandbox { state }
    }

    fn rotation(&self) -> Rotation<'_> {
        Rotation::new(&self.state, 7, clock::parse(NOON_OF_THE_9TH).unwrap())
    }

    fn write_part(&self, name: &str, day: &str, text: &str) {
        let part = self.state.archive().join(format!("{name}-{day}.part"));
        std::fs::write(part, text).unwrap();
    }

    fn archived(&self, name: &str, day: &str) -> String {
        ArchivedDay::new(&self.state.archive(), name, day)
            .text()
            .unwrap()
    }

    fn parts(&self) -> Vec<String> {
        std::fs::read_dir(self.state.archive())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| !name.ends_with(".log.gz"))
            .collect()
    }

    fn failed(rotated: &Rotated) -> Vec<&Path> {
        rotated
            .failed
            .iter()
            .map(|one| one.path.as_path())
            .collect()
    }
}

#[test]
fn a_part_a_stop_left_behind_is_archived_at_the_next_rotation() {
    let sandbox = Sandbox::new("part-left");
    sandbox.write_part(EVENTS, "2026-12-08", "2026-12-08T10:00:00Z a\n");
    let rotated = sandbox.rotation().run();
    assert_eq!(rotated.archived, 1);
    assert_eq!(
        sandbox.archived(EVENTS, "2026-12-08"),
        "2026-12-08T10:00:00Z a\n"
    );
    assert_eq!(sandbox.parts(), [""; 0]);
}

#[test]
fn a_part_left_behind_comes_after_the_older_lines_of_its_day() {
    let sandbox = Sandbox::new("part-after");
    sandbox.write_part(EVENTS, "2026-12-08", "2026-12-08T10:00:00Z a\n");
    sandbox.rotation().run();
    sandbox.write_part(EVENTS, "2026-12-08", "2026-12-08T11:00:00Z b\n");
    sandbox.rotation().run();
    assert_eq!(
        sandbox.archived(EVENTS, "2026-12-08"),
        "2026-12-08T10:00:00Z a\n2026-12-08T11:00:00Z b\n"
    );
    assert_eq!(sandbox.parts(), [""; 0]);
}

#[test]
fn a_part_of_the_spans_log_left_behind_gives_its_day_s_summary() {
    let sandbox = Sandbox::new("part-spans");
    let line = |day: &str| format!("{day}T10:00:00Z {{\"ms\":40.0,\"span\":\"github.call\"}}\n");
    sandbox.write_part(SPANS, "2026-12-08", &line("2026-12-08"));
    let spans = sandbox.rotation().run().spans.unwrap();
    assert_eq!(spans.day.as_deref(), Some("2026-12-08"));
    assert_eq!(spans.spans[0].count, 1);
}

#[test]
fn of_two_spans_days_the_summary_is_the_newer_one_s_in_any_order() {
    let sandbox = Sandbox::new("two-spans-days");
    for days in [["2026-12-07", "2026-12-08"], ["2026-12-08", "2026-12-07"]] {
        let mut rotation = sandbox.rotation();
        for day in days {
            rotation.keep_newest(SpanDay::read(day, ""));
        }
        let kept = rotation.done.spans.unwrap();
        assert_eq!(kept.day.as_deref(), Some("2026-12-08"));
    }
}

#[test]
fn a_log_that_could_not_be_packed_is_archived_at_the_next_try() {
    let sandbox = Sandbox::new("pack-fails");
    let blocked = sandbox.state.archive().join("events-2026-12-08.log.gz");
    std::fs::create_dir_all(blocked.join("in-the-way")).unwrap();
    std::fs::write(sandbox.state.log(EVENTS), "2026-12-08T10:00:00Z a\n").unwrap();

    let rotated = sandbox.rotation().run();
    assert_eq!(Sandbox::failed(&rotated), [sandbox.state.log(EVENTS)]);
    assert_eq!(sandbox.parts(), ["events-2026-12-08.part"]);

    std::fs::write(sandbox.state.log(EVENTS), "2026-12-08T11:00:00Z b\n").unwrap();
    let rotated = sandbox.rotation().run();
    assert_eq!(rotated.failed.len(), 2, "{:?}", rotated.failed);
    assert!(
        sandbox.state.log(EVENTS).exists(),
        "a later log never takes the place of a part that waits"
    );

    std::fs::remove_dir_all(&blocked).unwrap();
    let rotated = sandbox.rotation().run();
    assert!(rotated.failed.is_empty(), "{:?}", rotated.failed);
    assert_eq!(
        sandbox.archived(EVENTS, "2026-12-08"),
        "2026-12-08T10:00:00Z a\n2026-12-08T11:00:00Z b\n"
    );
    assert_eq!(sandbox.parts(), [""; 0]);
}

#[test]
fn a_log_that_cannot_be_read_stops_no_other_log_and_no_deletion() {
    let sandbox = Sandbox::new("one-fails");
    let bad = sandbox.state.log("x");
    std::fs::create_dir_all(bad.join("inside")).unwrap();
    std::fs::write(sandbox.state.log(EVENTS), "2026-12-08T10:00:00Z a\n").unwrap();
    std::fs::write(
        sandbox.state.log(SPANS),
        "2026-12-08T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n",
    )
    .unwrap();
    let expired = sandbox.state.archive().join("events-2026-12-01.log.gz");
    std::fs::write(&expired, "x").unwrap();

    let rotated = sandbox.rotation().run();
    assert_eq!((rotated.archived, rotated.deleted), (2, 1));
    assert_eq!(
        sandbox.archived(EVENTS, "2026-12-08"),
        "2026-12-08T10:00:00Z a\n"
    );
    assert!(!expired.exists());
    assert_eq!(Sandbox::failed(&rotated), [bad.as_path()]);
    assert!(rotated.spans.is_some());

    let said = rotated.reply("logs rotate: 2 archived").unwrap_err().line;
    let start = format!("logs rotate: 2 archived; failed: {}: ", bad.display());
    assert!(said.starts_with(&start), "{said}");
}

#[test]
fn a_logs_folder_that_is_not_there_has_nothing_to_put_away() {
    let state = StateDir::new(prw_types::fresh_dir("prw-rotation-no-logs"));
    let now = clock::parse(NOON_OF_THE_9TH).unwrap();
    let rotated = Rotation::new(&state, 7, now).run();
    assert!(rotated.failed.is_empty(), "{:?}", rotated.failed);
    assert!(!state.logs().exists());
}

#[test]
fn an_archive_folder_that_cannot_be_read_is_a_failure() {
    let state = StateDir::new(prw_types::fresh_dir("prw-rotation-bad-archive"));
    std::fs::create_dir_all(state.logs()).unwrap();
    std::fs::write(state.archive(), "a file").unwrap();
    let now = clock::parse(NOON_OF_THE_9TH).unwrap();
    let rotated = Rotation::new(&state, 7, now).run();
    assert_eq!(
        Sandbox::failed(&rotated),
        [state.archive(), state.archive()]
    );
}

#[test]
fn a_log_gone_since_the_listing_is_nothing_to_do() {
    let sandbox = Sandbox::new("log-gone");
    let gone = sandbox.state.log(EVENTS);
    let mut rotation = sandbox.rotation();
    rotation
        .put_away(&gone, &sandbox.state.archive())
        .expect("nothing to do");
    assert_eq!(rotation.done.archived, 0);
}

#[test]
fn a_rotation_waits_for_the_one_that_runs_and_loses_no_line() {
    let sandbox = Sandbox::new("two-runs");
    let log = sandbox.state.log(ACTIONS);
    std::fs::write(&log, "2026-12-08T10:00:00Z a\n").unwrap();
    let other_run = FileLock::wait(&sandbox.state.rotate_lock()).unwrap();
    let both_run = std::sync::Barrier::new(2);
    let rotated = std::thread::scope(|scope| {
        let rotation = sandbox.rotation();
        let second = scope.spawn(|| {
            both_run.wait();
            rotation.run()
        });
        both_run.wait();
        for hour in 11..20 {
            crate::log::append(&log, &format!("2026-12-08T{hour}:00:00Z b\n"));
        }
        drop(other_run);
        second.join().unwrap()
    });
    assert!(rotated.failed.is_empty(), "{:?}", rotated.failed);
    let archived = sandbox.archived(ACTIONS, "2026-12-08");
    assert_eq!(archived.lines().count(), 10, "{archived}");
    assert!(!log.exists());
}
