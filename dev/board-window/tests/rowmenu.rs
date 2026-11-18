// A queue row's Park, VIP and Pause here live in its right-click menu (the maintainer, 2026-10-30: "what if we keep
// only right click menu?"); the paused item's row is amber with a pause mark, and a runner's End is its row's menu.
mod common;
use common::{next, saved};
use prw_dev::reader::errors::Status;
use prw_dev::reader::vipneeds::Lifter;
use prw_dev::Recorder;
use common::{board, first, fold, hover, right_click, running, settle, tall, title, wait_for, WIDE};
use eframe::egui::{self, pos2};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use serde_json::{json, Value};

const TIP: &str = "Right-click: Park, VIP, Pause here";
/// A window narrow enough to cut the queue's first title
const CUT_AT: f32 = 700.0;
const STOPS: &str = "Builds stop before this item";

fn read() -> Value {
    saved()
}

fn buttons(h: &common::H, name: &str) -> usize {
    h.query_all(By::new().label(name).role(Role::Button)).count()
}

#[test]
fn a_hovered_queue_row_has_no_buttons_and_says_right_click() {
    let mut h = board(WIDE);
    hover(&mut h, &first(&next(&read(), "queue", 0)));
    h.run_steps(4);
    for name in ["Park", "VIP", "Pause here"] {
        assert_eq!(buttons(&h, name), 0, "{name} is drawn on the hovered row");
    }
    assert!(h.query_all_by_label(TIP).count() > 0, "no tip about the right-click");
}

#[test]
fn right_click_opens_park_vip_pause_here_and_each_runs_its_command() {
    let r = read();
    let (full0, full1) = (title(&next(&r, "queue", 0)["title"]), title(&next(&r, "queue", 1)["title"]));
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first(&next(&r, "queue", 1)));
    for name in ["Park", "VIP", "Pause here"] {
        assert_eq!(buttons(&h, name), 1, "no {name} in the menu");
    }
    h.get_by_label("Pause here").click();
    settle(&mut h);
    right_click(&mut h, &first(&next(&r, "queue", 0)));
    h.get_by_label("VIP").click();
    settle(&mut h);
    right_click(&mut h, &first(&next(&r, "queue", 0)));
    h.get_by_label("Park").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 3);
    assert_eq!(
        rec.calls(),
        [
            format!("pause-at queue {full1}"),
            format!("vip queue {full0}"),
            format!("park - parked by you {full0} app")
        ]
    );
}

#[test]
fn the_paused_item_has_the_mark_and_no_pause_line_is_drawn() {
    let mut r = read();
    let third = common::title(&next(&r, "queue", 2)["title"]);
    common::set_here(&mut r, "queue", &third);
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let queue = common::card(&h, "FEATURES QUEUE").frame;
    // the features runner is paused too: its own mark stands on the first waiting row, yours on the third
    let marks: Vec<_> = h
        .query_all_by_label(STOPS)
        .chain(h.query_all(By::new().label_contains("Waits for room").role(eframe::egui::accesskit::Role::Image)))
        .filter(|n| queue.contains(n.rect().center()))
        .collect();
    assert_eq!(marks.len(), 2, "one mark for the paused runner, one for yours");
    let row = h.get_by_label_contains(&first(&next(&r, "queue", 2))).rect().center().y;
    assert!(marks.iter().any(|m| (m.rect().center().y - row).abs() < 3.0), "no mark on the paused row");
    assert_eq!(h.query_all_by_label_contains("Builds pause here").count(), 0);
    assert_eq!(h.query_all_by_label_contains("Paused here by you").count(), 0);
    right_click(&mut h, &first(&next(&r, "queue", 2)));
    h.get_by_label("Unpause").click();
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
    assert_eq!(rec.calls(), ["endsession 403 runner"]);
}

#[test]
fn pause_here_on_the_runners_own_mark_places_a_pause_and_un_vip_runs_unvip() {
    let mut r = read();
    let (full0, first0) = (title(&next(&r, "queue", 0)["title"]), first(&next(&r, "queue", 0)));
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    // the features runner is paused: its mark stands on this row, and Pause here still places yours
    right_click(&mut h, &first0);
    h.get_by_label("Pause here").click();
    settle(&mut h);
    common::queue(&mut r, "queue", |q| q.rows[1].vip = true);
    let full1 = title(&next(&r, "queue", 1)["title"]);
    let mut h2 = running(r.clone(), &rec, WIDE);
    right_click(&mut h2, &first(&next(&r, "queue", 1)));
    h2.get_by_label("un-VIP").click();
    settle(&mut h2);
    wait_for(&mut h2, &rec, 2);
    assert_eq!(rec.calls(), [format!("pause-at queue {full0}"), format!("unvip queue {full1}")]);
}

/// How many hover texts are shown now: the tooltips the last frame kept open
fn tips_shown(h: &common::H) -> usize {
    h.ctx
        .memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Tooltip).count())
}

/// How many times `words` is painted now: a hover text is painted as a label of its own
fn painted(h: &common::H, words: &str) -> usize {
    common::texts_and_dots(h).0.iter().filter(|t| t.words == words).count()
}

/// Hovers the middle of the node called `name` of `role`, the `nth` of them
fn hover_node(h: &mut common::H, name: &str, role: Role, nth: usize) {
    let at = h.query_all(By::new().label(name).role(role)).nth(nth).unwrap_or_else(|| panic!("no {name}")).rect().center();
    h.hover_at(at);
    h.run_steps(8);
}

/// One hover text at a time on a row (the maintainer, 2026-10-31: "there are two conflicting tooltips in queues, vip,
/// park, pause and the full text"): over a cut title only the full title, not the row's tip too
#[test]
fn a_cut_title_shows_only_the_full_title() {
    let r = read();
    let mut h = board(CUT_AT);
    let full = title(&next(&r, "queue", 0)["title"]).replace('`', ""); // a code piece is painted without its marks
    assert_eq!(painted(&h, &full), 1, "the title itself is painted once");
    hover(&mut h, &first(&next(&r, "queue", 0)));
    h.run_steps(8);
    assert_eq!(tips_shown(&h), 1, "more than one hover text over a cut title");
    assert_eq!(painted(&h, &full), 2, "the full title is the text shown, beside the title itself");
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

/// ... over the pause mark only its own text
#[test]
fn the_pause_mark_shows_only_its_own_text() {
    let mut h = board(WIDE);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    let mark = h
        .query_all_by_label(STOPS)
        .chain(h.query_all(By::new().label_contains("Waits for room").role(eframe::egui::accesskit::Role::Image)))
        .find(|n| frame.contains(n.rect().center()))
        .expect("a pause mark on the features queue")
        .rect()
        .center();
    h.hover_at(mark);
    h.run_steps(8);
    assert_eq!(tips_shown(&h), 1, "more than one hover text over the pause mark");
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

/// ... also in an open row that draws the item's parts list: its list rows do not take the row's marks' texts away
#[test]
fn the_pause_mark_of_an_open_row_with_parts_shows_only_its_own_text() {
    use prw_dev::reader::parts::{PartLine, PartMark};
    use prw_dev::reader::partsrow::PartsRow;
    let mut r = read();
    let full = title(&next(&r, "queue", 1)["title"]);
    common::set_here(&mut r, "queue", &full);
    let list = (1..=4).map(|n| PartLine { n, mark: if n == 1 { PartMark::Done } else if n == 2 { PartMark::Hand } else { PartMark::ToCome }, when: String::new(), commit: String::new(), words: format!("the oak part {n}") }).collect();
    let parts = PartsRow { part: 2, total: Some(4), id: "oak".into(), list, queued: true, ..PartsRow::default() };
    common::queue(&mut r, "queue", |q| q.rows.iter_mut().for_each(|x| x.parts = Some(parts.clone())));
    for open in 0..3 {
        let mut h = running(r.clone(), &Recorder::new(), WIDE);
        h.state_mut().opened = Some(("FEATURES QUEUE".into(), title(&next(&r, "queue", open)["title"])));
        settle(&mut h);
        assert!(h.query_all_by_label_contains("the oak part 4").next().is_some(), "the open row draws its list");
        let frame = common::card(&h, "FEATURES QUEUE").frame;
        let mark = h
            .query_all_by_label(STOPS)
            .chain(h.query_all(By::new().label_contains("Waits for room").role(eframe::egui::accesskit::Role::Image)))
            .find(|n| frame.contains(n.rect().center()))
            .expect("a pause mark on the features queue")
            .rect()
            .center();
        h.hover_at(mark);
        h.run_steps(8);
        assert_eq!(tips_shown(&h), 1, "row {open} open: more than one hover text over the pause mark");
        assert_eq!(painted(&h, TIP), 0, "row {open} open: the row's tip is shown too");
    }
}

/// ... where nothing under the pointer has a text of its own, the row's tip alone
#[test]
fn the_size_cell_shows_the_row_tip() {
    let r = read();
    let mut h = board(WIDE);
    let row = h.get_by_label_contains(&first(&next(&r, "queue", 0))).rect().center().y;
    let size = h
        .query_all(By::new().label("M").role(Role::Label))
        .find(|n| (n.rect().center().y - row).abs() < 3.0)
        .expect("the row's size")
        .rect()
        .center();
    h.hover_at(pos2(size.x, size.y));
    h.run_steps(8);
    assert_eq!(tips_shown(&h), 1, "not one hover text over the size cell");
    assert_eq!(painted(&h, TIP), 1, "the row's tip is the one");
}

/// ... over a row's own control (Unpark, Queue it, Clear) only its own text, never the row's tip
#[test]
fn a_row_control_shows_no_title_or_row_tip() {
    let mut r = read();
    r["later"] = json!({"tools": {"rows": [{"title": "A later card", "day": "10-22 23:24", "valuable": "kept", "id": "later-card"}]}});
    common::errors(&mut r, |e| e.rows[0].status = Status::Done);
    let parked = first(&r["parked"]["queue"]["rows"][0]);
    let error = first(&json!({"title": common::errors_of(&r).unwrap().rows[0].message}));
    let mut h = common::running(r, &Recorder::new(), WIDE);
    fold(&mut h, "Tools");
    fold(&mut h, "Errors");
    tall(&mut h);
    fold(&mut h, "Later");
    tall(&mut h);
    for (row, control, text) in [
        (parked.as_str(), "Unpark", None),
        ("A later card", "Queue it", Some("Back into its lane's queue, as newly queued.")),
        (error.as_str(), "Clear", None),
    ] {
        hover(&mut h, row);
        hover_node(&mut h, control, Role::Button, 0);
        assert_eq!(tips_shown(&h), usize::from(text.is_some()), "{control}: hover texts shown");
        if let Some(text) = text {
            assert_eq!(painted(&h, text), 1, "{control}: its own text");
        }
        assert_eq!(painted(&h, TIP), 0, "{control}: the row's tip is shown too");
    }
}

/// ... with the menu open, an entry shows only its own text
#[test]
fn an_open_menu_shows_only_its_entrys_text() {
    let r = read();
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first(&next(&r, "queue", 0)));
    hover_node(&mut h, "VIP", Role::Button, 0);
    assert_eq!(tips_shown(&h), 1, "more than one hover text over VIP");
    assert_eq!(painted(&h, "Builds first in its lane, past the Bugs wait. The usage gate and a pause still hold it."), 1);
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

/// Row 2 of the features queue is lifted by an item of the tools lane; row 1 is marked itself
fn lifted_read() -> (Value, String, String) {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        q.rows[0].vip = true;
        q.rows[1].vip = true;
        q.rows[1].lifted_by = Some(Lifter { lane: "tools".into(), title: "Marked B".into() });
    });
    let (own, lifted) = (title(&next(&r, "queue", 0)["title"]), title(&next(&r, "queue", 1)["title"]));
    (r, own, lifted)
}

#[test]
fn a_lifted_row_offers_un_vip_of_the_marked_item_and_runs_it_in_its_lane() {
    let (r, own, lifted) = lifted_read();
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first(&next(&r, "queue", 1)));
    assert_eq!(buttons(&h, "un-VIP"), 0, "a plain un-VIP on a row with no mark");
    h.get_by_label("un-VIP Marked B").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["unvip tools Marked B".to_string()], "not the lifted row {lifted}");
    // the marked row keeps its un-VIP and its own command
    let mut h2 = running(r.clone(), &rec, WIDE);
    right_click(&mut h2, &first(&next(&r, "queue", 0)));
    h2.get_by_label("un-VIP").click();
    settle(&mut h2);
    wait_for(&mut h2, &rec, 2);
    assert_eq!(rec.calls()[1], format!("unvip queue {own}"));
}

#[test]
fn the_vip_mark_of_a_lifted_row_says_why_and_a_marked_rows_does_not() {
    let (r, _, _) = lifted_read();
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    assert_eq!(h.query_all_by_label("VIP because Marked B needs it").count(), 1, "one mark says why");
    assert_eq!(h.query_all_by_label_contains("VIP because").count(), 1, "the marked row has none");
    hover_node(&mut h, "VIP because Marked B needs it", Role::Image, 0);
    assert_eq!(painted(&h, "VIP because Marked B needs it"), 1, "the hover text is shown");
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}
