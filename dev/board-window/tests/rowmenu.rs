use crate::common;
use common::{
    board, first, fold, hover, right_click, running, settle, tall, title, wait_for, WIDE,
};
use common::{next, saved};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, pos2};
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::errors::Status;
use prw_dev::reader::items::Priority;
use prw_dev::reader::priorityneeds::Lifter;
use prw_dev::Recorder;
use serde_json::{json, Value};

const TIP: &str = "Right-click: Park, Priority, Pause here";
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
    for name in ["Park", "Pause here", "High"] {
        assert_eq!(buttons(&h, name), 0, "{name} is drawn on the hovered row");
    }
    assert!(
        h.query_all_by_label(TIP).count() > 0,
        "no tip about the right-click"
    );
}

#[test]
fn right_click_opens_park_priority_pause_here_and_each_runs_its_command() {
    let r = read();
    let (full0, id1) = (
        title(&next(&r, "queue", 0)["title"]),
        title(&next(&r, "queue", 1)["id"]),
    );
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first(&next(&r, "queue", 1)));
    for name in ["Park", "Pause here"] {
        assert_eq!(buttons(&h, name), 1, "no {name} in the menu");
    }
    h.get_by_label("Pause here").click();
    settle(&mut h);
    h.get_by_label("usage").click();
    settle(&mut h);
    common::open_priority(&mut h, &first(&next(&r, "queue", 0)));
    h.query_all(By::new().label("High").role(Role::Button))
        .next()
        .expect("High in the submenu")
        .click();
    settle(&mut h);
    right_click(&mut h, &first(&next(&r, "queue", 0)));
    h.get_by_label("Park").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 3);
    assert_eq!(
        rec.calls(),
        [
            format!("pause-at queue {id1} usage"),
            format!("priority queue {full0} high"),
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
fn pause_here_on_the_runners_own_mark_places_a_pause_and_a_second_unpauses() {
    let r = read();
    let (id0, first0) = (
        title(&next(&r, "queue", 0)["id"]),
        first(&next(&r, "queue", 0)),
    );
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &first0);
    h.get_by_label("Pause here").click();
    settle(&mut h);
    h.get_by_label("usage").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [format!("pause-at queue {id0} usage")]);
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
            at: 0,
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
            .for_each(|x| x.parts = Some(parts.clone()));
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
    let row0 = &common::errors_of(&r).unwrap().rows[0];
    let error = row0.message.strip_prefix(&row0.id).map_or_else(
        || row0.message.clone(),
        |w| format!("{} {}", w.trim(), row0.id),
    );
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
        (&error, "Clear", None),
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
    hover_node(&mut h, "Pause here", Role::Button, 0);
    assert_eq!(
        tips_shown(&h),
        1,
        "more than one hover text over Pause here"
    );
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

fn lifted_read() -> (Value, String, String) {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        q.rows[0].priority = Priority::High;
        q.rows[1].priority = Priority::High;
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
fn the_mark_of_a_lifted_row_says_why_and_a_marked_rows_does_not() {
    let (r, _, _) = lifted_read();
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    let why = "high because Marked B needs it";
    assert_eq!(h.query_all_by_label(why).count(), 1, "one mark says why");
    assert_eq!(
        h.query_all_by_label_contains("because").count(),
        1,
        "the marked row has none"
    );
    hover_node(&mut h, why, Role::Image, 0);
    assert_eq!(painted(&h, why), 1, "the hover text is shown");
    assert_eq!(painted(&h, TIP), 0, "the row's tip is shown too");
}

fn dragged(h: &mut common::H, from: &str, to: &str) {
    let at = |h: &common::H, words: &str| h.get_by_label_contains(words).rect().center();
    let (from, to) = (at(h, from), at(h, to));
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(to);
    h.run_steps(2);
    h.drop_at(to);
    settle(h);
}

#[test]
fn a_drag_moves_a_row_inside_its_priority_only() {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        q.rows
            .iter_mut()
            .filter(|x| !x.building)
            .enumerate()
            .for_each(|(n, x)| {
                x.priority = if n < 2 {
                    Priority::High
                } else {
                    Priority::Medium
                }
            });
    });
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let row = |n: usize| first(&next(&r, "queue", n));
    let id = |n: usize| title(&next(&r, "queue", n)["id"]);
    dragged(&mut h, &row(2), &row(0));
    dragged(&mut h, &row(0), &row(1));
    wait_for(&mut h, &rec, 1);
    assert_eq!(
        rec.calls(),
        [format!("priority-move queue {} after {}", id(0), id(1))],
        "a drop on another priority does nothing"
    );
}

#[test]
fn queue_table_has_a_priority_column_and_its_menu() {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        let levels = Priority::ALL;
        q.rows
            .iter_mut()
            .filter(|x| !x.building)
            .zip(levels.iter())
            .for_each(|(x, level)| x.priority = *level);
    });
    let rec = Recorder::new();
    let mut h = running(r.clone(), &rec, WIDE);
    let queue = common::card(&h, "FEATURES QUEUE").frame;
    let shown = |h: &common::H, words: &str| {
        h.query_all_by_label(words)
            .filter(|n| queue.contains(n.rect().center()))
            .count()
    };
    for words in ["Priority", "Urgent", "High", "Medium", "Low"] {
        assert!(shown(&h, words) >= 1, "no {words} in the queue table");
    }
    common::open_priority(&mut h, &first(&next(&r, "queue", 2)));
    for level in Priority::ALL {
        assert!(
            h.query_all(By::new().label(level.label()).role(Role::Button))
                .count()
                >= 1,
            "no {} in the submenu",
            level.label()
        );
    }
    common::picture(&mut h, "priority-column-and-menu", None);
    h.query_all(By::new().label("Urgent").role(Role::Button))
        .next()
        .expect("Urgent in the submenu")
        .click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    let third = title(&next(&r, "queue", 2)["title"]);
    assert_eq!(rec.calls(), [format!("priority queue {third} urgent")]);
}

#[test]
fn priority_menu_has_let_groom_decide_in_three_states() {
    let mut r = read();
    common::queue(&mut r, "queue", |q| {
        let states = [
            (Priority::Medium, Some("maintainer")),
            (Priority::Urgent, Some("maintainer")),
            (Priority::Medium, Some("groom")),
        ];
        q.rows
            .iter_mut()
            .filter(|x| !x.building)
            .zip(states.iter())
            .for_each(|(x, (level, by))| {
                x.priority = *level;
                x.priority_by = by.map(String::from);
            });
    });
    let cases = [
        (
            0,
            true,
            "Groom takes over next pass",
            "priority-let-groom-decide",
        ),
        (
            1,
            false,
            "Urgent is yours only",
            "priority-let-groom-decide-urgent",
        ),
        (
            2,
            false,
            "Groom already decides this",
            "priority-let-groom-decide-groom-set",
        ),
    ];
    for (idx, enabled, tip, pic) in cases {
        let rec = Recorder::new();
        let mut h = running(r.clone(), &rec, WIDE);
        common::open_priority(&mut h, &first(&next(&r, "queue", idx)));
        let low = h
            .query_all(By::new().label("Low").role(Role::Button))
            .next()
            .expect("Low in the submenu")
            .rect();
        let entry = h
            .query_all(By::new().label("Let groom decide").role(Role::Button))
            .next()
            .expect("Let groom decide in the submenu");
        let rect = entry.rect();
        assert!(
            rect.min.y > low.max.y,
            "row {idx}: Let groom decide is below Low"
        );
        assert_eq!(
            !entry.accesskit_node().is_disabled(),
            enabled,
            "row {idx}: enabled state"
        );
        h.hover_at(rect.center());
        h.run_steps(8);
        assert_eq!(painted(&h, tip), 1, "row {idx}: tip {tip}");
        common::picture(&mut h, pic, None);
        if idx == 0 {
            h.query_all(By::new().label("Let groom decide").role(Role::Button))
                .next()
                .expect("Let groom decide in the submenu")
                .click();
            settle(&mut h);
            wait_for(&mut h, &rec, 1);
            let title0 = title(&next(&r, "queue", 0)["title"]);
            assert_eq!(rec.calls(), [format!("priority queue {title0} groom")]);
        }
    }
}

#[test]
fn priority_press_updates_let_groom_decide_state_immediately() {
    let make = |by: Option<&str>| {
        let mut r = read();
        common::queue(&mut r, "queue", |q| {
            if let Some(x) = q.rows.iter_mut().find(|x| !x.building) {
                x.priority = Priority::Medium;
                x.priority_by = by.map(String::from);
            }
        });
        r
    };

    let r = make(Some("maintainer"));
    let row0 = first(&next(&r, "queue", 0));
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    common::open_priority(&mut h, &row0);
    h.query_all(By::new().label("Let groom decide").role(Role::Button))
        .next()
        .expect("Let groom decide in the submenu")
        .click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    common::open_priority(&mut h, &row0);
    let after_hand_back = h
        .query_all(By::new().label("Let groom decide").role(Role::Button))
        .next()
        .expect("Let groom decide after hand-back");
    assert!(
        after_hand_back.accesskit_node().is_disabled(),
        "Let groom decide disables right after pressing it"
    );

    let r = make(Some("groom"));
    let row0 = first(&next(&r, "queue", 0));
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    common::open_priority(&mut h, &row0);
    h.query_all(By::new().label("High").role(Role::Button))
        .next()
        .expect("High in the submenu")
        .click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    common::open_priority(&mut h, &row0);
    let after_set = h
        .query_all(By::new().label("Let groom decide").role(Role::Button))
        .next()
        .expect("Let groom decide after setting High");
    assert!(
        !after_set.accesskit_node().is_disabled(),
        "Let groom decide enables right after pressing a priority level"
    );
}

#[test]
fn pause_here_popup_sets_reason_and_hover() {
    let r = read();
    let (id1, first1) = (
        title(&next(&r, "queue", 1)["id"]),
        first(&next(&r, "queue", 1)),
    );
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    right_click(&mut h, &first1);
    h.get_by_label("Pause here").click();
    settle(&mut h);
    assert!(
        rec.calls().is_empty(),
        "Pause here opens the reason popup before running"
    );
    h.get_by_label("usage").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [format!("pause-at queue {id1} usage")]);
    let expected = format!("{STOPS} · usage");
    assert_eq!(
        h.query_all_by_label(&expected).count(),
        1,
        "hover text carries the reason"
    );
}
