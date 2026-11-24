use super::*;

#[test]
fn a_job_with_no_pr_yet_has_no_pr_key() {
    let job = |pr| Job {
        kind: Kind::Build,
        repo: "acme-orders",
        pr,
        ticket: "SHOP-12",
        folder: None,
        input: "",
        short: false,
    };
    assert_eq!(job("").pr_key(), "");
    assert_eq!(job("171").pr_key(), "acme-orders#171");
}

fn name(kind: Kind, ticket: &str, repo: &str, pr: &str) -> String {
    Job {
        kind,
        repo,
        pr,
        ticket,
        folder: None,
        input: "",
        short: false,
    }
    .name()
}

#[test]
fn a_fix_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Fix, "PRJ-1790", "accounts", "171"),
        "PRJ-1790-accounts-171-fix"
    );
}

#[test]
fn a_review_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Review, "PRJ-1791", "accounts", "172"),
        "PRJ-1791-accounts-172-review"
    );
}

#[test]
fn a_conflict_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Conflict, "PRJ-1791", "accounts", "172"),
        "PRJ-1791-accounts-172-conflict"
    );
}

#[test]
fn a_check_is_named_ticket_repo_pr_stage() {
    assert_eq!(
        name(Kind::Check, "ORD-5", "orders", "167"),
        "ORD-5-orders-167-check"
    );
}

#[test]
fn a_plan_has_no_pr_part() {
    assert_eq!(
        name(Kind::Plan, "PRJ-1934", "trading", ""),
        "PRJ-1934-trading-plan"
    );
}

#[test]
fn a_build_is_named_like_its_plan_with_its_own_stage() {
    assert_eq!(
        name(Kind::Build, "PRJ-1934", "trading", ""),
        "PRJ-1934-trading-build"
    );
}

#[test]
fn a_plan_with_no_repo_yet_has_no_repo_part() {
    assert_eq!(name(Kind::Plan, "PRJ-1843", "", ""), "PRJ-1843-plan");
}

#[test]
fn a_review_with_no_ticket_has_no_ticket_part() {
    assert_eq!(
        name(Kind::Review, "", "accounts", "175"),
        "accounts-175-review"
    );
}

#[test]
fn a_chat_is_named_by_its_id() {
    assert_eq!(name(Kind::Chat, "69a79bad", "", ""), "69a79bad-chat");
}

#[test]
fn a_repo_with_a_dot_or_capitals_is_lowered_and_dashed() {
    assert_eq!(
        name(Kind::Review, "PRJ-1790", "acme.Svc", "171"),
        "PRJ-1790-acme-svc-171-review"
    );
}

#[test]
fn a_watch_on_a_pr_key_is_named_without_its_hash() {
    assert_eq!(name(Kind::Watch, "orders#167", "", ""), "orders-167-watch");
}

#[test]
fn a_part_of_a_ticket_in_another_repo_names_its_repo_once() {
    assert_eq!(
        name(Kind::Build, "PRJ-1934@trading", "trading", ""),
        "PRJ-1934-trading-build"
    );
}

fn options(prompt: &str, model: &str) -> Options {
    Options {
        prompt: prompt.into(),
        system: None,
        model: Model {
            name: model.into(),
            effort: String::new(),
        },
        words: Kind::Review,
        folder: PathBuf::new(),
    }
}

fn job(kind: Kind, short: bool) -> Job<'static> {
    Job {
        kind,
        repo: "orders",
        pr: "201",
        ticket: "",
        folder: None,
        input: "",
        short,
    }
}

#[test]
fn the_standing_paragraph_ends_a_review_s_first_prompt_on_opus() {
    for kind in [Kind::Review, Kind::Plan, Kind::Build] {
        let mut ready = options(
            "first line\n\nthe words\nA refused shell command.\n",
            "opus",
        );
        ready.end_standing(&job(kind, false));
        let expected = format!(
            "first line\n\nthe words\nA refused shell command.\n\n{}\n",
            keepgoing::STANDING
        );
        assert_eq!(ready.prompt, expected, "{kind:?}");
    }
}

#[test]
fn none_on_sonnet_or_for_a_short_pass_or_a_fix() {
    let mut sonnet = options("words\n", "sonnet");
    sonnet.end_standing(&job(Kind::Review, false));
    assert_eq!(sonnet.prompt, "words\n");
    let mut short = options("words\n", "opus");
    short.end_standing(&job(Kind::Review, true));
    assert_eq!(short.prompt, "words\n");
    let mut fix = options("words\n", "opus");
    fix.end_standing(&job(Kind::Fix, false));
    assert_eq!(fix.prompt, "words\n");
}

#[test]
fn chat_session_names_match_ticket_pr_and_clean_shapes() {
    assert_eq!(
        name(Kind::Chat, "API-5110", "orders", ""),
        "API-5110-orders-ticket-chat"
    );
    assert_eq!(name(Kind::Chat, "API-5110", "", ""), "API-5110-ticket-chat");
    assert_eq!(
        name(Kind::Chat, "API-5380", "orders", "186"),
        "API-5380-orders-186-pr-chat"
    );
    assert_eq!(name(Kind::Chat, "", "orders", "186"), "orders-186-pr-chat");
    assert_eq!(name(Kind::Chat, "69a79bad", "", ""), "69a79bad-chat");
}

#[test]
fn a_chat_s_first_prompt_is_its_context_alone() {
    let state = StateDir::new("/no/such/state");
    let chat = Job {
        input: "the context",
        ..job(Kind::Chat, false)
    };
    assert_eq!(Options::of(&chat, &state, "id").prompt, "the context");
    let plan = Job {
        input: "the context",
        ..job(Kind::Plan, false)
    };
    assert!(Options::of(&plan, &state, "id")
        .prompt
        .contains("Your words:"));
}
