use crate::common;

use common::painted::{find, painted, starting};
use common::watching::{merged_world, window_sized, Watching};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::merged::MergedAnswer;
use prw_window::pane::Pane;

const PRICE: &str = "Use the live price";
const SIZE: egui::Vec2 = egui::vec2(480.0, 900.0);

fn reviews_at(name: &str, size: egui::Vec2, world: MergedAnswer) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = window_sized(name, prw.merged_answers(vec![Ok(world)]), size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(8);
    harness
}

#[test]
fn the_merged_heading_joins_the_band_above_and_counts_like_the_other_bands() {
    let harness = reviews_at("merged-look-head.json", SIZE, merged_world());
    let gap = |name: &str| {
        let name = find(&harness, name).rect;
        let count = painted(&harness)
            .into_iter()
            .filter(|text| text.rect.center().y - name.center().y < theme::TIGHT_GAP)
            .filter(|text| name.center().y - text.rect.center().y < theme::TIGHT_GAP)
            .filter(|text| text.rect.left() > name.right())
            .map(|text| text.rect.left())
            .fold(f32::INFINITY, f32::min);
        count - name.right()
    };
    assert_eq!(gap("Merged today"), gap("In review"));
    let last = harness.get_by_role_and_label(egui::Role::Button, "Not reviewed");
    let merged = harness.get_by_role_and_label(egui::Role::Button, "Merged today");
    assert_eq!(merged.rect().top(), last.rect().bottom());
}

#[test]
fn a_merged_title_gives_room_to_its_presses_only_while_they_show() {
    let mut world = merged_world();
    let title = "Keep one price table for the shop and the desk";
    world.prs.as_mut().unwrap().rows[0].title = title.into();
    let mut harness = reviews_at("merged-look-title.json", SIZE, world);
    let calm = starting(&harness, "Keep one").rect;
    harness.get_by_label(title).hover();
    harness.run_steps(3);
    let under = starting(&harness, "Keep one");
    let delete = harness.get_by_label("Delete branch \u{b7} 2 new commits");
    assert!(under.cut, "the presses take their room: {under:?}");
    assert!(
        under.rect.right() <= delete.rect().left(),
        "{under:?} {:?}",
        delete.rect()
    );
    assert!(
        calm.right() > delete.rect().left(),
        "with no presses the title runs on: {calm:?}"
    );
}

#[test]
fn every_line_of_a_refusal_starts_under_the_title() {
    let mut world = merged_world();
    let why = "feature/bump not deleted: GitHub keeps this branch, as a rule of the repo protects it, and only an owner can lift it (HTTP 422)";
    world.prs.as_mut().unwrap().rows[3].refused = Some(why.into());
    let harness = reviews_at("merged-look-refusal.json", SIZE, world);
    let title = find(&harness, "Bump the client").rect;
    let refusal = find(&harness, why);
    assert!(refusal.lines > 1, "{refusal:?}");
    assert_eq!(refusal.rect.left(), title.left());
    assert_eq!(refusal.ink_left, title.left());
}

#[test]
fn a_cut_merged_line_says_all_of_it_on_hover() {
    let mut world = merged_world();
    let meta = "#149 \u{b7} by alexandra-kimberley-of-the-platform-team \u{b7} 11:20 after the freeze of the week";
    world.prs.as_mut().unwrap().rows[1].meta = meta.into();
    let mut harness = reviews_at("merged-look-meta.json", SIZE, world);
    let whole = format!("api {meta}");
    harness.get_by_label(PRICE);
    let line = harness.get_by_label(&whole);
    let at = line.rect().center();
    harness.hover_at(at);
    harness.run_steps(8);
    assert_eq!(harness.query_all_by_label(&whole).count(), 2);
}

#[cfg(feature = "plus")]
#[test]
fn a_long_step_left_for_you_wraps_inside_the_pane() {
    let mut world = merged_world();
    let long = "Open the orders page as a customer with two open orders and check that both totals still match the export of last week";
    let row = &mut world.mine.as_mut().unwrap().rows[1];
    row.hand.as_mut().unwrap().steps[0].text = long.into();
    let mut harness = reviews_at("merged-look-steps.json", SIZE, world);
    harness.state_mut().focus_pane(Pane::List);
    harness.run_steps(8);
    let step = find(&harness, long);
    assert!(step.lines > 1, "{step:?}");
    assert!(step.rect.right() <= SIZE.x, "{step:?}");
}
