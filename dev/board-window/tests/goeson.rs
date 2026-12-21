use crate::common;
use common::saved;
use common::*;
use egui_kittest::kittest::{NodeT, Queryable};
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::runner::State;
use prw_dev::Board;
use prw_dev::GateWords;
use prw_ui::theme::Tone;
use serde_json::Value;

fn read() -> Value {
    saved()
}

fn shows(h: &H, words: &str) -> bool {
    h.query_all_by_label_contains(words).count() > 0
}

fn free(r: &mut Value) {
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        runner(r, lane, |x| (x.paused, x.state) = (None, State::Waiting));
    }
}

fn unheld(r: &mut Value) {
    free(r);
    r["usage"]["held"] = Value::Null;
}

fn drawn(r: Value) -> H {
    drawn_from(Board::new(r), WIDE)
}

#[test]
fn the_lane_header_says_waits_for_room() {
    let h = drawn(read());
    assert!(
        shows(&h, "Waits for room until 17:35"),
        "no until in the App bugs pill"
    );
    assert!(
        !shows(&h, "Paused for usage"),
        "the old words are still drawn"
    );
    let mut r = read();
    runner(&mut r, "bugs", |x| {
        x.paused = Some(GatePause {
            until: String::new(),
            next_look: "07:07".into(),
        });
    });
    assert!(shows(&drawn(r), "Waits for room · gate looks again 07:07"));
    let mut r = read();
    unheld(&mut r);
    assert!(!shows(&drawn(r), "Waits for room"));
}

#[test]
fn the_next_item_has_the_hover_and_no_pause_line_is_drawn() {
    let h = drawn(read());
    assert_eq!(
        h.query_all_by_label_contains("Builds pause here").count(),
        0
    );
    assert_eq!(
        h.query_all_by_label_contains("Waits for room until 17:35")
            .filter(|n| n.accesskit_node().role() != eframe::egui::accesskit::Role::Image)
            .count(),
        3,
        "one on Usage, one on App features lane head, one on App bugs lane head"
    );
    assert_eq!(
        h.query_all_by_label_contains("Waits for room until 17:35")
            .filter(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Image)
            .count(),
        2,
        "pause marks on App features and App bugs queue rows"
    );
}

#[test]
fn the_band_is_gone_and_usage_says_waits_for_room_from_the_file() {
    let mut r = read();
    free(&mut r);
    let h = drawn(r);
    assert_eq!(
        h.query_all_by_label("Waits for room until 17:35").count(),
        1,
        "only the Usage pill says Waits for room when no lane is held"
    );
    assert!(!shows(&h, "Builds wait for room") && !shows(&h, "builds held"));
}

#[test]
fn no_gate_file_shows_no_wait() {
    let mut r = read();
    unheld(&mut r);
    assert!(!shows(&drawn(r), "Waits for room"));
}

#[test]
fn a_runner_asleep_with_no_gate_file_shows_no_wait_on_the_lane_cards() {
    let mut r = read();
    unheld(&mut r);
    runner(&mut r, "bugs", |x| {
        (x.paused, x.state) = (Some(GatePause::default()), State::Paused);
    });
    let h = drawn(r);
    assert!(
        !shows(&h, "Waits for room · "),
        "the lane header and the queue row read the file's words: none"
    );
}

#[test]
fn the_words_are_grey_in_all_three_forms() {
    let gate = |until: &str, look: &str| {
        GateWords::hold(&GatePause {
            until: until.into(),
            next_look: look.into(),
        })
    };
    assert_eq!(
        gate("17:35", "07:07"),
        ("Waits for room until 17:35".to_string(), Tone::Muted)
    );
    assert_eq!(
        gate("", "07:07"),
        (
            "Waits for room · gate looks again 07:07".to_string(),
            Tone::Muted
        )
    );
    assert_eq!(gate("", ""), ("Waits for room".to_string(), Tone::Muted));
}

#[test]
fn the_usage_card_says_the_next_build_only_when_unheld_and_a_lane_waits() {
    let h = drawn(read());
    assert!(
        !shows(&h, "Next build about"),
        "Next build about must stay hidden while usage.held is Some"
    );
    let mut r = read();
    common::usage(&mut r, |u| u.held = None);
    let h = drawn(r);
    assert!(
        shows(&h, "Next build about 17:"),
        "no next build line when u.held is None and a lane waits"
    );
    assert!(!shows(&h, "their share reaches"));
    let mut r = read();
    common::usage(&mut r, |u| u.held = None);
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        runner(&mut r, lane, |x| x.paused = None);
    }
    let h = drawn(r);
    assert!(!shows(&h, "Next build about"));
    assert!(!shows(&h, "their share reaches"));
}

fn bugs_first_row_pause_mark(h: &H) -> bool {
    let frame = common::card(h, "BUGS QUEUE").frame;
    h.query_all(
        egui_kittest::kittest::By::new()
            .label_contains("Waits for room")
            .role(eframe::egui::accesskit::Role::Image),
    )
    .any(|n| frame.contains(n.rect().center()))
}

#[test]
fn the_held_row_has_its_pause_mark_without_tail_gate_words() {
    let h = drawn(read());
    assert!(
        bugs_first_row_pause_mark(&h),
        "no pause mark on the App bugs lane's first row"
    );
    let frame = common::card(&h, "BUGS QUEUE").frame;
    assert!(
        h.query_all_by_label_contains("Waits for room")
            .filter(|n| n.accesskit_node().role() != eframe::egui::accesskit::Role::Image)
            .all(|n| !frame.contains(n.rect().center())),
        "queue row must not repeat gate words as text"
    );
    let mut r = read();
    runner(&mut r, "bugs", |x| {
        x.paused = Some(GatePause {
            until: String::new(),
            next_look: "07:07".into(),
        });
    });
    assert!(shows(&drawn(r), "Waits for room · gate looks again 07:07"));
    let mut r = read();
    unheld(&mut r);
    assert!(!bugs_first_row_pause_mark(&drawn(r)));
}

#[test]
fn the_maintainers_own_pause_here_shows_no_gate_note() {
    let r = read();
    let first = queue_of(&r, "bugs")
        .rows
        .iter()
        .find(|x| !x.building)
        .map(|x| x.id.clone())
        .unwrap_or_default();
    let mut r = r;
    set_here(&mut r, "bugs", &first);
    let h = drawn(r);
    let frame = common::card(&h, "BUGS QUEUE").frame;
    assert!(
        h.query_all(
            egui_kittest::kittest::By::new()
                .label_contains("Waits for room")
                .role(eframe::egui::accesskit::Role::Image),
        )
        .all(|n| !frame.contains(n.rect().center())),
        "the App bugs row loses its gate pause mark"
    );
}

#[test]
fn a_held_row_with_an_after_note_shows_after_without_gate_tail() {
    let mut r = read();
    queue(&mut r, "bugs", |q| {
        if let Some(first) = q.rows.iter_mut().find(|x| !x.building) {
            first.after = vec!["other-lane-item".into()];
        }
    });
    let h = drawn(r);
    assert!(shows(&h, "after other-lane-item"));
    assert!(!shows(
        &h,
        "after other-lane-item · Waits for room until 17:35"
    ));
}

#[test]
fn a_queue_row_shows_its_name_and_after_jumps_to_the_row_it_names() {
    let mut r = read();
    let mut names = vec![];
    queue(&mut r, "bugs", |q| {
        names = q
            .rows
            .iter()
            .filter(|x| !x.building)
            .map(|x| x.id.clone())
            .collect();
        if let Some(second) = q.rows.iter_mut().filter(|x| !x.building).nth(1) {
            second.after = vec![names[0].clone()];
        }
    });
    let mut h = drawn(r);
    assert!(
        shows(&h, &names[0]),
        "the Name column does not show {}",
        names[0]
    );
    let note = format!("after {}", names[0]);
    h.state_mut().selected = Some("BUGS QUEUE".into());
    h.get_all_by_label_contains(&note)
        .next()
        .expect("no after note")
        .click();
    settle(&mut h);
    assert!(
        shows(&h, &names[0]),
        "the row the note names is not shown after the jump"
    );
}
