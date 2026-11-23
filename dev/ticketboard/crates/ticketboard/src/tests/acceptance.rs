use serde_json::{json, Value};

use super::{split_ac, synced_in};
use crate::board::{board, planned_board};
use crate::fake::{Fake, STORY, WORK};

fn groups(fake: &Fake, key: &str) -> Vec<(String, String, String)> {
    board(fake, key)
        .acceptance
        .groups
        .into_iter()
        .map(|g| (g.mark, g.acs, g.what))
        .collect()
}

#[test]
fn the_build_order_may_sit_under_another_heading_a_started_subtask_puts_planning_behind_it() {
    let moved = Fake::new_ticket().edit(WORK, |t| {
        t.replace("## Build order", "## Subtasks (build order top to bottom)")
    });
    let order = &board(&moved, "ABC-100").planning.steps[4];
    assert_eq!((order.name.as_str(), order.state.word()), ("Order", "done"));
    let b = board(&Fake::edited(&[("## Build order", "## Order of work")]), "");
    assert!(b.planning.done);
    assert_eq!(
        b.next,
        "Wait for CI on PR #152, then for its review (ABC-102)"
    );
}

#[test]
fn one_item_may_cover_several_acs_the_acs_with_no_item_follow_the_build_order_line_that_covers_them(
) {
    let a = board(
        &Fake::edited(&[("- [ ] AC 2: first issue", "- [x] AC 2 and AC 3 first issue")]),
        "",
    )
    .acceptance;
    assert_eq!((a.met, a.groups[0].acs.as_str()), (2, "AC 2–3"));
    let no_items = Fake::new().edit(WORK, |t| {
        let kept: Vec<&str> = t
            .split('\n')
            .filter(|l| !l.starts_with("- [ ] AC "))
            .collect();
        kept.join("\n").replace(
            "3. **ABC-103** last: tests on the ACs;",
            "3. **ABC-103** last: tests for AC 1–6;",
        )
    });
    let a = board(&no_items, "").acceptance;
    let what: Vec<_> = a
        .groups
        .iter()
        .map(|g| (g.acs.as_str(), g.what.as_str()))
        .collect();
    assert_eq!(
        (a.met, what),
        (0, vec![("AC 1–6", "tests drafted in ABC-103")])
    );
    let mut prs: Value = Fake::new().fact("prs");
    prs["feature/ABC-103"] = json!({"number": 153, "state": "OPEN", "baseRefName": "feature/ABC-102", "headRefOid": "x",
            "title": "[ABC-103] Tests", "url": "https://github.example/acme/acme-invoices/pull/153"});
    let open = no_items.with(json!({"prs": prs.clone()}), Value::Null);
    let shown: Vec<_> = groups(&open, "");
    assert_eq!(
        shown,
        [(
            "◐".to_string(),
            "AC 1–6".to_string(),
            "in review in ABC-103 (#153)".to_string()
        )]
    );
    prs["feature/ABC-103"]["state"] = json!("MERGED");
    let a = board(&no_items.with(json!({"prs": prs}), Value::Null), "").acceptance;
    assert_eq!((a.met, a.groups[0].what.as_str()), (6, "met in ABC-103"));
}

const TABLE: &str = "## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | `RevisionSchemaTest#declaresOptionalRevision` | ABC-103 |
| 2 | first issue carries 0 | `InvoiceIssuedIT#firstIssueCarriesZero` | ABC-102 |
| 3 | correction republishes with 1 | `InvoiceIssuedIT#correctionCarriesOne`, `IssuedInvoiceTest#keepsRevision` | ABC-102 |
| 4 | replay publishes nothing | — | ABC-103 |
| 5 | sequence is the version | `InvoiceIssuedIT#sequenceIsVersion` | ABC-102 |
| 6 | unsettle consumes a revision | ignored: Phase 2 | — |

## Decisions";

const TESTS: [&str; 4] = [
    "RevisionSchemaTest#declaresOptionalRevision",
    "InvoiceIssuedIT#firstIssueCarriesZero",
    "InvoiceIssuedIT#correctionCarriesOne",
    "IssuedInvoiceTest#keepsRevision",
];

type Seen = (usize, u32, Vec<(String, String, String)>);

fn acc(story: &Fake, more: Value) -> Seen {
    let fake = story
        .with(json!({"tests": TESTS}), Value::Null)
        .with(more, Value::Null);
    let a = board(&fake, "").acceptance;
    let seen = a
        .groups
        .into_iter()
        .map(|g| (g.state, g.acs, g.what))
        .collect();
    (a.met, a.total, seen)
}

fn row(state: &str, acs: &str, what: &str) -> (String, String, String) {
    (state.into(), acs.into(), what.into())
}

#[test]
fn the_acceptance_table_gives_each_ac_its_state() {
    let story = Fake::edited(&[("## Decisions", TABLE)]);
    let (met, total, seen) = acc(&story, json!({}));
    assert_eq!((met, total), (0, 5));
    assert_eq!(
        seen,
        [
            row("running", "AC 2–3", "in ABC-102 (#152), CI running"),
            row(
                "missing",
                "AC 5",
                "test not found: InvoiceIssuedIT#sequenceIsVersion"
            ),
            row("drafted", "AC 1", "tests drafted in ABC-103"),
            row("untested", "AC 4", "no test named yet (ABC-103)"),
            row("ignored", "AC 6", "ignored: Phase 2")
        ]
    );
    assert_eq!(
        acc(&story, json!({"runs": {}})).2[0],
        row("tested", "AC 2–3", "tested in ABC-102 (#152), CI passed")
    );
    let failed = json!({"feature/ABC-102": [{"databaseId": 1, "status": "completed", "conclusion": "failure",
            "workflowName": "ci", "headSha": "637f1c83", "event": "workflow_dispatch"}]});
    assert_eq!(
        acc(&story, json!({"runs": failed})).2[0],
        row("failing", "AC 2–3", "CI failed in ABC-102 (#152)")
    );
    let mut prs: Value = Fake::new().fact("prs");
    prs["feature/ABC-102"]["state"] = json!("MERGED");
    let (met, total, seen) = acc(&story, json!({"prs": prs}));
    assert_eq!(
        (met, total, seen[0].clone()),
        (2, 5, row("met", "AC 2–3", "met in ABC-102 (#152)"))
    );
}

#[test]
fn an_nfr_row_is_listed_under_the_acs() {
    let table = "## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | schema declares the field | `RevisionSchemaTest#declaresOptionalRevision` | ABC-103 |
| NFR latency | one sweep under a second | `InvoiceIssuedIT#firstIssueCarriesZero` | ABC-102 |

## Decisions";
    let (_, total, seen) = acc(&Fake::edited(&[("## Decisions", table)]), json!({}));
    assert_eq!(
        (total, seen),
        (
            1,
            vec![
                row("drafted", "AC 1", "tests drafted in ABC-103"),
                row("running", "NFR latency", "in ABC-102 (#152), CI running")
            ]
        )
    );
}

fn fresh() -> Fake {
    Fake::new_ticket().with(
        Value::Null,
        json!({format!("{STORY}/WORK.md"): null, format!("{STORY}/BRIEFING.md"): null}),
    )
}

#[test]
fn nested_folders_are_found_before_work_md_the_board_shows_planning() {
    let b = board(&fresh(), "ABC-100");
    let states: Vec<_> = b.planning.steps.iter().map(|s| s.state.word()).collect();
    assert_eq!(states, ["done", "todo", "todo", "todo", "todo", "todo"]);
    // the brief is only for a ticket not obvious
    assert_eq!(
        (b.planning.done, b.story.title.as_str(), b.next.as_str()),
        (
            false,
            "InvoiceIssued Reports the Revision It Reflects",
            "Check the architecture"
        )
    );
    let titles: Vec<_> = b.subtasks.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Schema dry-run and optional revision in InvoiceIssued",
            "Publish revision from invoices.revision",
            "Tests: revision reporting and non-ordering"
        ]
    );
}

#[test]
fn a_planning_step_a_session_was_seen_doing_is_done_before_work_md_says_so_a_brief_not_written_is_then_skipped(
) {
    let seen = |steps: &[&str]| {
        planned_board(
            &fresh(),
            "ABC-100",
            &steps.iter().map(ToString::to_string).collect::<Vec<_>>(),
        )
    };
    let b = seen(&["Architecture"]);
    let middle: Vec<_> = b.planning.steps[1..4]
        .iter()
        .map(|s| (s.name.as_str(), s.state.word(), s.fact.as_str()))
        .collect();
    assert_eq!(
        middle,
        [
            ("Brief", "done", "skipped"),
            ("Architecture", "done", "checked"),
            ("Survey", "todo", "")
        ]
    );
    assert_eq!(b.next, "Survey the repo");
    let briefing = seen(&["Brief"]); // the briefing skill loaded, BRIEFING.md not written yet
    assert_eq!(
        (
            briefing.planning.steps[1].fact.as_str(),
            briefing.next.as_str()
        ),
        ("briefing", "Check the architecture")
    );
}

#[test]
fn an_ac_line_splits_into_its_note_and_its_words() {
    let split = split_ac;
    assert_eq!(
        split("AC 2 (needs release): wait for it"),
        (Some("needs release".into()), "wait for it".into())
    );
    assert_eq!(split("AC 12: first issue"), (None, "first issue".into()));
    assert_eq!(split("AC x"), (None, "AC x".into()));
    assert_eq!(split("AC 3 (open"), (None, "(open".into()));
}

#[test]
fn a_synced_date_is_read_with_or_without_its_time() {
    assert_eq!(
        synced_in("synced 2026-11-05 09:30 by"),
        Some("2026-11-05 09:30".into())
    );
    assert_eq!(synced_in("synced 2026-11-05."), Some("2026-11-05".into()));
    assert_eq!(synced_in("synced 26-11-05"), None);
    assert_eq!(
        synced_in("unsynced x synced 2026-01-02"),
        Some("2026-01-02".into())
    );
}

#[test]
fn on_a_tie_the_build_order_line_that_comes_first_covers_the_acs() {
    let reordered = Fake::new().edit(WORK, |t| {
            let kept: Vec<&str> = t.split('\n').filter(|l| !l.starts_with("- [ ] AC ")).collect();
            kept.join("\n")
                .replace("1. **ABC-101** first: channel out now, because the release gates the AC 1 test.", "1. **ABC-103** first: tests for AC 1–6.")
                .replace("2. **ABC-102**: the field on the event, filled from the row on both paths. No code blocker.", "2. **ABC-102**: covers AC 1–6.")
                .replace("3. **ABC-103** last: tests on the ACs; bumps `schemas` to the release for the schema test.", "3. **ABC-101** last: out.")
        });
    let shown = groups(&reordered, "");
    assert_eq!(
        shown,
        [(
            "◐".to_string(),
            "AC 1–6".to_string(),
            "tests drafted in ABC-103".to_string()
        )]
    );
}
