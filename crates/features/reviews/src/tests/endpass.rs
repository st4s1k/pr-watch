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
