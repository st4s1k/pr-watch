use crate::common;
use common::{
    board, first, fold, hover, right_click, running, settle, tall, title, wait_for, WIDE,
};
use common::{next, saved};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, pos2};
use egui_kittest::kittest::{By, Queryable};
use prw_dev::reader::errors::Status;
use prw_dev::reader::vipneeds::Lifter;
use prw_dev::Recorder;
use serde_json::{json, Value};

const TIP: &str = "Right-click: Park, VIP, Pause here";
const CUT_AT: f32 = 700.0;
const STOPS: &str = "Builds stop before this item";

fn read() -> Value {
    saved()
}

fn buttons(h: &common::H, name: &str) -> usize {
    h.query_all(By::new().label(name).role(Role::Button))
        .count()
}

#[test]
fn a_hovered_queue_row_has_no_buttons_and_says_right_click() {
    let mut h = board(WIDE);
    hover(&mut h, &first(&next(&read(), "queue", 0)));
    h.run_steps(4);
    for name in ["Park", "VIP", "Pause here"] {
        assert_eq!(buttons(&h, name), 0, "{name} is drawn on the hovered row");
    }
    assert!(
        h.query_all_by_label(TIP).count() > 0,
        "no tip about the right-click"
    );
}

#[test]
fn right_click_opens_park_vip_pause_here_and_each_runs_its_command() {
    let r = read();
    let (full0, id1) = (
        title(&next(&r, "queue", 0)["title"]),
        title(&next(&r, "queue", 1)["id"]),
    );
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
            format!("pause-at queue {id1}"),
            format!("vip queue {full0}"),
            format!("park - parked by you {full0} app")
        ]
    );
}

#[test]
fn the_paused_item_has_the_mark_and_no_pause_line_is_drawn() {
    let mut r = read();
    let third = common::title(&next(&r, "queue", 2)["id"]);
    common::set_here(&mut r, "queue", &third);
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let queue = common::card(&h, "FEATURES QUEUE").frame;
    let marks: Vec<_> = h
        .query_all_by_label(STOPS)
        .chain(
            h.query_all(
                By::new()
                    .label_contains("Waits for room")
                    .role(eframe::egui::accesskit::Role::Image),
            ),
        )
        .filter(|n| queue.contains(n.rect().center()))
        .collect();
    assert_eq!(
        marks.len(),
        2,
        "one mark for the paused runner, one for yours"
    );
    let row = h
        .get_by_label_contains(&first(&next(&r, "queue", 2)))
        .rect()
        .center()
        .y;
    assert!(
        marks
            .iter()
            .any(|m| (m.rect().center().y - row).abs() < 3.0),
        "no mark on the paused row"
    );
    assert_eq!(
        h.query_all_by_label_contains("Builds pause here").count(),
        0
    );
    assert_eq!(
        h.query_all_by_label_contains("Paused here by you").count(),
        0
    );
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
    let (id0, first0) = (
        title(&next(&r, "queue", 0)["id"]),
        first(&next(&r, "queue", 0)),
    );
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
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
    assert_eq!(
        rec.calls(),
        [
            format!("pause-at queue {id0}"),
            format!("unvip queue {full1}")
        ]
    );
}

fn tips_shown(h: &common::H) -> usize {
    h.ctx.memory(|m| {
        m.areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|l| l.order == egui::Order::Tooltip)
            .count()
    })
}

fn painted(h: &common::H, words: &str) -> usize {
    common::texts_and_dots(h)
        .0
        .iter()
        .filter(|t| t.words == words)
        .count()
}

fn hover_node(h: &mut common::H, name: &str, role: Role, nth: usize) {
    let at = h
        .query_all(By::new().label(name).role(role))
        .nth(nth)
        .unwrap_or_else(|| panic!("no {name}"))
        .rect()
        .center();
    h.hover_at(at);
    h.run_steps(8);
}

#[test]
fn a_cut_title_shows_only_the_full_title() {
    let r = read();
    let mut h = board(CUT_AT);
    let full = title(&next(&r, "queue", 0)["title"]).replace('`', "");
    assert_eq!(painted(&h, &full), 1, "the title itself is painted once");
    hover(&mut h, &first(&next(&r, "queue", 0)));
    h.run_steps(8);
    assert_eq!(
        tips_shown(&h),
        1,
        "more than one hover text over a cut title"
    );
    assert_eq!(
        painted(&h, &full),
        2,
        "the full title is the text shown, beside the title itself"
    );
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

#[test]
fn the_pause_mark_shows_only_its_own_text() {
    let mut h = board(WIDE);
    let frame = common::card(&h, "FEATURES QUEUE").frame;
    let mark = h
        .query_all_by_label(STOPS)
        .chain(
            h.query_all(
                By::new()
                    .label_contains("Waits for room")
                    .role(eframe::egui::accesskit::Role::Image),
            ),
        )
        .find(|n| frame.contains(n.rect().center()))
        .expect("a pause mark on the features queue")
        .rect()
        .center();
    h.hover_at(mark);
    h.run_steps(8);
    assert_eq!(
        tips_shown(&h),
        1,
        "more than one hover text over the pause mark"
    );
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

#[test]
fn the_pause_mark_of_an_open_row_with_parts_shows_only_its_own_text() {
    use prw_dev::reader::parts::{PartLine, PartMark};
    use prw_dev::reader::partsrow::PartsRow;
    let mut r = read();
    let id = title(&next(&r, "queue", 1)["id"]);
    common::set_here(&mut r, "queue", &id);
    let list = (1..=4)
        .map(|n| PartLine {
            n,
            mark: if n == 1 {
                PartMark::Done
            } else if n == 2 {
                PartMark::Hand
            } else {
                PartMark::ToCome
            },
            when: String::new(),
            commit: String::new(),
            words: format!("the oak part {n}"),
            size: String::new(),
        })
        .collect();
    let parts = PartsRow {
        part: 2,
        total: Some(4),
        id: "oak".into(),
        list,
        queued: true,
        ..PartsRow::default()
    };
    common::queue(&mut r, "queue", |q| {
        q.rows
            .iter_mut()
            .for_each(|x| x.parts = Some(parts.clone()))
    });
    for open in 0..3 {
        let mut h = running(r.clone(), &Recorder::new(), WIDE);
        h.state_mut().opened = Some((
            "FEATURES QUEUE".into(),
            title(&next(&r, "queue", open)["title"]),
        ));
        settle(&mut h);
        assert!(
            h.query_all_by_label_contains("the oak part 4")
                .next()
                .is_some(),
            "the open row draws its list"
        );
        let frame = common::card(&h, "FEATURES QUEUE").frame;
        let mark = h
            .query_all_by_label(STOPS)
            .chain(
                h.query_all(
                    By::new()
                        .label_contains("Waits for room")
                        .role(eframe::egui::accesskit::Role::Image),
                ),
            )
            .find(|n| frame.contains(n.rect().center()))
            .expect("a pause mark on the features queue")
            .rect()
            .center();
        h.hover_at(mark);
        h.run_steps(8);
        assert_eq!(
            tips_shown(&h),
            1,
            "row {open} open: more than one hover text over the pause mark"
        );
        assert_eq!(
            painted(&h, TIP),
            0,
            "row {open} open: the row's tip is shown too"
        );
    }
}

#[test]
fn the_size_cell_shows_the_row_tip() {
    let r = read();
    let mut h = board(WIDE);
    let first_row = next(&r, "queue", 0);
    let row = h
        .get_by_label_contains(&first(&first_row))
        .rect()
        .center()
        .y;
    let size = h
        .query_all(
            By::new()
                .label(first_row["size"].as_str().expect("a sized first row"))
                .role(Role::Label),
        )
        .find(|n| (n.rect().center().y - row).abs() < 3.0)
        .expect("the row's size")
        .rect()
        .center();
    h.hover_at(pos2(size.x, size.y));
    h.run_steps(8);
    assert_eq!(tips_shown(&h), 1, "not one hover text over the size cell");
    assert_eq!(painted(&h, TIP), 1, "the row's tip is the one");
}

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
        (
            "A later card",
            "Queue it",
            Some("Back into its lane's queue, as newly queued."),
        ),
        (error.as_str(), "Clear", None),
    ] {
        hover(&mut h, row);
        hover_node(&mut h, control, Role::Button, 0);
        assert_eq!(
            tips_shown(&h),
            usize::from(text.is_some()),
            "{control}: hover texts shown"
        );
        if let Some(text) = text {
            assert_eq!(painted(&h, text), 1, "{control}: its own text");
        }
        assert_eq!(painted(&h, TIP), 0, "{control}: the row's tip is shown too");
    }
}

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

fn lifted_read() -> (Value, String, String) {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        q.rows[0].vip = true;
        q.rows[1].vip = true;
        q.rows[1].lifted_by = Some(Lifter {
            lane: "tools".into(),
            title: "Marked B".into(),
        });
    });
    let (own, lifted) = (
        title(&next(&r, "queue", 0)["title"]),
        title(&next(&r, "queue", 1)["title"]),
    );
    (r, own, lifted)
}

#[test]
fn a_lifted_row_offers_un_vip_of_the_marked_item_and_runs_it_in_its_lane() {
    let (r, own, lifted) = lifted_read();
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first(&next(&r, "queue", 1)));
    assert_eq!(
        buttons(&h, "un-VIP"),
        0,
        "a plain un-VIP on a row with no mark"
    );
    h.get_by_label("un-VIP Marked B").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(
        rec.calls(),
        ["unvip tools Marked B".to_string()],
        "not the lifted row {lifted}"
    );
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
    assert_eq!(
        h.query_all_by_label("VIP because Marked B needs it")
            .count(),
        1,
        "one mark says why"
    );
    assert_eq!(
        h.query_all_by_label_contains("VIP because").count(),
        1,
        "the marked row has none"
    );
    hover_node(&mut h, "VIP because Marked B needs it", Role::Image, 0);
    assert_eq!(
        painted(&h, "VIP because Marked B needs it"),
        1,
        "the hover text is shown"
    );
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

fn three_vips() -> (Value, [String; 3]) {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        q.rows
            .iter_mut()
            .filter(|x| !x.building)
            .take(3)
            .for_each(|x| x.vip = true)
    });
    let titles = [0, 1, 2].map(|n| title(&next(&r, "queue", n)["title"]));
    (r, titles)
}

fn places(h: &common::H, name: &str) -> Vec<egui::Rect> {
    h.query_all(By::new().label(name).role(Role::Button))
        .map(|n| n.rect())
        .collect()
}

fn in_menu<'a>(
    h: &'a common::H,
    name: &'a str,
    before: &[egui::Rect],
) -> Option<egui_kittest::Node<'a>> {
    h.query_all(By::new().label(name).role(Role::Button))
        .find(|n| !before.contains(&n.rect()))
}

fn menu_of(r: &Value, rec: &Recorder, n: usize) -> (common::H, [bool; 2]) {
    let mut h = running(r.clone(), rec, WIDE);
    let before = [places(&h, "Move up"), places(&h, "Move down")];
    right_click(&mut h, &first(&next(r, "queue", n)));
    let offered = [
        in_menu(&h, "Move up", &before[0]).is_some(),
        in_menu(&h, "Move down", &before[1]).is_some(),
    ];
    (h, offered)
}

#[test]
fn a_vip_row_offers_move_up_and_down_but_not_past_the_ends() {
    let (r, _) = three_vips();
    let rec = Recorder::new();
    for (n, offered) in [(0, [false, true]), (1, [true, true]), (2, [true, false])] {
        let (mut h, got) = menu_of(&r, &rec, n);
        assert_eq!(got, offered, "VIP row {n}");
        let card = common::card(&h, "FEATURES QUEUE").frame;
        common::picture(&mut h, &format!("vip-move-menu-row-{}", n + 1), Some(card));
    }
}

#[test]
fn a_plain_row_and_a_lifted_row_have_no_move_entries() {
    let (mut r, _) = three_vips();
    common::queue(&mut r, "queue", |q| {
        let at = q.rows.iter().position(|x| !x.building).unwrap() + 1;
        q.rows[at].lifted_by = Some(Lifter {
            lane: "tools".into(),
            title: "Marked B".into(),
        });
    });
    let rec = Recorder::new();
    for n in [1, 3] {
        assert_eq!(menu_of(&r, &rec, n).1, [false, false], "row {n}");
    }
}

#[test]
fn move_down_runs_vip_move_and_the_rows_swap_at_once() {
    let (r, [one, two, three]) = three_vips();
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let before = places(&h, "Move down");
    right_click(&mut h, &first(&next(&r, "queue", 0)));
    in_menu(&h, "Move down", &before)
        .expect("Move down in the menu")
        .click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [format!("vip-move queue {one} down")]);
    let at = |t: &str| {
        h.get_by_label_contains(&t.chars().take(30).collect::<String>())
            .rect()
            .center()
            .y
    };
    assert!(
        at(&two) < at(&one) && at(&one) < at(&three),
        "the first row did not move below the second"
    );
}

#[test]
fn move_up_runs_vip_move_up() {
    let (r, [_, _, three]) = three_vips();
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let before = places(&h, "Move up");
    right_click(&mut h, &first(&next(&r, "queue", 2)));
    in_menu(&h, "Move up", &before)
        .expect("Move up in the menu")
        .click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [format!("vip-move queue {three} up")]);
}
