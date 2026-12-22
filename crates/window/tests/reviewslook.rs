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
use prw_window::reviews::Reviews;

fn reviews_at(name: &str, size: egui::Vec2, world: Reviews) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_sized(name, prw.review_answers(vec![Ok(world)]), size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    harness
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
        harness.query_all_by_label(&whole).count()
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
