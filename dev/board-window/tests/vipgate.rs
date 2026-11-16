// A VIP item builds past the usage gate (the maintainer, 2026-11-08), and the gate stays shut for the rest: while the
// runner builds the VIP item the first item that is not VIP still waits for the gate. The board shows it paused: the
// amber pause mark ("Builds go on about 11:40") and the grey "waits for the usage gate" note. The runner says only
// "paused by the usage gate" and then "start: <the VIP item>", so the read must not drop the pause at that start.
mod common;
use common::saved;
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::runner::State;
use prw_dev::Board;
use common::*;
use egui_kittest::kittest::Queryable;
use serde_json::json;

/// The feature runner's loop (pane 200)
const LOOP: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

#[test]
fn while_a_vip_builds_past_the_shut_gate_the_next_item_shows_the_pause() {
    let mut world = Lanes::new("vipgate", LOOP);
    world.gate = Some(GatePause { until: "11:40".into(), next_look: "10:20".into() });
    let all = world.runners(&[
        "Build paused: 80 % of the window used. Room about 11:40",
        "09:50 paused by the usage gate; looking again about 10:20", // the made-up log adds the day
        "10:05 start: Vip item",
    ]);
    let runner = all.iter().find(|(k, _)| *k == "queue").unwrap().1.as_ref().expect("the feature runner is read").clone();
    let mut r = saved();
    r["runners"]["queue"] = json!(Ok::<_, String>(runner.clone()));
    queue(&mut r, "queue", |q| {
        let row = q.rows.first().cloned().expect("a queue row to copy");
        let mut vip = row.clone();
        (vip.title, vip.building, vip.vip, vip.after, vip.waits) = ("Vip item".into(), true, true, vec![], String::new());
        let mut next = row;
        (next.title, next.building, next.vip, next.after, next.waits) = ("Plain next item".into(), false, false, vec![], String::new());
        q.rows = vec![vip, next];
    });
    let h = drawn_from(Board::new(r), WIDE);
    let shows = |words: &str| h.query_all_by_label_contains(words).count() > 0;
    assert_eq!(runner.state, State::Building, "the runner builds the VIP item");
    assert!(shows("Builds go on about 11:40"), "the first item that is not VIP carries no pause mark while a VIP builds");
    assert!(shows("waits for the usage gate, goes on 11:40"), "and no gate note");
}

/// The runner's lines for a VIP that goes past the shut gate: the wait ends on a change ("gate changed: going on", which says
/// nothing of the gate itself), then the runner says the gate is still shut for the VIP, then the rest
const PAST: [&str; 4] = [
    "Build paused: 80 % of the window used. Room about 11:40",
    "09:50 paused by the usage gate; looking again about 10:20",
    "10:03 gate changed: going on",
    "10:03 VIP \"Vip item\" builds past the shut usage gate",
];

/// The feature runner as read from these lines after PAST
fn after_past(world: &Lanes, more: &[&str]) -> prw_dev::reader::runner::Runner {
    let said: Vec<&str> = PAST.iter().chain(more).copied().collect();
    world.runners(&said).into_iter().find(|(k, _)| *k == "queue").unwrap().1.expect("the feature runner is read")
}

#[test]
fn a_change_of_the_gate_with_a_vip_past_it_keeps_the_pause_through_the_build() {
    let mut world = Lanes::new("vippast", LOOP);
    world.gate = Some(GatePause { until: "11:40".into(), next_look: "10:20".into() });
    let build = after_past(&world, &["10:04 groom: 1 added to the Queue", "10:07 start: Vip item"]);
    assert_eq!(build.paused.map(|p| p.until), Some("11:40".into()), "the VIP build keeps the shut gate in view");
}

#[test]
fn a_change_of_the_gate_with_no_vip_past_it_ends_the_pause() {
    let world = Lanes::new("vipnot", LOOP);
    let said = ["Build paused: 80 % of the window used. Room about 11:40", "09:50 paused by the usage gate; looking again about 10:20", "10:03 gate changed: going on", "10:07 start: Plain item"];
    let runner = world.runners(&said).into_iter().find(|(k, _)| *k == "queue").unwrap().1.expect("read");
    assert_eq!(runner.paused, None);
}
