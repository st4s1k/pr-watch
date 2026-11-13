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
        cause("orders watch failed: gh: HTTP 401: Bad credentials"),
        cause("web watch failed: gh: HTTP 401: Bad credentials")
    );
    assert_eq!(
        cause("web watch failed: gh pr list: HTTP 502"),
        cause("orders: GitHub read failed: gh api repos/acme/orders: HTTP 502")
    );
    assert_ne!(
        cause("web watch failed: HTTP 401"),
        cause("web watch failed: HTTP 404")
    );
}

#[test]
fn a_fix_that_has_not_stayed_is_the_same_stretch() {
    let mut one = facts(Some("failing"), Some(0), false);
    one.recovered_at = Some(100);
    assert!(fixing(&one, 100 + STAYS_FIXED - 1));
    assert!(!fixing(&one, 100 + STAYS_FIXED));
}
