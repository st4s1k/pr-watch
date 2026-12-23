use prw_dev::reader::lanes::{
    calm, in_release_suite, is_start, lock_wait_for, room_note, since_resume, split, stamp_at,
    start_item, stopped, watched,
};

#[test]
fn stopped_ignores_stop_lines_before_restart_and_reports_silent_death() {
    let mut kept = prw_dev::reader::Kept::default();
    let lines = [
        "2026-12-09 21:02 stopping: could not park",
        "2026-12-09 21:02 started: refactor runner",
        "2026-12-09 21:05 start: Cut look.rs::draw",
    ]
    .map(String::from);
    let s = stopped(&mut kept, &lines).expect("dead runner reports silent death");
    assert!(
        !s.why.contains("could not park") && s.why.contains("ended with no word of its own"),
        "{s:?}"
    );
    let after_code_change = [
        "2026-12-09 21:02 stopping: could not park",
        "2026-12-09 21:03 its code changed: it starts again on the new files",
        "2026-12-09 21:05 start: Fix X",
    ]
    .map(String::from);
    let s2 = stopped(&mut kept, &after_code_change).expect("dead runner after code change");
    assert!(
        !s2.why.contains("could not park") && s2.why.contains("ended with no word of its own"),
        "{s2:?}"
    );
}

#[test]
fn watched_keys_every_worker_by_its_mark() {
    let log = [
        "2026-11-04 10:00 [bugs 2] start: X.",
        "2026-11-04 10:01 [queue 3] start: Y.",
        "2026-11-04 10:02 [refactor 2] start: Z.",
    ]
    .map(String::from);
    let all = watched(&log);
    let of = |key: &str| {
        all.iter()
            .filter(|(k, _)| *k == key)
            .map(|(_, l)| l.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(of("bugs2"), [["2026-11-04 10:00 start: X."]]);
    assert_eq!(of("queue3"), [["2026-11-04 10:01 start: Y."]]);
    assert_eq!(
        of("refactor2"),
        [["2026-11-04 10:02 start: Z."]],
        "once, from the generic key"
    );
    assert!(of("queue")[0].is_empty() && of("bugs")[0].is_empty());
}

#[test]
fn split_gives_each_worker_its_own_lines() {
    let log = [
        "2026-11-04 10:00 [refactor 2] start: an item",
        "2026-11-04 10:01 [refactor] start: another",
        "2026-11-04 10:02 [bugs 2] start: a bug",
    ]
    .map(String::from);
    let lanes = split(&log);
    let of = |key: &str| lanes.iter().find(|(k, _)| *k == key).unwrap().1.clone();
    assert!(of("queue").is_empty(), "not in the feature runner's lines");
    assert_eq!(
        of("refactor"),
        ["2026-11-04 10:01 start: another"],
        "nor in the Refactor runner's"
    );
    assert_eq!(
        of("refactor2"),
        ["2026-11-04 10:00 start: an item"],
        "its own lines are its lane's"
    );
    assert_eq!(of("bugs2"), ["2026-11-04 10:02 start: a bug"]);
    assert_eq!(of("bugs"), Vec::<String>::new());
}

#[test]
fn watched_gives_each_lane_its_lines_the_feature_runner_without_the_watchdogs_and_the_jobs_and_errors_too(
) {
    let log = [
        "2026-11-04 10:00 start: a feature",
        "2026-11-04 10:01 watchdog: looked",
        "2026-11-04 10:02 groom: swept",
        "2026-11-04 10:03 docs sweep: done",
        "2026-11-04 10:04 [tools] start: a tool",
        "2026-11-04 10:05 errors: triaged 2",
    ]
    .map(String::from);
    let lanes = watched(&log);
    let of = |key: &str| lanes.iter().find(|(k, _)| *k == key).unwrap().1.clone();
    assert_eq!(
        of("queue"),
        ["2026-11-04 10:00 start: a feature"],
        "no watchdog, groom or sweep line"
    );
    assert_eq!(of("tools"), ["2026-11-04 10:04 start: a tool"]);
    assert_eq!(of("errors"), ["2026-11-04 10:05 triaged 2"]);
    assert!(of("tests").is_empty() && of("bugs").is_empty());
}

#[test]
fn a_start_line_has_start_right_after_its_stamp_and_lane_tag() {
    for line in [
        "2026-11-26 00:01 start: X",
        "2026-11-26 01:09 [bugs] start: X",
        "2026-11-26 01:09 [queue 2] start: X",
        "2026-11-26 01:09 [bugs] start: X (from its parked build abc1234)",
    ] {
        assert!(is_start(line), "{line}");
        assert_eq!(start_item(line), "X");
    }
    let fold = "2026-11-26 00:33 queue folder: tools: The release does not wait for an item that cannot start: queued → gone (…) by the groom";
    assert!(!is_start(fold));
}

#[test]
fn a_room_note_as_the_last_line_names_the_wait() {
    let note = "Build waits for room: the builds used -0.1 % today. Room about 02:08.";
    let log = ["2026-12-02 01:40 [queue] x".to_string(), note.to_string()];
    assert_eq!(room_note(&log).unwrap().until, "02:08");
    let none = ["Build waits for room: the week is full.".to_string()];
    assert_eq!(room_note(&none).unwrap().until, "");
}

#[test]
fn a_line_after_the_room_note_ends_the_wait() {
    let log = [
        "Build waits for room: Room about 02:08.".to_string(),
        "2026-12-02 02:09 [queue] start: X.".to_string(),
    ];
    assert!(room_note(&log).is_none());
    assert!(room_note(&[]).is_none());
}

fn since(lines: &[&str], queue: bool, log: &[&str]) -> Option<String> {
    let own = lines.iter().map(ToString::to_string).collect::<Vec<_>>();
    let all = log.iter().map(ToString::to_string).collect::<Vec<_>>();
    since_resume(&own, queue, &all).map(|t| t.to_string())
}

fn at(line: &str) -> Option<String> {
    stamp_at(line).map(|t| t.to_string())
}

#[test]
fn since_counts_from_the_resume_after_a_pause() {
    let lines = [
        "2026-12-03 15:36 start: X",
        "2026-12-03 16:12 paused by you: no session starts until Resume",
        "2026-12-04 11:05 resumed: nothing paused, the health check is green",
    ];
    assert_eq!(since(&lines, true, &lines), at("2026-12-04 11:05"));
}

#[test]
fn since_is_the_start_without_a_pause_or_after_a_new_start() {
    let plain = ["2026-12-03 15:36 start: X"];
    assert_eq!(since(&plain, true, &plain), at(plain[0]));
    let again = [
        "2026-12-03 15:36 start: X",
        "2026-12-03 16:12 paused by you",
        "2026-12-04 11:05 resumed: ok",
        "2026-12-04 12:00 start: X",
    ];
    assert_eq!(since(&again, true, &again), at("2026-12-04 12:00"));
}

#[test]
fn since_ignores_an_open_pause_and_the_usage_gate() {
    let open = [
        "2026-12-03 15:36 start: X",
        "2026-12-03 16:12 paused by you",
    ];
    assert_eq!(since(&open, true, &open), at(open[0]));
    let gate = [
        "2026-12-03 15:36 start: X",
        "2026-12-03 16:12 paused by the usage gate",
        "2026-12-03 16:30 resumed: ok",
    ];
    assert_eq!(since(&gate, true, &gate), at(gate[0]));
}

#[test]
fn since_takes_the_top_line_pause_for_every_lane() {
    let own = ["2026-12-03 15:36 start: X"];
    let log = [
        "2026-12-03 15:36 [bugs] start: X",
        "2026-12-03 16:12 paused every runner, by Claude",
        "2026-12-04 11:05 resumed every runner, by Claude",
        "2026-12-04 11:30 [tools] paused the runner, by Claude",
        "2026-12-04 11:40 [tools] resumed the runner, by Claude",
    ];
    assert_eq!(since(&own, false, &log), at("2026-12-04 11:05"));
}

#[test]
fn lock_wait_for_reads_the_waits_for_line() {
    let log = [
        "2026-12-04 23:52   waits for the runner's release suite of a5278c9 (since 23:52), then runs cargo of ac0b3b6".to_string(),
    ];
    assert_eq!(
        lock_wait_for(&log).as_deref(),
        Some("the runner's release suite of a5278c9 (since 23:52)")
    );
    let done = [
        log[0].clone(),
        "2026-12-04 23:55   waited its turn and now runs cargo of ac0b3b6".to_string(),
    ];
    assert_eq!(lock_wait_for(&done), None);
}

#[test]
fn in_release_suite_is_true_while_the_suite_runs() {
    let running = [
        "2026-12-04 23:52   release suite on a5278c9: the full suite on main's head".to_string(),
    ];
    assert!(in_release_suite(&running));
    let again = [
        "2026-12-04 23:52   release suite again on a5278c9: the full suite on main's head"
            .to_string(),
    ];
    assert!(in_release_suite(&again));
    let done = [
        running[0].clone(),
        "2026-12-04 23:58   suite passed on a5278c9: release goes".to_string(),
    ];
    assert!(!in_release_suite(&done));
}

#[test]
fn since_ignores_a_line_shorter_than_a_stamp() {
    let lines = [
        "2026-12-03 15:36 start: X",
        "short line 1",
        "2026-12-03 16:12 paused by you: no session starts until Resume",
        "2026-12-04 11:05 resumed: nothing paused, the health check is green",
    ];
    assert_eq!(since(&lines, true, &lines), at("2026-12-04 11:05"));
}

#[test]
fn split_excludes_watchdog_and_health_lines_from_queue() {
    let log = [
        "2026-12-23 18:07 health: its code changed: it starts again on the new files",
        "2026-12-23 18:08 stopped (STOP file)",
        "2026-12-23 18:08 watchdog: its code changed: it starts again on the new files",
        "2026-12-23 18:09 groom: swept",
        "2026-12-23 18:09 docs sweep: done",
    ]
    .map(String::from);
    let lanes = split(&log);
    let queue = &lanes.iter().find(|(k, _)| *k == "queue").unwrap().1;
    assert_eq!(queue, &["2026-12-23 18:08 stopped (STOP file)"]);
    let mut kept = prw_dev::reader::Kept::default();
    let s = stopped(&mut kept, queue).expect("stopped line found");
    assert!(calm(&s), "{s:?}");
    assert_eq!(s.why, "stopped (STOP file)");
}
