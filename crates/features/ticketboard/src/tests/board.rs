use std::path::PathBuf;

use serde_json::{json, Value};

use super::*;
use crate::fake::{Fake, TICKETS, WORK};

fn prs() -> Value {
    Fake::new().fact("prs")
}

fn with_reviews(reviews: Value) -> Board {
    let mut all = json!({"353": {"decision": "APPROVED", "approvals": 1}});
    for (n, review) in reviews.as_object().into_iter().flatten() {
        all[n] = review.clone();
    }
    board(
        &Fake::new().with(json!({"runs": {}, "reviews": all}), Value::Null),
        "",
    )
}

#[test]
fn the_story_comes_from_the_checked_out_branch_planning_collapses_once_work_md_has_its_sections() {
    let b = board(&Fake::new(), "");
    assert_eq!(
        (
            b.story.key.as_str(),
            b.story.code.as_str(),
            b.branch.as_str()
        ),
        ("ABC-100", "INV-7", "feature/ABC-102")
    );
    let keys: Vec<_> = b.subtasks.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["ABC-101", "ABC-102", "ABC-103"]);
    assert!(b.planning.done);
}

#[test]
fn comments_change_requests_and_approvals() {
    let b = with_reviews(json!({"152": {"comments": 2, "threads": 3}}));
    let s = sub(&b, "ABC-102");
    assert_eq!(
        (s.state.as_str(), s.tone, s.group.as_str(), s.next.as_str()),
        (
            "2 comments · PR #152",
            Tone::Red,
            "needs you",
            "Answer 2 comments on PR #152"
        )
    );
    let one = PrRef {
        number: 152,
        url: "https://github.example/acme/acme-invoices/pull/152".into(),
        status: "2 comments".into(),
        key: "ABC-102".into(),
    };
    assert_eq!(b.attention, [one]);
    assert_eq!(
        b.approved.iter().map(|p| p.number).collect::<Vec<_>>(),
        [353]
    );
    let b = with_reviews(json!({"152": {"changes": 1, "comments": 2}}));
    let s = sub(&b, "ABC-102");
    assert_eq!(
        (s.state.as_str(), s.next.as_str()),
        (
            "changes asked · PR #152",
            "Make the changes asked for on PR #152"
        )
    );
    let b = with_reviews(json!({"152": {"decision": "APPROVED", "approvals": 2}}));
    let s = sub(&b, "ABC-102");
    assert_eq!(
        (s.state.as_str(), s.tone, s.next.as_str()),
        ("approved · PR #152", Tone::Green, "Merge PR #152")
    );
}

#[test]
fn acceptance_grouped_the_bar_legend_next_waits_and_status_line_the_buttons_and_prs() {
    let b = board(&Fake::new(), "");
    assert_eq!((b.acceptance.met, b.acceptance.total), (0, 6));
    let groups: Vec<_> = b
        .acceptance
        .groups
        .iter()
        .map(|g| {
            (
                g.mark.as_str(),
                g.acs.as_str(),
                g.what.as_str(),
                g.need.as_str(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("◐", "AC 2–6", "tests drafted in ABC-103", ""),
            (
                "○",
                "AC 1",
                "InvoiceMailed letter carries an optional footer",
                "needs 0.4.20"
            )
        ]
    );
    let bar = Bar {
        done: 11,
        now: 1,
        total: 18,
        segments: vec![(Tone::Green, 5), (Tone::Blue, 4), (Tone::Amber, 2)],
    };
    assert_eq!(b.bar, bar);
    let legend: Vec<_> = b.legend.iter().map(|l| (l.label, l.count)).collect();
    assert_eq!(legend, [("running", 1), ("waiting", 1), ("approved", 1)]);
    assert_eq!(
        b.next,
        "Wait for CI on PR #152, then for its review (ABC-102)"
    );
    assert_eq!(
        b.waits,
        "ABC-103 waits for #353 to merge, then the 0.4.20 release"
    );
    assert_eq!(
        b.status,
        "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353"
    );
    assert!(b.story.work.ends_with("ABC-100/WORK.md"));
    let seen: Vec<_> = sub(&b, "ABC-102")
        .prs
        .iter()
        .map(|p| (p.number, p.state.as_str(), p.follow, p.title.as_str()))
        .collect();
    assert_eq!(
        seen,
        [(
            152,
            "OPEN",
            false,
            "Display language from invoices.language"
        )]
    );
    assert!(sub(&b, "ABC-103").prs.is_empty());
}

#[test]
fn on_main_the_newest_branch_with_a_story_is_used_and_no_row_is_current() {
    let b = board(&Fake::new().with(json!({"head": "main"}), Value::Null), "");
    assert_eq!(b.story.key, "ABC-100");
    assert!(!b.subtasks.iter().any(|s| s.current));
}

#[test]
fn a_title_loses_any_tag_in_brackets() {
    let tagged = Fake::edited(&[("| ABC-102 | Display", "| ABC-102 | [BE/Infra] Display")]);
    assert_eq!(
        sub(&board(&tagged, ""), "ABC-102").title,
        "Display language from invoices.language"
    );
}

/// ABC-102 in two repos: Where says "invoices, platform", and its platform half has a Todo block of its own.
fn two_repos() -> Board {
    let f = Fake::edited(&[
            (
                "| ABC-102 | Display language from invoices.language | dev.one | invoices |",
                "| ABC-102 | Display language from invoices.language | dev.one | invoices, platform |",
            ),
            (
                "### ABC-103 (invoices)",
                "### ABC-102 (platform), branch `feature/ABC-102-letter` from `main`\n- [x] the letter half\n\n### ABC-103 (invoices)",
            ),
        ]);
    let platform = json!({"feature/ABC-102-letter": {"number": 360, "state": "OPEN", "baseRefName": "main",
            "title": "[ABC-102] Letter half", "url": "https://github.example/acme/acme-platform/pull/360"},
            "feature/ABC-101": prs()["feature/ABC-101"].clone()});
    let refs = json!({"acme-invoices": ["feature/ABC-102", "feature/ABC-99", "feature/ABC-98", "main"],
            "acme-platform": ["feature/ABC-102-letter", "feature/ABC-101", "main"]});
    board(
        &f.with(
            json!({"refs": refs, "repo_prs": {"acme-platform": platform}}),
            Value::Null,
        ),
        "",
    )
}

#[test]
fn several_repos_a_row_per_repo_each_with_its_own_branch_steps_and_pr_a_tree_in_each_repo() {
    let b = two_repos();
    let rows: Vec<&Subtask> = b.subtasks.iter().filter(|s| s.key == "ABC-102").collect();
    let (home, other) = (rows[0], rows[1]);
    let seen: Vec<_> = [home, other]
        .iter()
        .map(|s| (s.id.as_str(), s.part.as_str(), s.repo.clone()))
        .collect();
    assert_eq!(
        seen,
        [
            (
                "ABC-102",
                "invoices",
                Some(PathBuf::from("/work/acme-invoices"))
            ),
            (
                "ABC-102@platform",
                "platform",
                Some(PathBuf::from("/work/acme-platform"))
            )
        ]
    );
    assert_eq!(home.state, "CI running · PR #152");
    assert_eq!(
        other.prs.iter().map(|p| p.number).collect::<Vec<_>>(),
        [360]
    );
    assert_eq!(other.steps[0].fact, "feature/ABC-102-letter from main");
    assert_eq!(
        (other.state.as_str(), home.current, other.current),
        ("in review · PR #360", true, false)
    );
    assert_eq!(
        (
            b.subtasks.len(),
            b.bar.total,
            b.status.contains("102 platform in review")
        ),
        (4, 24, true)
    );
    let platform: Vec<_> = b
        .stack
        .iter()
        .filter(|c| c.repo == "acme-platform")
        .flat_map(|c| {
            c.nodes
                .iter()
                .map(|n| (n.branch.as_str(), n.number, n.id.as_str()))
        })
        .collect();
    assert!(platform.contains(&("feature/ABC-102-letter", Some(360), "ABC-102@platform")));
    let invoices: Vec<_> = b
        .stack
        .iter()
        .filter(|c| c.repo == "acme-invoices")
        .flat_map(|c| {
            c.nodes
                .iter()
                .filter(|n| n.key == "ABC-102")
                .map(|n| n.id.as_str())
        })
        .collect();
    assert_eq!(invoices, ["ABC-102"]);
}

#[test]
fn several_repos_the_blocker_and_the_notes_stay_on_the_home_row_a_word_that_is_no_repo_is_no_row() {
    let f = Fake::edited(&[
        (
            "| invoices |\n| ABC-103",
            "| invoices, platform |\n| ABC-103",
        ),
        (
            "## Blocker: none for the code",
            "## Blocker\n\n- ABC-102: waits for the platform release",
        ),
    ]);
    let b = board(
        &f.with(json!({"repo_prs": {"acme-platform": {}}}), Value::Null),
        "",
    );
    let s: Vec<&Subtask> = b.subtasks.iter().filter(|x| x.key == "ABC-102").collect();
    assert_eq!(
        s.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
        ["ABC-102", "ABC-102@platform"]
    );
    assert_eq!(
        (
            s[1].blocker.as_str(),
            s[1].steps[2].fact.as_str(),
            s[1].steps[0].fact.as_str()
        ),
        ("", "", "no branch yet")
    );
    let word = Fake::edited(&[(
        "| invoices |\n| ABC-103",
        "| invoices, see notes |\n| ABC-103",
    )])
    .with(json!({"siblings": ["acme-platform"]}), Value::Null);
    let ids: Vec<_> = board(&word, "")
        .subtasks
        .iter()
        .map(|x| x.id.clone())
        .collect();
    assert_eq!(ids, ["ABC-101", "ABC-102", "ABC-103"]);
}

// ticket-settle's section (skills-prw/ticket-settle): a fresh chat reads it, the board does not. Written with bullets,
// boxes, a table and a subtask key, the shapes the board does read elsewhere in the file.
#[test]
fn a_hand_over_section_changes_nothing_on_the_board() {
    let hand_over = "\n## Hand-over ABC-7-acme-invoices\n\nCut off: ABC-101 pushed.\n\n- [ ] AC 1 still to check\n- **ABC-101**: waiting on review\n\n\
            | AC | What |\n|---|---|\n| 9 | not an acceptance row |\n\n### ABC-102 (not a todo block)\n- [ ] not a step\n";
    let plain = board(&Fake::new(), "");
    let with_it = board(
        &Fake::new().edit(WORK, |t| format!("{}\n{hand_over}", t.trim_end())),
        "",
    );
    assert_eq!(with_it, plain);
}

// A ticket with no subtasks (a task, a bug): no subtask table in WORK.md and none in its export. It is its own one
// subtask: its branch, PR and CI make that row, its ACs follow that PR, and planning is over once its branch exists.
const FOLDER: &str = "/fixture/tickets/acme-invoices/ABC-140";
// Written by hand: no subtask table, no Build order, no Todo
const WORK_MD: &str = r#"# ABC-140 — INV-9: Refund Notes Carry Their Stamps

Story · one change in invoices

## Scope

- Refund notes carry their reason.

## Done

- [x] Branch pushed, PR #400 opened.

## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | a refund note carries its reason | `RefundNoteTest#carriesReason` | ABC-140 |
"#;

fn on_it() -> Fake {
    let pr = json!({"number": 400, "state": "OPEN", "baseRefName": "main", "headRefOid": "abc400",
            "title": "[ABC-140] Refund notes carry their reason", "url": "https://github.example/acme/acme-invoices/pull/400"});
    let mut refs = Fake::new().fact("refs");
    refs["acme-invoices"] = json!(["feature/ABC-140", "main"]);
    Fake::new().with(
            json!({"head": "feature/ABC-140", "local": ["feature/ABC-140", "main"], "refs": refs,
                "prs": {"feature/ABC-140": pr}, "runs": {}, "tests": ["RefundNoteTest#carriesReason"]}),
            json!({format!("{FOLDER}/WORK.md"): WORK_MD}),
        )
}

#[test]
fn a_ticket_with_no_subtasks_is_its_own_one_subtask_its_branch_and_pr_planning_over_its_ac_on_its_pr(
) {
    let b = board(&on_it(), "");
    let rows: Vec<_> = b
        .subtasks
        .iter()
        .map(|s| {
            (
                s.key.as_str(),
                s.title.as_str(),
                s.current,
                s.branch.as_str(),
                s.pr.as_ref().map(|p| p.number),
                s.state.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [(
            "ABC-140",
            "INV-9: Refund Notes Carry Their Stamps",
            true,
            "feature/ABC-140",
            Some(400),
            "in review · PR #400"
        )]
    );
    assert_eq!(
        (b.planning.done, b.next.as_str(), b.status.as_str()),
        (
            true,
            "Get PR #400 reviewed (ABC-140)",
            "ABC-140 · 5/6 · 140 in review"
        )
    );
    let groups: Vec<_> = b
        .acceptance
        .groups
        .iter()
        .map(|g| (g.state.as_str(), g.acs.as_str(), g.what.as_str()))
        .collect();
    assert_eq!(groups, [("tested", "AC 1", "tested in ABC-140 (#400)")]);
}

#[test]
fn with_no_branch_yet_the_tickets_row_is_to_do_and_planning_goes_on() {
    let b = board(&Fake::new(), "ABC-140");
    let rows: Vec<_> = b
        .subtasks
        .iter()
        .map(|s| (s.key.as_str(), s.has_branch, s.state.as_str()))
        .collect();
    assert_eq!(rows, [("ABC-140", false, "to do")]);
    assert_eq!(
        (b.planning.done, b.next.as_str()),
        (false, "Check the architecture")
    );
}

// Closed in Jira, fixed under other tickets' PRs: no branch or PR of its own (ABC-7775 showed 0/6)
const FIXED_ELSEWHERE: &str = r#"# ABC-130 — Totals round the wrong way

Bug · fixed by acme-invoices #150 (ABC-98)

| Subtask | Title | Where |
|---|---|---|
| ABC-130 | Totals round the wrong way | invoices |

## Build order

1. **ABC-130**: nothing to build.

## Done

- [x] QA retest passed.

## Todo

- none

## Acceptance

| AC | What | Proven by | In |
|---|---|---|---|
| 1 | totals round half up | QA retest on dev passed | ABC-130 |
"#;

#[test]
fn a_ticket_closed_in_jira_with_no_pr_of_its_own_open_is_done_every_step_and_its_acs_met() {
    let fake = Fake::new().with(
        Value::Null,
        json!({format!("{TICKETS}/acme-invoices/ABC-130/WORK.md"): FIXED_ELSEWHERE}),
    );
    let b = board(&fake, "ABC-130");
    let rows: Vec<_> = b
        .subtasks
        .iter()
        .map(|s| {
            (
                s.key.as_str(),
                s.state.as_str(),
                s.group.as_str(),
                s.done,
                s.active,
                s.steps[0].fact.as_str(),
                s.steps[5].fact.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [(
            "ABC-130",
            "closed in Jira",
            "merged",
            6,
            false,
            "no branch",
            "closed in Jira"
        )]
    );
    assert_eq!(
        (b.status.as_str(), b.planning.done, b.next.as_str()),
        ("ABC-130 · 6/6", true, "")
    );
    let groups: Vec<_> = b
        .acceptance
        .groups
        .iter()
        .map(|g| (g.state.as_str(), g.acs.as_str(), g.what.as_str()))
        .collect();
    assert_eq!(groups, [("met", "AC 1", "met in ABC-130, not a test")]);
    assert_eq!(board(&Fake::new(), "ABC-130").subtasks[0].done, 6); // no WORK.md: the same
}

#[test]
fn closed_in_jira_with_its_pr_still_open_the_pr_says_where_it_stands() {
    let closed = on_it().edit(&format!("{FOLDER}/ABC-140.xml"), |t| {
        t.replace("<status>To Do</status>", "<status>Closed</status>")
    });
    let rows: Vec<_> = board(&closed, "")
        .subtasks
        .iter()
        .map(|s| (s.state.clone(), s.done))
        .collect();
    assert_eq!(rows, [("in review · PR #400".to_string(), 5)]);
}

#[test]
fn a_tag_a_code_and_a_name_are_cut_from_titles_and_summaries() {
    assert_eq!(without_tag("[BE/Infra] Display"), "Display");
    assert_eq!(
        (without_tag("[] x"), without_tag("[no end")),
        ("[] x", "[no end")
    );
    assert_eq!(summary_code("INV-7: Reports"), "INV-7");
    assert_eq!(summary_code("A1B-22: y"), "A1B-22");
    for none in ["inv-7: x", "INV-: x", "ABC-12 x", "plain"] {
        assert_eq!(summary_code(none), "", "{none}");
    }
    assert_eq!(without_code("INV-7: Reports it"), "Reports it");
    assert_eq!(
        (without_code("Plain"), without_code("A1-2: x")),
        ("Plain", "A1-2: x")
    );
    assert!(says("### ABC-102 (platform), branch", "platform"));
    assert!(
        !says("### ABC-102 (platform-x)", "platform") && !says("### ABC-102 xplatform", "platform")
    );
}
