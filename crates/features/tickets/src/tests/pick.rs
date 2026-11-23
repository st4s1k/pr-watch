use super::*;

const WATCHED: [&str; 3] = ["orders", "ops", "billing"];

#[test]
fn the_tickets_own_words_win_over_the_parents_prs() {
    // ABC-5121: the parent's merged PR is in ops, the ticket's title names orders
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Add the void flag to orders", "", &["ops"]),
        Some("orders")
    );
}

#[test]
fn a_name_is_a_whole_word_and_without_one_the_parent_decides() {
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix preorders", "", &["ops"]),
        Some("ops")
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix preorders", "", &[]),
        None
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "", &["ops", "orders"]),
        None,
        "two repos is no pick"
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Orders and billing", "", &["ops"]),
        None,
        "its own two names are no pick either"
    );
}

#[test]
fn the_story_names_the_repo_when_the_ticket_and_the_parents_prs_do_not() {
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "Billing | Retry", &[]),
        Some("billing")
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "Orders and billing", &[]),
        None
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "Billing", &["ops"]),
        Some("ops"),
        "the parent's PRs come before the story's words"
    );
}

#[test]
fn the_deployable_line_and_the_components_count_as_the_tickets_own() {
    let own = RepoPick::own_text("Fix it", &["Billing"], "Why\nDeployable: orders");
    assert_eq!(
        RepoPick { names: &WATCHED }.named(&own),
        ["orders", "billing"]
    );
    let own = RepoPick::own_text("Fix it", &[], "Deployable: billing");
    assert_eq!(
        RepoPick { names: &WATCHED }.repo(&own, "", &["ops"]),
        Some("billing")
    );
}

#[test]
fn code_names_are_found_in_a_text() {
    let text = "Fix OrderService when void_flag is set, see /orders/{id}/void. Not PRJ-12 or Fix.";
    assert_eq!(
        RepoPick::names_in(text),
        ["OrderService", "void_flag", "/orders/{id}/void"]
    );
}

#[test]
fn the_repo_with_the_most_names_wins_and_a_tie_is_no_pick() {
    let counts = |a, b| vec![("orders".to_string(), a), ("ops".to_string(), b)];
    assert_eq!(RepoPick::most(&counts(2, 1)), Some("orders".into()));
    assert_eq!(RepoPick::most(&counts(1, 0)), Some("orders".into()));
    assert_eq!(RepoPick::most(&counts(1, 1)), None);
    assert_eq!(RepoPick::most(&counts(0, 0)), None);
}

#[test]
fn the_storys_module_line_beats_the_tickets_own_words() {
    // API-5851's shape: the story's line names orders, the ticket's own text names billing
    let story = RepoPick::module_line("Why\nRepo / Module: orders\nMore");
    let own = RepoPick::own_text("Fix billing step", &[], "");
    let pick = RepoPick { names: &WATCHED };
    assert_eq!(pick.by_line("", &story), Some("orders"));
    assert_eq!(
        pick.repo(&own, "", &["orders"]),
        Some("billing"),
        "without the line the own words win"
    );
}

#[test]
fn a_module_line_alone_decides_and_the_tickets_own_line_wins() {
    let pick = RepoPick { names: &WATCHED };
    assert_eq!(pick.by_line("billing", ""), Some("billing"));
    assert_eq!(pick.by_line("billing", "orders"), Some("billing"));
    assert_eq!(RepoPick::module_line("repo/module: Ops"), " ops");
    assert_eq!(RepoPick::module_line("Deployable: ops"), "");
}

#[test]
fn a_module_line_of_an_unwatched_repo_is_no_clue() {
    let pick = RepoPick { names: &WATCHED };
    assert_eq!(pick.by_line("elsewhere", ""), None);
    assert_eq!(pick.by_line("elsewhere", "orders"), Some("orders"));
    assert_eq!(
        pick.by_line("orders and ops", "billing"),
        None,
        "two repos is no pick"
    );
}
