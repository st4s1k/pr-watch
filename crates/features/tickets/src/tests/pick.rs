use super::*;

const WATCHED: [&str; 3] = ["orders", "ops", "billing"];

#[test]
fn the_tickets_own_words_win_over_the_parents_prs() {
    // ABC-5121: the parent's merged PR is in ops, the ticket's title names orders
    assert_eq!(
        repo(&WATCHED, "Add the void flag to orders", "", &["ops"]),
        Some("orders")
    );
}

#[test]
fn a_name_is_a_whole_word_and_without_one_the_parent_decides() {
    assert_eq!(repo(&WATCHED, "Fix preorders", "", &["ops"]), Some("ops"));
    assert_eq!(repo(&WATCHED, "Fix preorders", "", &[]), None);
    assert_eq!(
        repo(&WATCHED, "Fix it", "", &["ops", "orders"]),
        None,
        "two repos is no pick"
    );
    assert_eq!(
        repo(&WATCHED, "Orders and billing", "", &["ops"]),
        None,
        "its own two names are no pick either"
    );
}

#[test]
fn the_story_names_the_repo_when_the_ticket_and_the_parents_prs_do_not() {
    assert_eq!(
        repo(&WATCHED, "Fix it", "Billing | Retry", &[]),
        Some("billing")
    );
    assert_eq!(repo(&WATCHED, "Fix it", "Orders and billing", &[]), None);
    assert_eq!(
        repo(&WATCHED, "Fix it", "Billing", &["ops"]),
        Some("ops"),
        "the parent's PRs come before the story's words"
    );
}

#[test]
fn the_deployable_line_and_the_components_count_as_the_tickets_own() {
    let own = own_text("Fix it", &["Billing"], "Why\nDeployable: orders");
    assert_eq!(named(&WATCHED, &own), ["orders", "billing"]);
    let own = own_text("Fix it", &[], "Deployable: billing");
    assert_eq!(repo(&WATCHED, &own, "", &["ops"]), Some("billing"));
}
