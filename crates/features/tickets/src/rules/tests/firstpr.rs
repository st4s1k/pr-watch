use super::*;

#[test]
fn parse_base_strips_punctuation() {
    assert_eq!(
        FirstPrPlan::parse_base("Base: main. Nothing this part needs is open.").as_deref(),
        Some("main")
    );
    assert_eq!(
        FirstPrPlan::parse_base("Base: `PRJ-0`; it has the model").as_deref(),
        Some("PRJ-0")
    );
}

#[test]
fn parse_base_strips_comma_and_origin() {
    assert_eq!(
        FirstPrPlan::parse_base("Base: main, because nothing is open").as_deref(),
        Some("main")
    );
    assert_eq!(
        FirstPrPlan::parse_base("Base: origin/release-2").as_deref(),
        Some("release-2")
    );
}

#[test]
fn base_file_names_plan_or_repo_notes() {
    assert_eq!(FirstPrPlan::base_file(None), "plan.md");
    let repo: RepoName = "orders".parse().unwrap();
    assert_eq!(FirstPrPlan::base_file(Some(&repo)), "notes-orders.md");
}

#[test]
fn titled_prefixes_key_only_when_missing() {
    assert_eq!(
        FirstPrPlan::titled("PRJ-1", "Add check"),
        "[PRJ-1] Add check"
    );
    assert_eq!(
        FirstPrPlan::titled("PRJ-1", "PRJ-1: Add check"),
        "PRJ-1: Add check"
    );
}

#[test]
fn pr_key_extracts_repo_and_pull_number() {
    assert_eq!(
        FirstPrPlan::pr_key("orders", "https://github.com/acme/orders/pull/42").as_deref(),
        Some("orders#42")
    );
}

#[test]
fn validate_inputs_requires_pr_or_test_unless_part() {
    let bad = FirstPrPlan::validate_inputs("PRJ-1", false, Some("build"), "Add check").unwrap_err();
    assert!(bad
        .message()
        .contains("say `ticket-workflow step PRJ-1 test` first"));
    assert_eq!(
        FirstPrPlan::validate_inputs("PRJ-1", false, Some("test"), "Title"),
        Ok(())
    );
}

#[test]
fn validate_inputs_rejects_empty_title() {
    assert_eq!(
        FirstPrPlan::validate_inputs("PRJ-1", true, Some("build"), "  "),
        Err(InputRefusal::EmptyTitle)
    );
}

#[test]
fn check_base_refuses_missing_origin_and_names_file() {
    let missing =
        FirstPrPlan::check_base(false, false, false, "PRJ-0", "notes-orders.md").unwrap_err();
    assert!(missing
        .message()
        .contains("Change notes-orders.md's `Base:` line"));
}

#[test]
fn check_base_refuses_merged_non_default_base() {
    let merged = FirstPrPlan::check_base(true, false, true, "PRJ-0", "plan.md").unwrap_err();
    assert!(merged.message().contains("the base PRJ-0 has a merged PR"));
    assert_eq!(
        FirstPrPlan::check_base(true, true, true, "main", "plan.md"),
        Ok(())
    );
}

#[test]
fn check_changes_refuses_unstaged_without_commits_ahead() {
    let empty = FirstPrPlan::check_changes(false, 0, "/work/orders").unwrap_err();
    assert!(empty
        .message()
        .contains("nothing is staged in /work/orders"));
    assert_eq!(FirstPrPlan::check_changes(false, 1, "/work/orders"), Ok(()));
}

#[test]
fn early_open_at_pr_skips_parts() {
    assert_eq!(
        FirstPrPlan::early_open_at_pr("PRJ-1", false, Some("pr"), Some("orders#9")),
        Some("PRJ-1: orders#9 is open, no second PR".into())
    );
    assert_eq!(
        FirstPrPlan::early_open_at_pr("PRJ-1", true, Some("pr"), Some("orders#9")),
        None
    );
}

#[test]
fn claim_and_advance_depend_on_part_and_step() {
    assert!(FirstPrPlan::should_claim_open_pr(true, Some("test")));
    assert!(!FirstPrPlan::should_claim_open_pr(false, Some("test")));
    assert!(FirstPrPlan::should_advance_pr(false, Some("test")));
    assert!(!FirstPrPlan::should_advance_pr(false, Some("pr")));
    assert!(!FirstPrPlan::should_advance_pr(true, Some("test")));
}
