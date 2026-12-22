use prw_dev::reader::partsrow::PartsRow;
use prw_dev::reader::queue::{excluded_for_lane, matches_in_flight, QueueRow};
use prw_dev::reader::runner::{Runner, State};
use prw_dev::reader::shipping::{Ship, StageState};
use prw_dev::Error;

fn row(id: &str, after: &[&str]) -> QueueRow {
    QueueRow {
        id: id.into(),
        after: after.iter().map(std::string::ToString::to_string).collect(),
        ..QueueRow::default()
    }
}

#[test]
fn a_row_that_waits_sits_right_after_the_item_it_needs() {
    let (a, b, c) = (row("a", &["c"]), row("b", &[]), row("c", &[]));
    let order: Vec<&str> = QueueRow::by_needs(vec![&a, &b, &c])
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(order, ["b", "c", "a"]);
    let next = QueueRow::by_needs(vec![&a, &b, &c]);
    assert_eq!(a.after_note(&next), "after c");
    assert_eq!(b.after_note(&next), "", "no need, no note");
    let looped = (row("x", &["y"]), row("y", &["x"]));
    assert_eq!(
        QueueRow::by_needs(vec![&looped.0, &looped.1]).len(),
        2,
        "a loop of needs: as it stood"
    );
}

#[test]
fn a_claim_costs_the_estimate_left_for_the_parts_after_the_running_one() {
    let at = |building: bool, parts: Option<(u32, u32)>| QueueRow {
        building,
        cost: Some(3.0),
        parts: parts.map(|(part, total)| PartsRow {
            part,
            total: Some(total),
            ..PartsRow::default()
        }),
        ..QueueRow::default()
    };
    assert_eq!(at(false, None).claim_cost(), 3.0);
    assert_eq!(at(true, None).claim_cost(), 3.0);
    assert_eq!(at(false, Some((4, 6))).claim_cost(), 3.0);
    assert!((at(true, Some((13, 15))).claim_cost() - 0.4).abs() < 1e-9);
}

fn picture_row(drawn: bool, no_agent: bool) -> QueueRow {
    QueueRow {
        picture: vec!["sheet".into()],
        drawn,
        no_agent,
        ..QueueRow::default()
    }
}

#[test]
fn a_row_whose_picture_is_drawn_waits_for_the_yes() {
    assert_eq!(
        picture_row(true, true).picture_words(),
        "picture drawn, waits for your Yes"
    );
}

#[test]
fn a_row_whose_picture_is_missing_says_it_needs_one() {
    assert_eq!(
        picture_row(false, true).picture_words(),
        "needs a picture, start the mockup agent"
    );
    assert_eq!(picture_row(false, false).picture_words(), "needs a picture");
    assert_eq!(QueueRow::default().picture_words(), "");
}

#[test]
fn shipping_workers_are_excluded_from_queue_and_waiting_count() {
    let shipping = |title: &str| Runner {
        running: true,
        state: State::Shipping,
        paused: None,
        stopped: None,
        bugs_wait: 0,
        building: None,
        ship: Some(Ship::begun(
            "abc1234".into(),
            title.into(),
            StageState::Running,
        )),
        mac_held: String::new(),
        wait_for: String::new(),
        release_suite: false,
    };
    let runners: Vec<(&'static str, Result<Runner, Error>)> = vec![
        (
            "bugs",
            Ok(shipping("First bug title (from its parked build def5678)")),
        ),
        ("bugs2", Ok(shipping("Second bug title shortened"))),
        ("bugs3", Ok(shipping("Third bug title full"))),
    ];
    let excluded = excluded_for_lane("bugs", &runners);
    let queued = [
        "First bug title",
        "Second bug title shortened in commit subject",
        "Third bug title full",
    ];
    let remaining: Vec<&&str> = queued
        .iter()
        .filter(|item| !excluded.iter().any(|t| matches_in_flight(t, item)))
        .collect();
    assert_eq!(remaining, Vec::<&&str>::new());
}
