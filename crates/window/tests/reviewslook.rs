use crate::common;

use common::painted::{find, painted, starting, Painted};
use common::watching::{cards_world, reviews_world, window_sized, Watching};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::reviewrow::ReviewRowView;
use prw_window::reviews::{ReviewRow, ReviewStage, Reviews, Said, StageAt};

fn reviews_at(name: &str, size: egui::Vec2, world: Reviews) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_sized(name, prw.review_answers(vec![Ok(world)]), size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    harness
}

fn detail_at(name: &str, size: egui::Vec2, world: Reviews, key: &str) -> Harness<'static, App> {
    let mut harness = reviews_at(name, size, world);
    harness
        .get_by_label(&format!("Open Detail for {key}"))
        .click();
    harness.run_steps(6);
    harness
}

fn row_of<'a>(world: &'a mut Reviews, key: &str) -> &'a mut ReviewRow {
    world
        .band
        .bands
        .iter_mut()
        .flat_map(|band| band.rows.iter_mut())
        .find(|row| row.key == key)
        .unwrap()
}

fn beside(harness: &Harness<'_, App>, at: &Painted) -> Vec<Painted> {
    painted(harness)
        .into_iter()
        .filter(|text| (text.rect.center().y - at.rect.center().y).abs() < theme::TIGHT_GAP)
        .collect()
}

const LONG_REPO: &str = "warehouse-shipping-notifications-api";

#[test]
fn no_words_of_an_empty_band_deny_what_waits_in_another() {
    let mut world = reviews_world();
    let empty = &mut world.band.bands[0];
    assert_eq!(empty.name, "review_requested");
    empty.rows.clear();
    empty.empty = "Nobody asks you for a review right now".into();
    let harness = reviews_at("reviews-look-empty.json", egui::vec2(1100.0, 700.0), world);
    let words = find(&harness, "Nobody asks you for a review right now");
    let pane = harness.state().pane_rect(Pane::Reviews).unwrap();
    assert_eq!(
        words.rect.left(),
        pane.left() + ReviewRowView::text_left(),
        "the words stand where the titles of the rows stand"
    );
}

#[test]
fn a_narrow_review_row_cuts_the_repo_and_keeps_its_link_age_and_badge() {
    let mut world = reviews_world();
    let row = &mut world.band.bands[0].rows[0];
    row.repo = LONG_REPO.into();
    row.number = prw_types::PrNumber::new(81);
    row.words = "Conflict with main".into();
    let row = row.clone();
    let harness = reviews_at("reviews-look-row.json", egui::vec2(420.0, 700.0), world);
    let repo = starting(&harness, "warehouse");
    assert!(repo.cut, "{repo:?}");
    let line = beside(&harness, &repo);
    let said = |words: &str| line.iter().find(|text| text.words == words);
    let link = said("#81 \u{2197}").expect("the link");
    let badge = said("Conflict").expect("the badge");
    let right = harness
        .get_by_label("Open Detail for api#212")
        .rect()
        .left();
    assert!(repo.rect.right() <= link.rect.left());
    assert!(badge.rect.right() <= right, "{badge:?} {right}");
    let age = row.age(prw_types::clock::now()).unwrap();
    let age = said(&age).expect("the age");
    assert!(age.rect.right() <= badge.rect.left());
}

#[test]
fn a_review_row_that_leaves_words_out_says_them_on_hover() {
    let mut world = reviews_world();
    let row = &mut world.band.bands[0].rows[0];
    row.repo = LONG_REPO.into();
    let whole = format!("{LONG_REPO} #{} \u{b7} {}", row.number, row.by().unwrap());
    let label = row.label();
    let hovers = |width: f32, world: Reviews| {
        let mut harness = reviews_at("reviews-look-hover.json", egui::vec2(width, 700.0), world);
        let at = harness.get_by_label(&label).rect();
        harness.hover_at(egui::pos2(at.center().x, at.top() + theme::ROW / 2.0));
        harness.run_steps(8);
        painted(&harness)
            .iter()
            .filter(|text| text.words.contains(&whole))
            .count()
    };
    assert_eq!(hovers(420.0, world.clone()), 1);
    assert_eq!(hovers(1600.0, world), 0, "nothing is left out");
}

#[test]
fn the_hover_of_a_review_row_leaves_out_the_words_its_tag_says() {
    let world = cards_world();
    let label = world.band.bands[1].rows[1].label();
    let size = egui::vec2(1600.0, 900.0);
    let mut harness = reviews_at("reviews-look-tag.json", size, world);
    let said = |harness: &Harness<'_, App>, words: &str| {
        painted(harness)
            .iter()
            .filter(|text| text.words == words)
            .count()
    };
    assert_eq!(said(&harness, "Reviewing"), 1, "its tag");
    let at = harness.get_by_label(&label).rect();
    harness.hover_at(egui::pos2(at.center().x, at.top() + theme::ROW / 2.0));
    harness.run_steps(8);
    assert_eq!(said(&harness, "210 lines"), 1, "the hover shows");
    assert_eq!(said(&harness, "Reviewing"), 1);
}

#[test]
fn a_stage_wraps_with_its_dot_and_no_line_starts_with_an_arrow() {
    let mut world = cards_world();
    row_of(&mut world, "api#209").card.as_mut().unwrap().stage = ReviewStage {
        at: StageAt::Verdict,
        verdict: "Nothing found".into(),
        ..ReviewStage::default()
    };
    for width in [700.0, 760.0, 820.0, 900.0, 1000.0, 1100.0, 1200.0] {
        let size = egui::vec2(width, 900.0);
        let harness = detail_at("reviews-look-stage.json", size, world.clone(), "api#209");
        let detail = harness.state().pane_rect(Pane::Detail).unwrap();
        let strip: Vec<Painted> = painted(&harness)
            .into_iter()
            .filter(|text| detail.contains_rect(text.rect))
            .filter(|text| {
                ["Queued", "Review", "Nothing found", "Merge", "\u{2192}"]
                    .contains(&text.words.as_str())
            })
            .collect();
        let queued = strip.iter().find(|text| text.words == "Queued").unwrap();
        for text in &strip {
            if text.words == "\u{2192}" {
                assert!(
                    text.ink_left > queued.ink_left + 1.0,
                    "{width}: a line starts with an arrow: {strip:?}"
                );
            } else {
                assert!(
                    text.ink_left >= queued.ink_left - 1.0,
                    "{width}: {:?} lost its dot: {strip:?}",
                    text.words
                );
            }
        }
    }
}

#[test]
fn a_running_card_says_reviewing_once_in_its_stage_box() {
    let size = egui::vec2(1600.0, 900.0);
    let harness = detail_at("reviews-look-run.json", size, cards_world(), "web#81");
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    let pill = painted(&harness)
        .into_iter()
        .find(|text| text.words == "Reviewing" && detail.contains_rect(text.rect))
        .unwrap();
    let said: Vec<String> = beside(&harness, &pill)
        .into_iter()
        .filter(|text| detail.contains_rect(text.rect))
        .map(|text| text.words)
        .collect();
    assert_eq!(said, ["Reviewing"]);
}

#[test]
fn reviewers_does_not_name_the_author_and_shows_only_with_a_review_session() {
    let size = egui::vec2(1600.0, 900.0);
    let mut world = cards_world();
    let row = row_of(&mut world, "api#209");
    let by = format!("by {}", row.by().unwrap());
    row.card.as_mut().unwrap().session = Vec::new();
    let harness = detail_at("reviews-look-none.json", size, world.clone(), "api#209");
    assert!(harness.query_by_label("Reviewers").is_none());

    let card = row_of(&mut world, "api#209").card.as_mut().unwrap();
    card.session = vec![Said {
        words: "open for questions".into(),
        ..Said::default()
    }];
    let mut harness = detail_at("reviews-look-session.json", size, world, "api#209");
    harness
        .get_by_role_and_label(egui::Role::Button, "Reviewers")
        .click();
    harness.run_steps(3);
    harness.get_by_label("open for questions");
    assert!(harness.query_by_label(&by).is_none(), "the head names them");
}

#[test]
fn a_folded_band_draws_its_note_without_a_leading_dot() {
    let harness = reviews_at(
        "reviews-look-folded-note.json",
        egui::vec2(1100.0, 900.0),
        reviews_world(),
    );
    let pane = harness.state().pane_rect(Pane::Reviews).unwrap();
    let all: Vec<Painted> = painted(&harness)
        .into_iter()
        .filter(|text| pane.contains_rect(text.rect))
        .collect();
    assert!(
        all.iter()
            .any(|text| text.words.contains("nothing needs you")),
        "folded band must draw nothing needs you"
    );
    let dotted: Vec<&str> = all
        .iter()
        .filter(|text| text.words.starts_with('\u{b7}'))
        .map(|text| text.words.as_str())
        .collect();
    assert!(
        dotted.is_empty(),
        "no text may start with a dot: {dotted:?}"
    );
}

#[test]
fn a_review_with_changes_asked_shows_changes_requested_nowhere() {
    let harness = detail_at(
        "reviews-look-changes-asked.json",
        egui::vec2(1100.0, 900.0),
        cards_world(),
        "api#209",
    );
    let wrong: Vec<String> = painted(&harness)
        .into_iter()
        .filter(|text| text.words.contains("Changes requested"))
        .map(|text| text.words)
        .collect();
    assert!(wrong.is_empty(), "found Changes requested: {wrong:?}");
}

#[test]
fn review_row_tooltip_closes_on_escape() {
    let mut world = reviews_world();
    let row = &mut world.band.bands[0].rows[0];
    row.repo = LONG_REPO.into();
    let whole = format!("{LONG_REPO} #{} \u{b7} {}", row.number, row.by().unwrap());
    let label = row.label();
    let mut harness = reviews_at("reviews-look-escape.json", egui::vec2(420.0, 700.0), world);
    let at = harness.get_by_label(&label).rect();
    harness.hover_at(egui::pos2(at.center().x, at.top() + theme::ROW / 2.0));
    harness.run_steps(8);
    assert!(
        painted(&harness)
            .iter()
            .any(|text| text.words.contains(&whole)),
        "tooltip should be open on hover"
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(
        !painted(&harness)
            .iter()
            .any(|text| text.words.contains(&whole)),
        "tooltip should close on Escape"
    );
}

#[test]
fn detail_button_draws_focus_ring_when_focused() {
    use eframe::egui::epaint::Shape;
    use std::cell::Cell;
    use std::rc::Rc;

    fn has_focus_stroke(shape: &Shape) -> bool {
        match shape {
            Shape::Rect(rect) => {
                rect.stroke.color == theme::SPRING_NIGHT.focus && rect.stroke.width > 0.0
            }
            Shape::Vec(many) => many.iter().any(has_focus_stroke),
            _ => false,
        }
    }

    let id = Rc::new(Cell::new(None));
    let id_set = Rc::clone(&id);
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(120.0, 60.0))
        .build_ui(move |ui| {
            id_set.set(Some(
                prw_window::rowactions::detail_button(ui, "api#212").id,
            ));
        });
    harness.step();
    harness.key_press(eframe::egui::Key::Tab);
    let id = id.get().expect("detail button id");
    harness.ctx.memory_mut(|m| m.request_focus(id));
    harness.step();
    assert!(
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| has_focus_stroke(&clipped.shape)),
        "focused detail_button must paint a focus ring"
    );
}
