// The note-time rule of the dev session's guard (src/guard.rs): a note written into dev/topics/ or dev/memory/ with a
// time more than 5 minutes later than the clock is refused. The cases are the seven of 2026-11-05 and 2026-11-06, each with the clock of its call.
use jiff::civil::{datetime, DateTime};
use prw_dev::guard::Guard;
use serde_json::{json, Value};

fn at(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> DateTime {
    datetime(y, mo, d, h, mi, 0, 0)
}

fn bash(cmd: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": cmd}})
}

// the dev chat's habit: run `date` and append the note in one heredoc
fn append(file: &str, note: &str) -> Value {
    bash(&format!("date; cat >> dev/{file} <<'EOF'\n\n{note}\nEOF"))
}

fn blocked(hook: &Value, now: DateTime, time: &str, clock: &str) {
    let reason =
        Guard::refusal_at(hook, now).unwrap_or_else(|| panic!("{time} at {clock} was allowed"));
    let want = format!("{time} is later than now ({clock}): run date in a call of its own, then write the note with the time it printed.");
    assert_eq!(reason, want);
}

#[test]
fn a_heading_time_ahead_of_the_clock_is_refused() {
    let note = append(
        "topics/fixing-not-freed.md",
        "## Notes from the chat (2026-11-05 22:27)\n\nThe cause.",
    );
    blocked(&note, at(2026, 11, 5, 22, 20), "2026-11-05 22:27", "22:20");
}

#[test]
fn a_bullet_time_ahead_of_the_clock_is_refused() {
    let t = "topics/fixing-not-freed.md";
    blocked(
        &append(t, "- 22:32, correction to the dig"),
        at(2026, 11, 5, 22, 25),
        "22:32",
        "22:25",
    );
    blocked(
        &append(t, "- 23:00. The cause of the stall"),
        at(2026, 11, 5, 22, 50),
        "23:00",
        "22:50",
    );
    blocked(
        &append(t, "- 23:56. Flow watch, 23:49"),
        at(2026, 11, 5, 23, 45),
        "23:56",
        "23:45",
    );
    blocked(
        &append(t, "- 00:18. Throw away now sends the PR on"),
        at(2026, 11, 6, 0, 10),
        "00:18",
        "00:10",
    );
}

#[test]
fn a_dated_bullet_after_midnight_is_refused() {
    let note = append(
        "topics/rust-item-folds.md",
        "- 00:07 (2026-11-06). The rebase port",
    );
    blocked(&note, at(2026, 11, 5, 23, 55), "2026-11-06 00:07", "23:55");
}

#[test]
fn a_time_after_the_first_words_of_a_memory_line_is_refused() {
    let note = append(
        "memory/auto-mode-refusals.md",
        "A push to main was refused (2026-11-05 23:54), even with the yes",
    );
    blocked(&note, at(2026, 11, 5, 23, 45), "2026-11-05 23:54", "23:45");
}

#[test]
fn an_opened_time_ahead_of_the_clock_is_refused() {
    let note = append("topics/new.md", "State: open. Opened: 2026-11-05 22:43.");
    blocked(&note, at(2026, 11, 5, 22, 35), "2026-11-05 22:43", "22:35");
}

#[test]
fn a_write_and_an_edit_into_a_topic_or_memory_file_are_read_too() {
    let write = json!({"tool_name": "Write", "tool_input": {"file_path": "/x/dev/memory/a.md", "content": "- 22:32, a note"}});
    blocked(&write, at(2026, 11, 5, 22, 25), "22:32", "22:25");
    let edit = json!({"tool_name": "Edit", "tool_input": {"file_path": "/x/dev/topics/a.md", "old_string": "x", "new_string": "- 22:32 a note"}});
    blocked(&edit, at(2026, 11, 5, 22, 25), "22:32", "22:25");
    let elsewhere = json!({"tool_name": "Write", "tool_input": {"file_path": "/x/dev/README.md", "content": "- 22:32, a note"}});
    assert!(Guard::refusal_at(&elsewhere, at(2026, 11, 5, 22, 31)).is_none());
}

#[test]
fn a_time_equal_to_now_or_in_the_past_passes() {
    let t = "topics/a.md";
    assert!(Guard::refusal_at(&append(t, "- 22:31, a note"), at(2026, 11, 5, 22, 31)).is_none());
    assert!(Guard::refusal_at(&append(t, "- 22:30. a note"), at(2026, 11, 5, 22, 31)).is_none());
    assert!(Guard::refusal_at(
        &append(t, "## Notes (2026-11-05 22:31)"),
        at(2026, 11, 5, 22, 31)
    )
    .is_none());
    assert!(Guard::refusal_at(
        &append(t, "- 23:00 (2026-11-04), a note"),
        at(2026, 11, 5, 22, 31)
    )
    .is_none());
    assert!(Guard::refusal_at(
        &append(t, "State: open. Opened: 2026-11-05 20:15."),
        at(2026, 11, 5, 22, 31)
    )
    .is_none());
}

// 2026-11-19: hooks only stop damage; a note's time may run up to 5 minutes ahead of the clock
#[test]
fn a_time_up_to_five_minutes_ahead_passes_and_six_is_refused() {
    let t = "topics/a.md";
    let now = at(2026, 11, 5, 22, 31);
    assert!(Guard::refusal_at(&append(t, "- 22:36, a note"), now).is_none());
    assert!(Guard::refusal_at(&append(t, "## Notes (2026-11-05 22:36)"), now).is_none());
    blocked(&append(t, "- 22:37, a note"), now, "22:37", "22:31");
    blocked(
        &append(t, "## Notes (2026-11-05 22:37)"),
        now,
        "2026-11-05 22:37",
        "22:31",
    );
    // across midnight: 00:02 is 4 minutes ahead of 23:58, 00:05 is 7
    assert!(Guard::refusal_at(
        &append(t, "- 00:02 (2026-11-06), a note"),
        at(2026, 11, 5, 23, 58)
    )
    .is_none());
    blocked(
        &append(t, "- 00:05 (2026-11-06), a note"),
        at(2026, 11, 5, 23, 58),
        "2026-11-06 00:05",
        "23:58",
    );
}

#[test]
fn a_dateless_time_over_twelve_hours_ahead_is_yesterday() {
    // at 00:06 "23:56" is yesterday, not the future
    assert!(Guard::refusal_at(
        &append("topics/a.md", "- 23:56. a note"),
        at(2026, 11, 6, 0, 6)
    )
    .is_none());
    // at 12:00 "23:00" is 11 hours ahead: still a time of today
    blocked(
        &append("topics/a.md", "- 23:00. a note"),
        at(2026, 11, 6, 12, 0),
        "23:00",
        "12:00",
    );
}

#[test]
fn a_quoted_line_and_a_time_inside_a_sentence_are_not_read() {
    let t = "topics/a.md";
    assert!(Guard::refusal_at(
        &append(t, "> - 23:59, the maintainer's own words"),
        at(2026, 11, 5, 22, 31)
    )
    .is_none());
    assert!(Guard::refusal_at(
        &append(t, "> ## Notes (2026-11-05 23:59)"),
        at(2026, 11, 5, 22, 31)
    )
    .is_none());
    assert!(Guard::refusal_at(
        &append(t, "- Looking again about 20:49 and at 23:59 it ran"),
        at(2026, 11, 5, 20, 40)
    )
    .is_none());
}

#[test]
fn a_command_that_writes_no_topic_or_memory_file_passes() {
    let other = bash("date; cat >> dev/README.md <<'EOF'\n- 23:59, a note\nEOF");
    assert!(Guard::refusal_at(&other, at(2026, 11, 5, 22, 31)).is_none());
}

#[test]
fn a_note_into_the_new_topics_folder_is_read_too() {
    let note = bash(
        "date; cat >> ~/.pr-watch-dev/topics/x.md <<'EOF'\n\n## Notes (2026-11-05 22:27)\nEOF",
    );
    blocked(&note, at(2026, 11, 5, 22, 20), "2026-11-05 22:27", "22:20");
}
