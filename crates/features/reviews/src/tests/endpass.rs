use super::EndPass;

#[test]
fn the_triage_note_starts_with_the_line_pr_watch_builds_and_the_sessions_file_goes_under_it() {
    let head = "abc1234def5678";
    assert_eq!(
        EndPass::framed(head, false, "Fixed in `def5678`.\n"),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\nFixed in `def5678`."
    );
    assert_eq!(
        EndPass::framed(head, false, ""),
        "**Triage: head `abc1234`.** Nothing outstanding."
    );
    assert_eq!(
        EndPass::framed(head, true, "Fix the guard."),
        "**Triage: head `abc1234`.**\n\nFix the guard."
    );
}

#[test]
fn the_built_first_line_passes_the_writing_check() {
    for open in [true, false] {
        let note = EndPass::framed("abc1234def", open, "");
        let (lines, _) = prw_writing::Check {
            path: "note",
            text: &note,
        }
        .report();
        assert!(
            !lines.iter().any(|l| l.contains("unslop 13")),
            "{note}: {lines:?}"
        );
    }
}

#[test]
fn a_triage_line_the_session_wrote_itself_is_dropped_so_the_note_has_one_first_line() {
    let head = "abc1234def5678";
    let text = "**Triage: head `abc1234`.** Nothing outstanding.\n\n- a point";
    assert_eq!(
        EndPass::framed(head, false, text),
        "**Triage: head `abc1234`.** Nothing outstanding.\n\n- a point"
    );
    assert_eq!(
        EndPass::framed(
            head,
            false,
            "**Triage: head `abc1234`.** Nothing outstanding.\n"
        ),
        "**Triage: head `abc1234`.** Nothing outstanding."
    );
}

#[test]
fn text_without_a_triage_line_is_unchanged() {
    let text = "- a point\n- **Triage: head `abc1234`.** later line stays";
    assert_eq!(
        EndPass::framed("abc1234def5678", true, text),
        format!("**Triage: head `abc1234`.**\n\n{text}")
    );
}

#[test]
fn a_head_line_in_any_form_and_a_first_nothing_outstanding_are_dropped_once() {
    let text = "Head [2601473](https://example.test/c/2601473)\n\nNothing outstanding. The new commit adds a blank line only.";
    assert_eq!(
        EndPass::framed("2601473abcdef", false, text),
        "**Triage: head `2601473`.** Nothing outstanding.\n\nThe new commit adds a blank line only."
    );
    for line in [
        "**Head `2601473`**",
        "head: 2601473",
        "Triage: head 2601473.",
    ] {
        assert_eq!(
            EndPass::framed("2601473abcdef", true, &format!("{line}\nFix it.")),
            "**Triage: head `2601473`.**\n\nFix it."
        );
    }
}

#[test]
fn with_a_thread_open_the_sessions_nothing_outstanding_stays() {
    assert_eq!(
        EndPass::framed("abc1234def", true, "Nothing outstanding."),
        "**Triage: head `abc1234`.**\n\nNothing outstanding."
    );
}

#[test]
fn a_first_line_that_only_starts_with_head_stays() {
    assert_eq!(
        EndPass::framed("abc1234def", true, "Headers are wrong."),
        "**Triage: head `abc1234`.**\n\nHeaders are wrong."
    );
}
