use jiff::civil::{datetime, DateTime};
use prw_dev::guard::Guard;
use serde_json::{json, Value};

fn at(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> DateTime {
    datetime(y, mo, d, h, mi, 0, 0)
}

fn bash(cmd: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": cmd}})
}

fn append(file: &str, note: &str) -> Value {
    bash(&format!("date; cat >> dev/{file} <<'EOF'\n\n{note}\nEOF"))
}

const ADVICE: &str = "write the line with Bash and take its time from `date` in the same command: t=$(date '+%H:%M'), then \"- $t ...\" in an unquoted heredoc.";

fn blocked(hook: &Value, now: DateTime, time: &str, clock: &str) {
    let reason =
        Guard::refusal_at(hook, now).unwrap_or_else(|| panic!("{time} at {clock} was allowed"));
    let want = format!("{time} is later than now ({clock}): {ADVICE}");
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
    let agy_edits = json!({
        "toolCall": {
            "name": "edit_file",
            "args": {
                "Path": "/x/dev/topics/a.md",
                "Edits": [
                    {"Target": "a", "Replacement": "ok"},
                    {"Target": "b", "Replacement": "- 22:32 a note"}
                ]
            }
        }
    });
    blocked(&agy_edits, at(2026, 11, 5, 22, 25), "22:32", "22:25");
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
    assert!(Guard::refusal_at(
        &append("topics/a.md", "- 23:56. a note"),
        at(2026, 11, 6, 0, 6)
    )
    .is_none());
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

const AWAY: &str = "~/.pr-watch-dev/topics/away.md";

fn typed(cmd: &str) {
    let reason = Guard::refusal_at(&bash(cmd), at(2026, 12, 7, 22, 37))
        .unwrap_or_else(|| panic!("allowed: {cmd}"));
    assert_eq!(
        reason,
        format!("topic-time: 22:41 is typed by hand: {ADVICE}")
    );
}

fn passes(cmd: &str) {
    assert_eq!(
        Guard::refusal_at(&bash(cmd), at(2026, 12, 7, 22, 37)),
        None,
        "{cmd}"
    );
}

#[test]
fn a_heredoc_append_with_a_typed_time_is_refused() {
    let note = "- 22:41 Found: the watch is blind, it's late";
    typed(&format!("cat >> {AWAY} <<'EOF'\n{note}\nEOF"));
    typed(&format!("cat <<EOF >>{AWAY}\n{note}\nEOF"));
    typed(&format!("tee -a {AWAY} <<'EOF'\n{note}\nEOF"));
    typed(&format!("f={AWAY}; cat >> \"$f\" <<'EOF'\n{note}\nEOF"));
}

#[test]
fn a_time_taken_from_date_passes() {
    passes(&format!(
        "t=$(date '+%H:%M'); cat >> {AWAY} <<EOF\n- $t Found: the watch is blind\nEOF"
    ));
    passes(&format!("echo \"- $(date +%H:%M) Found\" >> {AWAY}"));
}

#[test]
fn a_time_inside_the_text_of_a_topic_line_passes() {
    passes(&format!(
        "cat >> {AWAY} <<'EOF'\n- Found at 22:41: the watch is blind\nEOF"
    ));
    passes(&format!("sed -i '' 's/- 22:30 old/- 22:30 new/' {AWAY}"));
    passes(&format!("grep -- '- 22:30 ' {AWAY}"));
}

#[test]
fn a_typed_time_written_elsewhere_passes() {
    passes("cat >> ~/notes/away.md <<'EOF'\n- 22:30 Found\nEOF");
    passes(&format!(
        "cat {AWAY}; echo '- 22:30 Found' >> ~/notes/away.md"
    ));
    passes(&format!(
        "cat >> ~/notes/a.md <<'EOF'\necho '- 22:30 x' >> {AWAY}\nEOF"
    ));
}

#[test]
fn an_echo_a_printf_and_a_sed_insert_with_a_typed_time_are_refused() {
    typed(&format!("echo '- 22:41 Found' >> {AWAY}"));
    typed(&format!("printf '\\n- 22:41 Found\\n' >> {AWAY}"));
    typed(&format!("sed -i '' '3i\\\n- 22:41 Found\n' {AWAY}"));
    typed(&format!("sed -i '/Found/a - 22:41 Found' {AWAY}"));
}

const HEADER_TOPIC: &str = "/Users/x/.pr-watch-dev/topics/usage-day-header.md";

fn edit(new: &str) -> Value {
    json!({"tool_name": "Edit", "tool_input": {"file_path": HEADER_TOPIC, "old_string": "x", "new_string": new}})
}

fn ahead_of_the_clock(hook: &Value) {
    assert_eq!(
        Guard::refusal_at(hook, at(2026, 12, 8, 8, 35)),
        Some(format!(
            "topic-time: 2026-12-08 08:45 is later than now (08:35): run `date` first, then {ADVICE}"
        )),
        "{hook}"
    );
}

#[test]
fn an_edit_or_a_write_into_a_topic_with_a_time_later_than_the_clock_is_refused() {
    ahead_of_the_clock(&edit("2026-12-08 08:45."));
    ahead_of_the_clock(
        &json!({"tool_name": "Write", "tool_input": {"file_path": HEADER_TOPIC, "content": "# Header\n\nPicked 2026-12-08 08:45."}}),
    );
    ahead_of_the_clock(
        &json!({"toolCall": {"name": "write_file", "args": {"Path": HEADER_TOPIC, "Content": "2026-12-08 08:45."}}}),
    );
}

#[test]
fn an_edit_into_a_topic_with_a_time_at_or_before_the_clock_passes() {
    let now = at(2026, 12, 8, 8, 35);
    for text in [
        "2026-12-08 08:34.",
        "2026-12-08 08:35.",
        "2026-12-07 23:59.",
        "> 2026-12-08 08:45, quoted",
    ] {
        assert_eq!(Guard::refusal_at(&edit(text), now), None, "{text}");
    }
    let elsewhere = json!({"tool_name": "Write", "tool_input": {"file_path": "/x/notes/a.md", "content": "2026-12-08 08:45."}});
    assert_eq!(Guard::refusal_at(&elsewhere, now), None);
}

#[test]
fn a_printf_append_with_a_time_typed_a_minute_early_is_refused() {
    let cmd = format!("printf -- '- 08:40 Away: the watch looked\\n' >> {AWAY}");
    assert_eq!(
        Guard::refusal_at(&bash(&cmd), datetime(2026, 12, 8, 8, 39, 8, 0)),
        Some(format!("topic-time: 08:40 is typed by hand: {ADVICE}"))
    );
}

const FOLD: &str = "~/.pr-watch-dev/topics/devboard-fold-indent.md";

#[test]
fn a_heredoc_append_with_a_typed_date_and_time_is_refused() {
    let cmd = format!(
        "cat >> {FOLD} <<'EOF'\n\n## Decided\n\n- 2026-12-08 10:05, dev chat pick, maintainer away. A tools bug, M: the shared fold always draws the chevron column and\n  the 1 px line under the chevron.\nEOF\nsed -i '' 's/^State: waiting (after lane-worker-separation)$/State: open (item being queued)/' {FOLD}; sed -n 1,6p {FOLD}"
    );
    assert_eq!(
        Guard::refusal_at(&bash(&cmd), at(2026, 12, 8, 10, 0)),
        Some(format!(
            "topic-time: 2026-12-08 10:05 is typed by hand: {ADVICE}"
        ))
    );
}

#[test]
fn a_date_and_time_taken_from_date_passes() {
    passes(&format!(
        "t=$(date '+%Y-%m-%d %H:%M'); cat >> {FOLD} <<EOF\n- $t, dev chat pick, maintainer away.\nEOF"
    ));
}
