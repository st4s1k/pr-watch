use super::QueueCard;
use crate::reader::queue::QueueRow;

#[test]
fn the_builds_mark_skips_a_row_that_needs_a_picture() {
    let held = QueueRow {
        id: "a".into(),
        picture: vec!["~/.pr-watch-dev/mockups/a.png".into()],
        ..QueueRow::default()
    };
    let plain = QueueRow {
        id: "b".into(),
        ..QueueRow::default()
    };
    assert_eq!(QueueCard::gate_row(&[&held, &plain]), Some(1));
}

#[test]
fn yes_is_an_action_only_when_a_row_is_drawn() {
    let plain = QueueRow {
        id: "a".into(),
        ..QueueRow::default()
    };
    let held = QueueRow {
        id: "b".into(),
        picture: vec!["~/.pr-watch-dev/mockups/b.png".into()],
        ..QueueRow::default()
    };
    let drawn = QueueRow {
        id: "c".into(),
        picture: vec!["~/.pr-watch-dev/mockups/c.png".into()],
        drawn: true,
        ..QueueRow::default()
    };
    assert!(QueueCard::actions(&[plain.clone(), held]).is_empty());
    assert_eq!(QueueCard::actions(&[plain, drawn]).len(), 1);
}
