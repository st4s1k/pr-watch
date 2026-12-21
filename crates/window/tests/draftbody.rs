use eframe::egui::{self, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme::SPRING_NIGHT;
use prw_window::draftbody::{DiffRow, DraftBody, DraftBodyView, Line, Piece};
use std::collections::HashSet;

const EDIT: &str = include_str!("worlds/draft-diff.json");
const NEW: &str = include_str!("worlds/draft-new.json");
const SAME: &str = include_str!("worlds/draft-same.json");

fn body(world: &str) -> DraftBody {
    serde_json::from_str::<DraftBody>(world).expect("valid draft world fixture")
}

fn drawn(world: &str) -> Harness<'static> {
    let draft = body(world);
    let mut open = HashSet::new();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(640.0, 520.0))
            .build_ui(move |ui| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| DraftBodyView::show(&draft, ui, &mut open));
            });
    harness.run();
    harness
}

#[test]
fn an_edits_body_shows_its_count_line_and_each_changed_line_by_its_side() {
    let harness = drawn(EDIT);
    harness.get_by_label("Description · 4 added, 1 changed · 9 lines unchanged");
    harness.get_by_label("Removed: The retry stops after three tries.");
    harness.get_by_label("Added: The retry stops after five tries.");
    harness.get_by_label("Added: A retry keeps its first request id.");
    harness.get_by_label("Added: It adds no setting.");
    harness.get_by_label("It keeps the order.");
    harness.get_by_label("That is all.");
    assert_eq!(harness.query_all_by_label_contains("Added: ").count(), 5);
    assert_eq!(harness.query_all_by_label_contains("Removed: ").count(), 1);
}

#[test]
fn a_run_of_unchanged_lines_is_one_fold_that_a_click_opens_and_closes() {
    let mut harness = drawn(EDIT);
    assert!(harness.query_by_label("# Retry").is_none());
    harness
        .get_by_role_and_label(Role::Button, "3 lines unchanged")
        .click();
    harness.run();
    harness.get_by_label("# Retry");
    harness.get_by_label("A timeout drops a request.");
    harness.get_by_label("It retries on a timeout.");
    harness
        .get_by_role_and_label(Role::Button, "3 lines unchanged")
        .click();
    harness.run();
    assert!(harness.query_by_label("# Retry").is_none());
}

#[test]
fn the_changed_words_stand_on_the_marking_fill_and_the_rest_of_the_line_does_not() {
    let diff = body(EDIT).diff.expect("an edit has a diff");
    let DiffRow::Removed { parts } = &diff.rows[2] else {
        panic!("the third row is the reworded line's old side");
    };
    let (ink, mark) = (SPRING_NIGHT.text, SPRING_NIGHT.red_edge);
    let job = Line::job(parts, 400.0, ink, mark);
    let fills: Vec<_> = job
        .sections
        .iter()
        .map(|part| part.format.background)
        .collect();
    assert_eq!(
        fills,
        [egui::Color32::TRANSPARENT, mark, egui::Color32::TRANSPARENT]
    );
    assert_eq!(job.text, "The retry stops after three tries.");
    let whole = [Piece {
        text: "A new line.".into(),
        marked: false,
    }];
    let job = Line::job(&whole, 400.0, ink, mark);
    assert_eq!(
        job.sections[0].format.background,
        egui::Color32::TRANSPARENT
    );
}

#[test]
fn a_body_with_no_change_says_no_change_and_draws_no_line_under_it() {
    let harness = drawn(SAME);
    harness.get_by_label("Description · no change");
    assert_eq!(harness.query_all_by_label_contains("Added: ").count(), 0);
    assert_eq!(harness.query_all_by_label_contains("Removed: ").count(), 0);
    assert!(harness.query_by_label("# Retry").is_none());
}

#[test]
fn a_new_tickets_body_shows_whole_with_no_count_line() {
    let harness = drawn(NEW);
    harness.get_by_label("# Retry");
    harness.get_by_label("A timeout drops a request.");
    harness.get_by_label("It retries on a timeout.");
    assert!(harness.query_by_label_contains("Description").is_none());
    assert_eq!(harness.query_all_by_label_contains("Added: ").count(), 0);
}

#[test]
fn a_draft_with_no_body_yet_says_so() {
    let harness = drawn(r#"{"ok": true, "mode": "create", "body": ""}"#);
    harness.get_by_label("(no body yet)");
}
