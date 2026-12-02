use crate::world::{bash, hook, limits, refusal_records, refused, world, KINDS};
use serde_json::json;

#[test]
fn a_session_may_list_its_own_words_and_run_no_other_guard_call() {
    let (s, folder) = world();
    for kind in KINDS {
        let own = limits(kind, &folder, &[]);
        for call in [
            format!("prw guard words {kind}"),
            format!("prw guard words {kind} --json"),
        ] {
            let said = bash(&s, &own, &folder, &call);
            assert_eq!(said.code, 0, "{kind}: {call}: {}", said.err);
        }
        for call in [
            format!("prw guard {own}"),
            "prw guard words nothing".to_string(),
            "prw guard".to_string(),
        ] {
            assert!(refused(&bash(&s, &own, &folder, &call)), "{kind}: {call}");
        }
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(&s, &review, &folder, "prw guard words fix")));
}

#[test]
fn local_session_jira_comment_own_key_allowed() {
    let (s, folder) = world();
    let local = limits("local", &folder, &["PRJ-1"]);
    assert_eq!(
        bash(&s, &local, &folder, "prw jira comment PRJ-1 note.md").code,
        0
    );
    assert!(refused(&bash(
        &s,
        &local,
        &folder,
        "prw jira comment PRJ-9 note.md"
    )));
}

#[test]
fn local_session_jira_transition_refused() {
    let (s, folder) = world();
    let local = limits("local", &folder, &["PRJ-1"]);
    for call in [
        "prw jira transition PRJ-1 31",
        "prw jira qa PRJ-1 --yes",
        "prw jira create body.md",
    ] {
        assert!(refused(&bash(&s, &local, &folder, call)), "{call}");
    }
}

#[test]
fn a_session_writes_to_jira_only_on_its_ticket_family() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &["PRJ-1", "PRJ-2"]);
    assert_eq!(
        bash(&s, &plan, &folder, "prw jira comment PRJ-1 note.md").code,
        0
    );
    assert_eq!(
        bash(&s, &plan, &folder, "prw jira transition PRJ-2 31").code,
        0
    );
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira comment PRJ-9 note.md"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira create body.md"
    )));
    assert!(refused(&bash(
        &s,
        &plan,
        &folder,
        "prw jira description PRJ-1 put b.md"
    )));
    let fix = limits("fix", &folder, &["PRJ-1"]);
    assert!(refused(&bash(
        &s,
        &fix,
        &folder,
        "prw jira comment PRJ-1 note.md"
    )));
    let jira = hook(
        &s,
        &fix,
        &json!({"tool_name": "mcp__atlassian__createJiraIssue", "tool_input": {}}),
    );
    assert!(refused(&jira));
}

#[test]
fn a_review_session_may_search_jira_and_not_comment() {
    let (s, folder) = world();
    let review = limits("review", &folder, &["PRJ-1"]);
    let search = bash(&s, &review, &folder, "prw jira search OPR-068");
    assert_eq!(search.code, 0, "{}", search.err);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "prw jira comment PRJ-1 note.md"
    )));
}

#[test]
fn a_session_may_ask_any_of_its_words_for_help() {
    let (s, folder) = world();
    let build = limits("build", &folder, &["PRJ-1", "PRJ-2"]);
    for call in [
        "prw jira qa --help",
        "prw jira comment --help",
        "prw jira transition --help",
        "prw jira comment",
        "prw jira qa",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert_eq!(said.code, 0, "{call}: {}", said.err);
    }
    assert_eq!(refusal_records(&s), 0, "a help call leaves no record");

    for call in [
        "prw jira qa qa.md",
        "prw jira qa PRJ-9 qa.md",
        "prw jira row PRJ-9 orders#1 row.md",
        "prw jira comment PRJ-9 note.md -- --help",
        "prw nonsense --help",
    ] {
        let said = bash(&s, &build, &folder, call);
        assert!(refused(&said), "{call}: {}", said.err);
    }
}

#[test]
fn a_session_may_ask_prw_for_its_usage_with_no_word() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let plan = limits(kind, &folder, &["PRJ-1"]);
        for call in ["prw help", "prw --help", "prw -h"] {
            let said = bash(&s, &plan, &folder, call);
            assert_eq!(said.code, 0, "{kind} {call}: {}", said.err);
        }
    }
    let build = limits("build", &folder, &["PRJ-1"]);
    let said = bash(&s, &build, &folder, "prw helpx");
    assert!(refused(&said), "{}", said.err);
    assert!(said.err.contains("Your words: step, ask"), "{}", said.err);
}

#[test]
fn a_plan_and_a_build_session_may_ask_a_round_with_its_flags() {
    let (s, folder) = world();
    let command = "prw ask PRJ-1 \"Which flag?\" --recommended \"A nullable one\" --why \"Orders may have none\" \"Where is it stored?\"";
    for kind in ["plan", "build"] {
        let run = bash(&s, &limits(kind, &folder, &["PRJ-1"]), &folder, command);
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
}

#[test]
fn prw_yield_is_a_word_of_the_plan_and_build_kinds_only() {
    let (s, folder) = world();
    for kind in KINDS {
        let run = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "prw yield PRJ-1 \"why\"",
        );
        if kind == "plan" || kind == "build" {
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
        } else {
            assert!(refused(&run), "{kind}: {}", run.err);
        }
    }
}

#[test]
fn plan_and_build_sessions_may_run_prw_decision_while_review_cannot() {
    let (s, folder) = world();
    for kind in ["plan", "build"] {
        let said = bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            r#"prw decision API-5964 "Follow the story""#,
        );
        assert_eq!(said.code, 0, "{kind}: {}", said.err);
    }
    let review = bash(
        &s,
        &limits("review", &folder, &[]),
        &folder,
        r#"prw decision API-5964 "Follow the story""#,
    );
    assert!(refused(&review), "{}", review.err);
}
