// A queue row's Park, VIP and Pause here live in its right-click menu (the maintainer, 2026-10-30: "what if we keep
// only right click menu?"); the paused item's row is amber with a pause mark, and a runner's End is its row's menu.
mod common;
use board_window::Recorder;
use common::{board, first, fold, hover, right_click, running, settle, tall, title, wait_for, READ, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use serde_json::{json, Value};

const TIP: &str = "Right-click: Park, VIP, Pause here";
const STOPS: &str = "Builds stop before this item";

fn read() -> Value {
    serde_json::from_str(READ).unwrap()
}

fn buttons(h: &common::H, name: &str) -> usize {
    h.query_all(By::new().label(name).role(Role::Button)).count()
}

#[test]
fn a_hovered_queue_row_has_no_buttons_and_says_right_click() {
    let mut h = board(WIDE);
    hover(&mut h, &first(&read()["queue"]["next"][0]));
    h.run_steps(4);
    for name in ["Park", "VIP", "Pause here"] {
        assert_eq!(buttons(&h, name), 0, "{name} is drawn on the hovered row");
    }
    assert!(h.query_all_by_label(TIP).count() > 0, "no tip about the right-click");
}

#[test]
fn right_click_opens_park_vip_pause_here_and_each_runs_its_command() {
    let r = read();
    let (full0, full1) = (title(&r["queue"]["next"][0]["title"]), title(&r["queue"]["next"][1]["title"]));
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first(&r["queue"]["next"][1]));
    for name in ["Park", "VIP", "Pause here"] {
        assert_eq!(buttons(&h, name), 1, "no {name} in the menu");
    }
    h.get_by_label("Pause here").click();
    settle(&mut h);
    right_click(&mut h, &first(&r["queue"]["next"][0]));
    h.get_by_label("VIP").click();
    settle(&mut h);
    right_click(&mut h, &first(&r["queue"]["next"][0]));
    h.get_by_label("Park").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 3);
    assert_eq!(
        rec.calls(),
        [
            format!("pause-at queue {full1}"),
            format!("vip queue {full0}"),
            format!("queuedir parkinbox {full0} parked by you")
        ]
    );
}

#[test]
fn the_paused_item_has_the_mark_and_no_pause_line_is_drawn() {
    let mut r = read();
    r["pause_at"] = json!({"queue": r["queue"]["next"][2]["title"]});
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let queue = common::card(&h, "FEATURES QUEUE").frame;
    // the features runner is paused too: its own mark stands on the first waiting row, yours on the third
    let marks: Vec<_> = h
        .query_all_by_label(STOPS)
        .chain(h.query_all_by_label_contains("Builds go on about"))
        .filter(|n| queue.contains(n.rect().center()))
        .collect();
    assert_eq!(marks.len(), 2, "one mark for the paused runner, one for yours");
    let row = h.get_by_label_contains(&first(&r["queue"]["next"][2])).rect().center().y;
    assert!(marks.iter().any(|m| (m.rect().center().y - row).abs() < 3.0), "no mark on the paused row");
    assert_eq!(h.query_all_by_label_contains("Builds pause here").count(), 0);
    assert_eq!(h.query_all_by_label_contains("Paused here by you").count(), 0);
    right_click(&mut h, &first(&r["queue"]["next"][2]));
    h.get_by_label("Remove pause").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["pause-at queue"]);
}

#[test]
fn right_click_on_a_runner_row_ends_its_session() {
    let r = read();
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    fold(&mut h, "Sessions");
    tall(&mut h);
    assert_eq!(buttons(&h, "End"), 0, "a runner row draws an End button");
    let state = format!("busy {} min", r["sessions"]["runner"][0]["minutes"]);
    right_click(&mut h, &state);
    h.get_by_label("End the build session").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["endsession 84603 runner"]);
}

#[test]
fn pause_here_on_the_runners_own_mark_places_a_pause_and_un_vip_runs_unvip() {
    let mut r = read();
    let (full0, first0) = (title(&r["queue"]["next"][0]["title"]), first(&r["queue"]["next"][0]));
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    // the features runner is paused: its mark stands on this row, and Pause here still places yours
    right_click(&mut h, &first0);
    h.get_by_label("Pause here").click();
    settle(&mut h);
    r["queue"]["next"][1]["vip"] = json!(true);
    let full1 = title(&r["queue"]["next"][1]["title"]);
    let mut h2 = running(r.clone(), &rec, WIDE);
    right_click(&mut h2, &first(&r["queue"]["next"][1]));
    h2.get_by_label("un-VIP").click();
    settle(&mut h2);
    wait_for(&mut h2, &rec, 2);
    assert_eq!(rec.calls(), [format!("pause-at queue {full0}"), format!("unvip queue {full1}")]);
}
