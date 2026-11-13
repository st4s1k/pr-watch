use super::*;

fn row(event: &str, from: &str, to: &str) -> MoveRow {
    MoveRow {
        id: 0,
        tbl: "pass".into(),
        key: "orders#1".into(),
        event: event.into(),
        from: from.into(),
        to: to.into(),
        by: "app".into(),
        at: "2026-11-02T10:00:00Z".into(),
        why: String::new(),
        version: 1,
        refused: false,
    }
}

fn states(steps: &[Step]) -> Vec<Reviewed> {
    steps.iter().map(|step| step.to).collect()
}

#[test]
fn a_pass_that_ended_by_done_is_the_cards_state_when_it_is_the_last_move() {
    let pass = [
        row("queue", "", "queued"),
        row("start", "queued", "running"),
        row("done", "running", "ended"),
    ];
    let kept = walk(&pass, Reviewed::Ready);
    assert_eq!(
        states(&kept),
        [Reviewed::Queued, Reviewed::ReviewingNow, Reviewed::Ready]
    );
    let merged = walk(&pass, Reviewed::Merged);
    assert_eq!(
        merged.last().map(|step| step.to),
        Some(Reviewed::AuthorsTurn)
    );
}

#[test]
fn a_stopped_pass_and_a_pause_walk_to_your_turn_and_nowhere() {
    let pass = [
        row("queue", "", "queued"),
        row("start", "queued", "running"),
        row("pause", "running", "paused"),
        row("resume", "paused", "running"),
        row("stop", "running", "ended"),
    ];
    assert_eq!(
        states(&walk(&pass, Reviewed::YourTurn)),
        [Reviewed::Queued, Reviewed::ReviewingNow, Reviewed::YourTurn]
    );
}
