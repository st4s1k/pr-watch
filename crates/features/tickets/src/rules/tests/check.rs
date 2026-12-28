use prw_core::cli::reset::Reset;
use prw_core::cli::Cli;
use prw_core::process::STOPPED;
use prw_core::reach::Reach;
use prw_sessions::handover::Continued;
use prw_sessions::limitnotice::LimitNotice;
use prw_sessions::planstop::PlanStop;
use serde_json::json;

use super::*;

const NOW: i64 = 1_793_610_000;

#[test]
fn failed_read_skips_error_report_on_network_drop() {
    let fail = Fail::Network {
        reach: Reach::Lost,
        line: "the answer from https://x.atlassian.net was cut off".into(),
    };
    let read = FailedRead {
        kept: &json!({"rows": [{"key": "PRJ-1"}]}),
        fail: &fail,
        site: "https://jira.example",
        now: NOW,
        seconds: 1.5,
    };
    assert_eq!(read.report_action(), None);
    let updated = read.updated_kept();
    assert_eq!(updated["failedAt"], "2026-11-02T09:00:00Z");
    assert_eq!(updated["refused"], false);
    assert_eq!(read.step().state, "failed");
}

#[test]
fn failed_read_reports_refused_http_and_stopped_errors() {
    for (fail, is_refused) in [
        (
            Fail::Refused("Jira refused the login (HTTP 401)".into()),
            true,
        ),
        (
            Fail::Failed {
                status: Some(404),
                line: "HTTP 404: Not Found".into(),
            },
            false,
        ),
        (
            Fail::Failed {
                status: None,
                line: format!("jira {STOPPED}"),
            },
            false,
        ),
    ] {
        let read = FailedRead {
            kept: &Value::Null,
            fail: &fail,
            site: "https://jira.example",
            now: NOW,
            seconds: 0.2,
        };
        assert!(read.report_action().is_some());
        assert_eq!(read.updated_kept()["refused"], is_refused);
    }
}

#[test]
fn a_failed_read_says_what_jira_did() {
    let tried_again = "It is tried again at the next check.";
    for (fail, summary, hint) in [
        (
            Fail::Network {
                reach: Reach::Lost,
                line: "offline".into(),
            },
            "Jira did not answer",
            None,
        ),
        (
            Fail::Refused("Jira refused the login (HTTP 401)".into()),
            "Jira refused your login",
            Some(tried_again),
        ),
        (
            Fail::Failed {
                status: None,
                line: "Jira answered with no tickets, after a read of 1".into(),
            },
            "Jira answered with no tickets",
            Some(
                "PR Watch keeps the last list. When Jira still answers so after 15 minutes, \
                 My tickets shows no tickets.",
            ),
        ),
        (
            Fail::Failed {
                status: Some(404),
                line: "HTTP 404: Not Found".into(),
            },
            "The read of Jira failed",
            Some(tried_again),
        ),
    ] {
        let read = FailedRead {
            kept: &Value::Null,
            fail: &fail,
            site: "https://jira.example",
            now: NOW,
            seconds: 0.2,
        };

        let step = read.step();
        assert_eq!((step.state, step.summary.as_str()), ("failed", summary));
        assert_eq!(step.lines, [(fail.to_string(), true)]);
        let said = read.report_action().map(|action| {
            let Action::Report { hint, .. } = action else {
                panic!("not a report: {action:?}");
            };
            hint.unwrap()
        });
        assert_eq!(said.as_deref(), hint);
    }
}

#[test]
fn login_check_maps_missing_site_or_login_to_skip_reason() {
    assert_eq!(
        LoginCheck::skip_reason(&Fail::NoSite("any".into())),
        Some("not set up")
    );
    assert_eq!(
        LoginCheck::skip_reason(&Fail::NoLogin("any".into())),
        Some("no Jira login: paste a token in Settings › Accounts")
    );
    assert_eq!(
        LoginCheck::skip_reason(&Fail::Failed {
            status: Some(500),
            line: "boom".into(),
        }),
        None
    );
}

#[test]
fn is_young_requires_under_60_seconds_and_no_failed_at() {
    assert!(TicketAge::is_young(Some(1000), true, 1059));
    assert!(!TicketAge::is_young(Some(1000), true, 1060));
    assert!(!TicketAge::is_young(Some(1000), false, 1010));
    assert!(!TicketAge::is_young(None, true, 1010));
}

#[test]
fn fetch_apply_maps_ok_to_keep_and_err_to_failed() {
    let ok = Ok(std::sync::Arc::new(json!({"rows": []})));
    assert!(matches!(
        FetchApply::decide(&ok),
        ApplyOutcome::KeepAndClose(_)
    ));
    let err = Err(Fail::Failed {
        status: Some(500),
        line: "down".into(),
    });
    assert!(matches!(FetchApply::decide(&err), ApplyOutcome::Failed(_)));
}

fn limit_line(said: &str, reset: Reset, continued: &Continued) -> Option<String> {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    LimitNotice {
        key: "PRJ-7",
        stop: &PlanStop {
            cli: Cli::Claude,
            pool: "claude",
            said: said.into(),
            reset,
        },
        continued,
    }
    .line()
}

#[test]
fn a_limit_notice_says_how_the_session_goes_on() {
    let nine_pm = clock::parse("2025-11-02T21:00:00Z").unwrap();
    let line =
        |continued: Continued| limit_line("hit limit", Reset::Named(nine_pm), &continued).unwrap();
    assert_eq!(
        line(Continued::As("PRJ-7-build-2".parse().unwrap())),
        "PRJ-7: Claude Code hit its limit (hit limit), continued as PRJ-7-build-2"
    );
    assert_eq!(
        line(Continued::CouldNot {
            other: Cli::Agy,
            why: "agy down".into()
        }),
        "PRJ-7: Claude Code hit its limit (hit limit), could not go on with Antigravity: agy down"
    );
    assert_eq!(
        line(Continued::NotPossible),
        "PRJ-7: Claude Code hit its limit, goes on after 21:00 UTC"
    );
}

#[test]
fn a_limit_notice_promises_no_going_on_for_a_guessed_reset_or_a_fable_limit() {
    let nine_pm = clock::parse("2025-11-02T21:00:00Z").unwrap();
    let line = |said: &str| limit_line(said, Reset::Guessed(nine_pm), &Continued::NotPossible);
    assert_eq!(
        line("You've hit your monthly spend limit").as_deref(),
        Some("PRJ-7: Claude Code hit its limit (You've hit your monthly spend limit), PR Watch tries again after 21:00 UTC")
    );
    assert_eq!(line("You've reached your Fable limit"), None);
}

#[test]
fn failed_read_names_its_site_and_preserves_the_kept_rows_and_their_site() {
    let fail = Fail::NoSite("missing".into());
    let read = FailedRead {
        kept: &json!({"site": "https://old.example", "rows": [{"key": "PRJ-9"}], "other": 1}),
        fail: &fail,
        site: "https://jira.example",
        now: NOW,
        seconds: 0.1,
    };
    let updated = read.updated_kept();
    assert_eq!(updated["failedSite"], "https://jira.example");
    assert_eq!(updated["site"], "https://old.example");
    assert_eq!(updated["rows"], json!([{"key": "PRJ-9"}]));
}

#[test]
fn login_check_returns_none_for_network_error() {
    let fail = Fail::Network {
        reach: Reach::Lost,
        line: "offline".into(),
    };
    assert_eq!(LoginCheck::skip_reason(&fail), None);
}

#[test]
fn is_young_returns_true_at_zero_elapsed() {
    assert!(TicketAge::is_young(Some(1000), true, 1000));
}

#[test]
fn an_empty_answer_is_counted_from_its_first_and_any_other_failure_takes_the_row_away() {
    let empty = Fail::Failed {
        status: None,
        line: "Jira answered with no tickets, after a read of 1".into(),
    };
    let network = Fail::Network {
        reach: Reach::Lost,
        line: "offline".into(),
    };
    let row = json!([{"key": "PRJ-1"}]);
    let before = NOW - 60;
    let after = NOW + 60;
    for (fail, kept, expected) in [
        (&empty, json!({"rows": row}), Some((1, NOW))),
        (
            &empty,
            json!({"rows": row, "emptyReads": 1, "emptySince": before}),
            Some((2, before)),
        ),
        (
            &empty,
            json!({"rows": row, "emptyReads": 2}),
            Some((1, NOW)),
        ),
        (
            &empty,
            json!({"rows": row, "emptyReads": 2, "emptySince": after}),
            Some((1, NOW)),
        ),
        (
            &network,
            json!({"rows": row, "emptyReads": 2, "emptySince": before}),
            None,
        ),
    ] {
        let updated = FailedRead {
            kept: &kept,
            fail,
            site: "https://jira.example",
            now: NOW,
            seconds: 0.1,
        }
        .updated_kept();

        let (count, since) = expected.unzip();
        assert_eq!(
            updated.get("emptyReads"),
            count.map(|one| json!(one)).as_ref()
        );
        assert_eq!(
            updated.get("emptySince"),
            since.map(|one| json!(one)).as_ref()
        );
        assert_eq!(updated["rows"], row);
        assert_eq!(updated["failedAt"], "2026-11-02T09:00:00Z");
        assert_eq!(updated["refused"], false);
    }
}
