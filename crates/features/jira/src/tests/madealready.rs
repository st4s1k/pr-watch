use mockall::predicate::eq;
use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::TicketKey;
use serde_json::json;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn yours(key: &str, summary: &str, parent: Option<&str>) -> Ticket {
    let mut fields = json!({"summary": summary});
    if let Some(parent) = parent {
        fields["parent"] = json!({"key": parent});
    }
    Ticket::from_rest(json!({"key": key, "fields": fields}), None, &[], false).unwrap()
}

fn made_at(key: &str, created: &str) -> Ticket {
    Ticket {
        created: created.into(),
        ..yours(key, "A task", None)
    }
}

fn answering(
    parent: Option<TicketKey>,
    minutes: u64,
    answer: Result<Vec<Ticket>, Fail>,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(parent), eq(minutes))
        .times(1)
        .return_once(move |_, _, _| answer);
    board
}

fn listing(parent: Option<TicketKey>, found: Vec<Ticket>) -> MockTicketBoard {
    answering(parent, 10, Ok(found))
}

#[test]
fn a_ticket_with_the_same_summary_under_the_same_parent_is_found() {
    let board = listing(
        Some(tk("PRJ-100")),
        vec![
            yours("PRJ-7", "Another task", Some("PRJ-100")),
            yours("PRJ-8", "A task", Some("PRJ-100")),
        ],
    );

    let found =
        MadeAlready::new(&board).find("PRJ", Some(&tk("PRJ-100")), "A task", LookBack::JustNow);

    assert_eq!(found.unwrap(), Some(tk("PRJ-8")));
}

#[test]
fn a_ticket_with_the_same_summary_under_another_parent_is_not_found() {
    let board = listing(
        Some(tk("PRJ-7")),
        vec![yours("PRJ-8", "A task", Some("PRJ-100"))],
    );

    let found =
        MadeAlready::new(&board).find("PRJ", Some(&tk("PRJ-7")), "A task", LookBack::JustNow);

    assert_eq!(found.unwrap(), None);
}

#[test]
fn with_no_parent_a_ticket_of_the_project_with_the_same_summary_is_found() {
    let board = listing(None, vec![yours("PRJ-8", "A task", Some("PRJ-100"))]);

    let found = MadeAlready::new(&board).find("PRJ", None, "A task", LookBack::JustNow);

    assert_eq!(found.unwrap(), Some(tk("PRJ-8")));
}

#[test]
fn a_look_jira_does_not_answer_is_a_failure() {
    let board = answering(
        None,
        10,
        Err(Fail::Failed {
            status: None,
            line: "no answer".into(),
        }),
    );

    let found = MadeAlready::new(&board).find("PRJ", None, "A task", LookBack::JustNow);

    assert!(found.is_err());
}

const PRESSED: &str = "2026-11-01T14:05:00Z";

fn pressed_at() -> i64 {
    crate::issue::time(PRESSED).unwrap()
}

fn half_an_hour_on() -> LookBack {
    LookBack::ToPress {
        pressed: pressed_at(),
        now: pressed_at() + 1800,
    }
}

fn found_after_the_press(listed: Vec<Ticket>) -> Result<Option<TicketKey>, Fail> {
    let board = answering(None, 40, Ok(listed));
    MadeAlready::new(&board).find("PRJ", None, "A task", half_an_hour_on())
}

#[test]
fn a_look_back_covers_the_whole_minutes_since_the_press_and_ten_more() {
    for (since, minutes) in [(0, 10), (1, 11), (60, 11), (61, 12), (1800, 40), (-60, 10)] {
        let look = LookBack::ToPress {
            pressed: pressed_at(),
            now: pressed_at() + since,
        };
        assert_eq!(look.minutes(), minutes, "{since} s");
    }
}

#[test]
fn a_ticket_made_before_the_press_is_passed_over_for_the_one_made_after_it() {
    let found = found_after_the_press(vec![
        made_at("PRJ-7", "2026-11-01T14:00:00.000+0000"),
        made_at("PRJ-8", "2026-11-01T14:05:02.000+0000"),
    ]);

    assert_eq!(found.unwrap(), Some(tk("PRJ-8")));
}

#[test]
fn jiras_clock_may_be_a_minute_behind_the_press_and_no_more() {
    for (created, taken) in [
        ("2026-11-01T14:04:00.000+0000", Some(tk("PRJ-8"))),
        ("2026-11-01T16:04:00.000+0200", Some(tk("PRJ-8"))),
        ("2026-11-01T14:03:59.000+0000", None),
    ] {
        let found = found_after_the_press(vec![made_at("PRJ-8", created)]);

        assert_eq!(found.unwrap(), taken, "{created}");
    }
}

#[test]
fn a_match_whose_creation_time_cannot_be_read_is_a_failure() {
    let found = found_after_the_press(vec![made_at("PRJ-8", "")]);

    assert!(found.is_err());
}
