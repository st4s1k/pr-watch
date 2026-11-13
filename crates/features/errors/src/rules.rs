//! When an error is announced: the first time in each stretch, "still failing" every `errors.still_failing_minutes`
//! while it goes on, "works again" once it stayed fixed. Rules only: records.rs keeps them and sends the notice.
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::statedir::StateDir;

use crate::text;

pub const SEVERITIES: [&str; 4] = ["info", "warning", "error", "critical"];
/// An acknowledged error this long quiet comes back when it happens again (unless its caller says when it works again).
pub const REOPEN_AFTER: i64 = 60 * 60;
/// An announced error fixed this long is announced as working again; one back before that goes on in the same stretch.
pub const STAYS_FIXED: i64 = 10 * 60;
const STILL_FAILING_MINUTES: i64 = 30;
/// Errors with one cause announced this close (seconds) are one notification.
pub const SAME_CAUSE: i64 = 10 * 60;

/// What the rules need of a record.
pub struct Facts<'a> {
    pub severity: &'a str,
    pub notice: Option<&'a str>,
    pub notice_at: Option<i64>,
    pub recovered_at: Option<i64>,
    pub acknowledged: bool,
}

/// True while an announced error works again but has not stayed so: "works again" is not said yet, and if it happens
/// again now, that is the same stretch.
pub fn fixing(facts: &Facts, now: i64) -> bool {
    matches!(facts.notice, Some("failing" | "still"))
        && facts
            .recovered_at
            .is_some_and(|fixed| now - fixed < STAYS_FIXED)
}

/// How often "still failing" is said, in minutes (0: never).
pub fn still_failing_minutes(state_dir: &StateDir) -> i64 {
    Settings::of(state_dir).setting("errors")["still_failing_minutes"]
        .as_i64()
        .map_or(STILL_FAILING_MINUTES, |minutes| minutes.max(0))
}

/// What to announce about a record just counted: "failing", "still", or nothing. Only an error or critical one.
pub fn next_notice(facts: &Facts, now: i64, every_minutes: i64) -> Option<&'static str> {
    if !matches!(facts.severity, "error" | "critical") {
        return None;
    }
    let told = facts
        .notice_at
        .filter(|_| matches!(facts.notice, Some("failing" | "still")));
    let Some(told) = told else {
        return Some("failing");
    };
    if facts.acknowledged || every_minutes == 0 {
        return None;
    }
    (now - told >= every_minutes * 60).then_some("still")
}

/// What errors must share to be one notification: the failure itself, whatever repo, step or gh command met it
/// ("orders watch failed: gh: HTTP 401" and "web watch failed: gh: HTTP 401" are gh logged out, once).
pub fn cause(message: &str) -> String {
    let said = message
        .split_once(" failed: ")
        .map_or(message, |(_, why)| why);
    text::key("", without_gh_command(said), None)
}

/// A failure without the `gh pr list: ` gh puts in front of it.
fn without_gh_command(said: &str) -> &str {
    said.strip_prefix("gh ")
        .and_then(|rest| rest.split_once(": "))
        .filter(|(command, _)| !command.contains(':'))
        .map_or(said, |(_, failure)| failure)
}

/// (text, subtitle) of an announcement.
pub fn notice_text(
    notice: &str,
    severity: &str,
    source: &str,
    message: &str,
    since: i64,
) -> (String, String) {
    let name = match severity.split_at_checked(1) {
        Some((first, rest)) => format!("{}{rest}", first.to_uppercase()),
        None => severity.to_string(),
    };
    match notice {
        "recovered" => {
            let text = match message.split_once(" failed") {
                Some((what, _)) => format!("{what} works again"),
                None => format!("Fixed: {message}"),
            };
            (text, format!("Recovered · {source}"))
        }
        "still" => (
            format!("Still failing since {}: {message}", clock::stamp(since)),
            format!("{name} · {source}"),
        ),
        _ => (message.to_string(), format!("{name} · {source}")),
    }
}

#[cfg(test)]
mod tests {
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
}
