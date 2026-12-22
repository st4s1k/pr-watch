use super::*;

fn facts(
    notice: Option<&'static str>,
    notice_at: Option<i64>,
    acknowledged: bool,
) -> Facts<'static> {
    Facts {
        severity: "error",
        notice,
        notice_at,
        recovered_at: None,
        acknowledged,
    }
}

#[test]
fn an_error_is_announced_first_then_still_failing_then_not_once_acknowledged() {
    assert_eq!(
        next_notice(&facts(None, None, false), 0, 30),
        Some("failing")
    );
    let told = facts(Some("failing"), Some(0), false);
    assert_eq!(next_notice(&told, 29 * 60, 30), None);
    assert_eq!(next_notice(&told, 30 * 60, 30), Some("still"));
    assert_eq!(
        next_notice(&facts(Some("failing"), Some(0), true), 3600, 30),
        None
    );
    assert_eq!(next_notice(&told, 3600, 0), None, "0 minutes: never again");
    let warning = Facts {
        severity: "warning",
        ..facts(None, None, false)
    };
    assert_eq!(
        next_notice(&warning, 0, 30),
        None,
        "a warning shows only in the panel"
    );
}

#[test]
fn one_failure_met_by_two_repos_is_one_cause() {
    assert_eq!(
        cause("orders watch failed: GitHub: HTTP 401: Bad credentials"),
        cause("web watch failed: GitHub: HTTP 401: Bad credentials")
    );
    assert_eq!(
        cause("web watch failed: GitHub: HTTP 502"),
        cause("orders: GitHub read failed: GitHub: HTTP 502")
    );
    assert_ne!(
        cause("web watch failed: HTTP 401"),
        cause("web watch failed: HTTP 404")
    );
}

#[test]
fn lines_that_differ_only_in_their_repo_are_one_cause() {
    let of = |repo: &str, rest: &str| cause_in(Some(repo), &format!("{repo}{rest}"));
    let other = ": GitHub is signed in as x, not as y: nothing is written there";
    assert_eq!(of("orders", other), of("web", other));
    let since = |at: &str, why: &str| format!(" still failing since {at} UTC: {why}");
    let refused = "Bad credentials (HTTP 401)";
    assert_eq!(
        of("orders", &since("14:02", refused)),
        of("web", &since("14:03", refused))
    );
    assert_ne!(
        of("orders", &since("14:02", refused)),
        of("web", &since("14:02", "Bad gateway (HTTP 502)"))
    );
    assert_ne!(
        cause_in(None, "GitHub: HTTP 401"),
        cause_in(None, "Jira: HTTP 401"),
        "only the record's own repo is cut"
    );
}

#[test]
fn a_fix_that_has_not_stayed_is_the_same_stretch() {
    let mut one = facts(Some("failing"), Some(0), false);
    one.recovered_at = Some(100);
    assert!(fixing(&one, 100 + STAYS_FIXED - 1));
    assert!(!fixing(&one, 100 + STAYS_FIXED));
}
