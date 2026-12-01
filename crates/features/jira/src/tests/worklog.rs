use mockall::predicate::eq;
use serde_json::json;

use super::*;
use crate::MockTracker;

fn log(tracker: &MockTracker) -> Worklog<'_> {
    Worklog {
        tracker,
        key: "PRJ-1",
        seconds: 5400,
    }
}

#[test]
fn the_time_is_minutes_hours_and_minutes_or_seconds() {
    for (said, seconds) in [
        ("90m", 5400),
        ("1h 30m", 5400),
        ("5400", 5400),
        ("2h", 7200),
    ] {
        assert_eq!(Worklog::seconds_of(said).unwrap(), seconds, "{said}");
    }
}

#[test]
fn a_time_in_the_wrong_shape_is_refused_in_plain_words() {
    for bad in ["soon", "1.5h", "0", "-5m", ""] {
        let refused = Worklog::seconds_of(bad).unwrap_err();
        assert!(refused.line.contains("time"), "{bad:?}: {}", refused.line);
    }
}

#[test]
fn the_work_is_logged_once_and_a_repeat_says_already_there() {
    for (there, said) in [
        (false, "200 900 5400s on PRJ-1\n"),
        (true, "Already there 900 5400s on PRJ-1\n"),
    ] {
        let mut tracker = MockTracker::new();
        tracker
            .expect_work_log()
            .with(eq("PRJ-1"), eq(json!({"timeSpentSeconds": 5400})))
            .times(1)
            .returning(move |_, _| {
                Ok(if there {
                    Wrote::AlreadyThere("900".into())
                } else {
                    Wrote::Posted("900".into())
                })
            });
        let out = log(&tracker)
            .send(json!({"timeSpentSeconds": 5400}), None)
            .unwrap();
        assert_eq!(out, said);
    }
}

#[test]
fn a_dry_run_shows_the_mention_and_logs_nothing() {
    let mut tracker = MockTracker::new();
    tracker
        .expect_people()
        .returning(|_| Ok(json!([{"accountId": "a-1", "displayName": "AnnLee"}])));
    let request = json!({"comment": prw_core::jira::adf::to_adf("with @AnnLee")});
    let work = Entry {
        seconds: 5400,
        began: 0,
        comment: "",
    };
    let out = log(&tracker).send(request, Some(&work)).unwrap();
    assert!(
        out.starts_with("POST /rest/api/3/issue/PRJ-1/worklog\ntimeSpentSeconds: 5400\n"),
        "{out}"
    );
    assert!(out.contains(r#""type": "mention""#), "{out}");
}

#[test]
fn a_wrong_name_logs_nothing() {
    let mut tracker = MockTracker::new();
    tracker.expect_people().returning(|_| Ok(json!([])));
    let request = json!({"comment": prw_core::jira::adf::to_adf("with @Zed")});
    let refused = log(&tracker).send(request, None).unwrap_err();
    assert!(refused.line.contains("'@Zed'"), "{}", refused.line);
}
