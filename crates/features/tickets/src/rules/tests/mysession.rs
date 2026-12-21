use super::*;

#[test]
fn refusal_checks_ticket_before_story() {
    assert_eq!(
        MySessionPlan::refusal("PRJ-2", Some("PRJ-1"), false, false),
        None
    );
    assert_eq!(
        MySessionPlan::refusal("PRJ-2", Some("PRJ-1"), true, true),
        Some("PR Watch's session is on PRJ-2: Stop it on its card first".into())
    );
    assert_eq!(
        MySessionPlan::refusal("PRJ-2", Some("PRJ-1"), false, true),
        Some("PR Watch's session is on PRJ-1: Stop it on its card first".into())
    );
}

#[test]
fn menu_is_empty_without_claude_or_when_nested_or_done() {
    assert_eq!(
        MySessionPlan::menu(false, true, RowVisibility::Open, "PRJ-1", None, None),
        json!([])
    );
    assert_eq!(
        MySessionPlan::menu(true, true, RowVisibility::Hidden, "PRJ-1", Some("s1"), None),
        json!([])
    );
}

#[test]
fn menu_offers_terminal_when_yours_runs() {
    assert_eq!(
        MySessionPlan::menu(true, false, RowVisibility::Open, "PRJ-1", Some("s1"), None)[0]["act"],
        TERM
    );
}

#[test]
fn menu_offers_start_only_when_startable_and_unrefused() {
    assert_eq!(
        MySessionPlan::menu(true, true, RowVisibility::Open, "PRJ-1", None, None)[0]["act"],
        PRESS
    );
    assert_eq!(
        MySessionPlan::menu(true, true, RowVisibility::Open, "PRJ-1", None, Some("busy")),
        json!([])
    );
}

#[test]
fn kept_repo_requires_known_setting() {
    assert_eq!(
        MySessionPlan::keep_valid_repo(Some("orders"), true),
        Some("orders")
    );
    assert_eq!(MySessionPlan::keep_valid_repo(Some("orders"), false), None);
}

#[test]
fn prompt_refusal_and_release_follow_flags() {
    assert!(MySessionPlan::missing_repo_refusal("PRJ-1").contains("cannot tell which repo"));
    assert_eq!(MySessionPlan::prompt("PRJ-1"), "let's work on PRJ-1");
    assert!(MySessionPlan::should_release_claim(true));
    assert!(!MySessionPlan::should_release_claim(false));
}

#[test]
fn the_already_running_refusal_names_the_menu_item_your_session_row_offers() {
    let menu = MySessionPlan::menu(true, false, RowVisibility::Open, "PRJ-1", Some("s1"), None);
    let label = menu[0]["label"].as_str().unwrap();
    let refusal = MySessionPlan::already_running_refusal();
    assert!(
        refusal.starts_with("Your session on it runs already"),
        "{refusal}"
    );
    assert!(
        refusal.contains(&format!("{label} is in its row's menu")),
        "{refusal}"
    );
}
