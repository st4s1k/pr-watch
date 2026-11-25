use super::*;

fn row(id: &str, after: &[&str]) -> QueueRow {
    QueueRow {
        id: id.into(),
        after: after.iter().map(|a| a.to_string()).collect(),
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
