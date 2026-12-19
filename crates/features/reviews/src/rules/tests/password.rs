use super::*;

#[test]
fn own_pr_repo_and_end_args_rules() {
    assert!(PassWordRule::check_own_pr("", None, "orders#1").is_ok());
    assert!(PassWordRule::check_own_pr("s1", Some("orders#1"), "orders#1").is_ok());
    assert!(PassWordRule::check_own_pr("s1", Some("orders#1"), "orders#2").is_err());

    assert!(PassWordRule::check_own_repo("", None, "orders").is_ok());
    assert!(PassWordRule::check_own_repo("s1", Some("orders"), "orders").is_ok());
    assert!(PassWordRule::check_own_repo("s1", Some("orders"), "billing").is_err());

    assert_eq!(
        PassWordRule::parse_end_args(None, true, Some("abc1234")).unwrap(),
        EndArgs {
            verdict: "none",
            head: "abc1234",
        }
    );
    assert!(PassWordRule::parse_end_args(None, false, Some("abc1234")).is_err());
    assert!(PassWordRule::parse_end_args(Some("comment"), false, None).is_err());
}
