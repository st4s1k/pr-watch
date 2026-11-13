use super::*;

#[test]
fn code_names_are_found_in_a_text() {
    let text = "Fix OrderService when void_flag is set, see /orders/{id}/void. Not API-12 or Fix.";
    assert_eq!(
        names_in(text),
        ["OrderService", "void_flag", "/orders/{id}/void"]
    );
}

#[test]
fn the_repo_with_the_most_names_wins_and_a_tie_is_no_pick() {
    let counts = |a, b| vec![("orders".to_string(), a), ("ops".to_string(), b)];
    assert_eq!(most(&counts(2, 1)), Some("orders".into()));
    assert_eq!(most(&counts(1, 0)), Some("orders".into()));
    assert_eq!(most(&counts(1, 1)), None);
    assert_eq!(most(&counts(0, 0)), None);
}
