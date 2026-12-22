use egui::epaint::Shape;
use egui::{vec2, Rect};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::summaryfold::SummaryFold;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_ui::widgets::summary_fold;

const HINT: &str = "PR #194 · PR #197 · merged · PR #201 · open · PR #204 · open";

fn folds(width: f32, title: &'static str) -> Harness<'static> {
    let mut harness =
        prw_ui::kit_harness::builder(&SPRING_NIGHT, prw_ui::kit_harness::semibold_as_regular)
            .with_size(vec2(width, 160.0))
            .build_ui(move |ui| {
                let mut open = true;
                summary_fold(ui, title, "12", HINT, &mut open);
                SummaryFold::body(ui, |ui| ui.label("What it holds"));
                ui.add_space(theme::SECTION_GAP);
                summary_fold(ui, "Comments", "", "", &mut open);
            });
    harness.run_steps(3);
    harness
}

fn painted(harness: &Harness<'_>, words: &str) -> (Rect, bool) {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == words => {
                Some((text.visual_bounding_rect(), text.galley.elided))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{words:?} is not painted"))
}

#[test]
fn what_a_fold_holds_starts_where_its_title_does() {
    let harness = folds(400.0, "Linked PRs");
    let title = painted(&harness, "Linked PRs").0;
    let held = painted(&harness, "What it holds").0;
    assert!(
        (title.left() - held.left()).abs() <= 1.0,
        "{title:?} {held:?}"
    );
}

#[test]
fn a_fold_stands_nearer_its_content_than_the_next_fold() {
    let harness = folds(400.0, "Linked PRs");
    let row = |words: &str| {
        harness
            .get_by_role_and_label(egui::Role::Button, words)
            .rect()
    };
    let held = harness.get_by_label("What it holds").rect();
    let inside = held.top() - row("Linked PRs").bottom();
    let after = row("Comments").top() - held.bottom();
    assert!(after >= 2.0 * inside, "{after} after, {inside} inside");
}

#[test]
fn a_long_hint_never_cuts_the_title_or_the_count() {
    for width in [180.0, 240.0, 400.0] {
        let harness = folds(width, "Linked PRs");
        let (title, cut) = painted(&harness, "Linked PRs");
        assert!(!cut, "the title is cut at {width}");
        let count = painted(&harness, " · 12").0;
        let hint = painted(&harness, HINT).0;
        assert!(title.right() <= count.left() + theme::PAD);
        assert!(count.right() < hint.left(), "{count:?} {hint:?} at {width}");
    }
}

#[test]
fn a_long_title_leaves_the_count_whole_and_is_whole_on_hover() {
    let title = "Settled: 4 findings, 2 comments and the plan's question of Tuesday";
    let mut harness = folds(300.0, title);
    let (cut_title, cut) = painted(&harness, title);
    assert!(cut);
    assert!(!painted(&harness, " · 12").1);
    assert!(cut_title.right() < 300.0);
    let whole = format!("{title}\n{HINT}");
    assert!(harness.query_by_label(&whole).is_none());
    harness
        .get_by_role_and_label(egui::Role::Button, title)
        .hover();
    harness.run_steps(6);
    assert!(harness.query_by_label(&whole).is_some());
}
