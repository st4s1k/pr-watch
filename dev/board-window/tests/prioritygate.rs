use crate::common;
use common::saved;
use common::*;
use egui_kittest::kittest::Queryable;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::items::Priority;
use prw_dev::reader::runner::State;
use prw_dev::Board;
use serde_json::json;

const LOOP: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

#[test]
fn while_a_build_goes_on_past_the_shut_gate_the_next_item_shows_the_pause() {
    let mut world = Lanes::new("prioritygate", LOOP);
    world.gate = Some(GatePause {
        until: "11:40".into(),
        next_look: "10:20".into(),
    });
    let all = world.runners(&[
        "Build paused: 80 % of the window used. Room about 11:40",
        "09:50 paused by the usage gate; looking again about 10:20",
        "10:05 start: Urgent item",
    ]);
    let runner = all
        .iter()
        .find(|(k, _)| *k == "queue")
        .unwrap()
        .1
        .as_ref()
        .expect("the feature runner is read")
        .clone();
    let mut r = saved();
    r["runners"]["queue"] = json!(Ok::<_, String>(runner.clone()));
    queue(&mut r, "queue", |q| {
        let row = q.rows.first().cloned().expect("a queue row to copy");
        let mut urgent = row.clone();
        (
            urgent.title,
            urgent.building,
            urgent.priority,
            urgent.after,
            urgent.waits,
        ) = (
            "Urgent item".into(),
            true,
            Priority::Urgent,
            vec![],
            String::new(),
        );
        let mut next = row;
        (
            next.title,
            next.building,
            next.priority,
            next.after,
            next.waits,
        ) = (
            "High next item".into(),
            false,
            Priority::High,
            vec![],
            String::new(),
        );
        q.rows = vec![urgent, next];
    });
    let h = drawn_from(Board::new(r), WIDE);
    let shows = |words: &str| h.query_all_by_label_contains(words).count() > 0;
    assert_eq!(runner.state, State::Building, "the runner builds");
    assert!(
        shows("Waits for room until 11:40"),
        "a high item next carries the pause mark and the grey words while the build goes on"
    );
}
