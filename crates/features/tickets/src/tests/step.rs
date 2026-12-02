use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<Step>().unwrap();
}

#[test]
fn the_tables_are_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    assert_eq!(registry.names(), ["step", "question", "comment"]);
    for table in registry.tables() {
        table.check().unwrap();
    }
}

#[test]
fn the_jira_column_and_moving_in_jira() {
    let table = table();
    let leads = |from: &str, event: &str| {
        table
            .next_from(from)
            .find(|row| row.event == event)
            .map(|row| row.to)
    };
    assert_eq!(leads("finishing", "delivered"), Some("moving_jira"));
    assert_eq!(leads("over", "finished_late"), Some("moving_jira"));
    assert_eq!(leads("moving_jira", "in_jira"), Some("done"));
    assert_eq!(leads("moving_jira", "not_now"), Some("done"));
    assert_eq!(leads("moving_jira", "no_way"), Some("your_call"));
    assert_eq!(leads("your_call", "in_jira"), Some("done"));
    assert_eq!(leads("your_call", "not_now"), Some("done"));
    assert_eq!(leads("your_call", "way"), Some("moving_jira"));
    for (step, column) in [
        (Step::YourCall, Some(Column::Merged)),
        (Step::Read, Some(Column::Start)),
        (Step::Build, Some(Column::Start)),
        (Step::Stopped, Some(Column::Start)),
        (Step::Finishing, Some(Column::Start)),
        (Step::Local, Some(Column::Start)),
        (Step::Pr, Some(Column::PrOpened)),
        (Step::MovingJira, Some(Column::Merged)),
        (Step::Over, Some(Column::Merged)),
        (Step::Waits, None),
        (Step::Done, None),
        (Step::NotYours, None),
    ] {
        assert_eq!(step.jira(), column, "{step:?}");
    }
}

#[test]
fn local_work_comes_only_after_finishing_with_a_part_by_hand() {
    let table = table();
    let leads = |from: &str, event: &str| {
        table
            .next_from(from)
            .find(|row| row.event == event)
            .map(|row| row.to)
    };
    assert_eq!(leads("finishing", "by_hand"), Some("local"));
    assert_eq!(leads("local", "worked"), Some("moving_jira"));
    assert_eq!(leads("local", "late"), Some("over"));
    for from in ["pr", "build", "moving_jira", "over"] {
        assert_eq!(leads(from, "by_hand"), None, "{from}");
    }
}
