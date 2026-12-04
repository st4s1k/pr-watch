use super::{room_note, split, watched};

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
    use super::super::lanes::{is_start, start_item};
    for line in [
        "2026-11-26 00:01 start: X",
        "2026-11-26 01:09 [bugs] start: X",
        "2026-11-26 01:09 [queue 2] start: X",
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
