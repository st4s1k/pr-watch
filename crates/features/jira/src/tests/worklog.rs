use mockall::predicate::eq;
use prw_core::jira::ticket::Person;
use prw_core::jira::WorklogEntry;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn log(board: &MockTicketBoard) -> Worklog<'_> {
    Worklog {
        board,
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
        let mut board = MockTicketBoard::new();
        board
            .expect_log_work()
            .with(eq(tk("PRJ-1")), eq(WorklogEntry::with_text(5400, 0, "")))
            .times(1)
            .returning(move |_, _| {
                Ok(if there {
                    Wrote::AlreadyThere("900".into())
                } else {
                    Wrote::Posted("900".into())
                })
            });
        let out = log(&board)
            .send(WorklogEntry::with_text(5400, 0, ""), false)
            .unwrap();
        assert_eq!(out, said);
    }
}

#[test]
fn a_dry_run_shows_the_mention_and_logs_nothing() {
    let mut board = MockTicketBoard::new();
    board.expect_find_people().returning(|_| {
        Ok(vec![Person {
            account_id: "a-1".parse().ok(),
            display_name: "AnnLee".into(),
            active: true,
            ..Person::default()
        }])
    });
    let work = WorklogEntry::with_text(5400, 0, "with @AnnLee");
    let out = log(&board).send(work, true).unwrap();
    assert!(
        out.starts_with("POST /rest/api/3/issue/PRJ-1/worklog\ntimeSpentSeconds: 5400\n"),
        "{out}"
    );
    assert!(out.contains(r#""type": "mention""#), "{out}");
}

#[test]
fn a_wrong_name_logs_nothing() {
    let mut board = MockTicketBoard::new();
    board.expect_find_people().returning(|_| Ok(Vec::new()));
    let work = WorklogEntry::with_text(5400, 0, "with @Zed");
    let refused = log(&board).send(work, false).unwrap_err();
    assert!(refused.line.contains("'@Zed'"), "{}", refused.line);
}
