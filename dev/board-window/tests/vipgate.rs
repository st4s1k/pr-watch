// A build that began before the usage gate shut goes on, and the gate holds the next start: the board shows the pause on the first
// item that is not building: the pause mark and the grey "Waits for room · 11:40" note.
// (A VIP item no longer starts past a shut gate: 2026-11-16, the dev chat added it.)
mod common;
use common::saved;
use common::*;
use egui_kittest::kittest::Queryable;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::runner::State;
use prw_dev::Board;
use serde_json::json;

/// The feature runner's loop (pane 200)
const LOOP: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

#[test]
fn while_a_build_goes_on_past_the_shut_gate_the_next_item_shows_the_pause() {
    let mut world = Lanes::new("vipgate", LOOP);
    world.gate = Some(GatePause {
        until: "11:40".into(),
        next_look: "10:20".into(),
    });
    let all = world.runners(&[
        "Build paused: 80 % of the window used. Room about 11:40",
        "09:50 paused by the usage gate; looking again about 10:20", // the made-up log adds the day
        "10:05 start: Vip item",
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
        let mut vip = row.clone();
        (vip.title, vip.building, vip.vip, vip.after, vip.waits) =
            ("Vip item".into(), true, true, vec![], String::new());
        let mut next = row;
        (next.title, next.building, next.vip, next.after, next.waits) = (
            "Plain next item".into(),
            false,
            false,
            vec![],
            String::new(),
        );
        q.rows = vec![vip, next];
    });
    let h = drawn_from(Board::new(r), WIDE);
    let shows = |words: &str| h.query_all_by_label_contains(words).count() > 0;
    assert_eq!(runner.state, State::Building, "the runner builds");
    assert!(
        shows("Waits for room · 11:40"),
        "the next item carries the pause mark and the grey words while the build goes on"
    );
}
