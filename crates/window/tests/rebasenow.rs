use crate::common;

use common::fixed::*;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use num_traits::ToPrimitive;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::myprs::{FoldRow, MyPrs};
use serde_json::json;
use std::path::PathBuf;

const BEHIND: &str = "behind-1";

fn world() -> MyPrs {
    let mut world = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    let fold = world.band.cards[0].fold.as_mut().expect("a fold");
    let row: FoldRow = serde_json::from_value(json!({
        "id": BEHIND, "kind": "behind", "mark": "act", "title": "Behind main", "body": true, "open": false,
        "part": "row behind-1", "owner": {"kind": "plain", "name": "", "said": ""},
        "opens": {"kind": "behind", "what": "Behind main by 3 commits", "tail": ".", "quiet": false,
            "solve": {"state": "nothing", "who": "", "at": ""},
            "now": {"state": "button", "disabled": false, "title": "Rebase the branch on main and push it, now (asks first)"}},
    }))
    .expect("a fold row");
    fold.rows.push(row);
    world
}

fn window(name: &str) -> (Harness<'static, App>, Held) {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let data = world();
    let key = data.band.cards[0].key.clone();
    let (prw, held) = Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD).holding();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.focus_pane(prw_window::pane::Pane::Detail);
                app.state.selected = Some(key.clone());
                app.state
                    .folds
                    .keep(&Folds::part(&key, "row behind-1"), true);
                app
            });
    harness.run_steps(8);
    (harness, held)
}

fn says_rebasing(harness: &Harness<'static, App>) -> bool {
    harness.query_all_by_label("Rebasing\u{2026}").count() > 0
}

#[test]
fn rebase_now_shows_rebasing_after_the_yes() {
    let (mut harness, held) = window("rebasenow-yes.json");
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    assert!(!says_rebasing(&harness), "the question is read first");
    harness.get_by_label("Rebase").click();
    harness.step();
    harness.step();
    assert!(says_rebasing(&harness), "the very next frame after the yes");
    assert_eq!(held.lock().unwrap().len(), 1, "the request is still open");
    assert!(harness.query_by_label("Rebase now").is_none());
}

#[test]
fn the_card_head_says_rebasing_after_the_yes() {
    let (mut harness, held) = window("rebasenow-head.json");
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    harness.get_by_label("Rebase").click();
    harness.step();
    harness.step();
    assert_eq!(
        harness.query_all_by_label("Rebasing\u{2026}").count(),
        2,
        "in the fold row, and in the card's head"
    );
    assert_eq!(held.lock().unwrap().len(), 1, "the request is still open");
    held.lock().unwrap()[0]
        .send(Err("push refused: stale lease".into()))
        .unwrap();
    harness.run_steps(6);
    assert_eq!(harness.query_all_by_label("Rebasing\u{2026}").count(), 0);
}

#[test]
fn cancel_leaves_the_card() {
    let (mut harness, held) = window("rebasenow-cancel.json");
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(!says_rebasing(&harness));
    assert!(harness.query_by_label("Rebase now").is_some());
    assert!(held.lock().unwrap().is_empty());
}

#[test]
fn the_answer_clears_rebasing() {
    let (mut harness, held) = window("rebasenow-answer.json");
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    harness.get_by_label("Rebase").click();
    harness.run_steps(3);
    held.lock().unwrap()[0].send(Ok("Rebased".into())).unwrap();
    harness.run_steps(12);
    assert!(!harness.state().state.pending.is_waiting());
    assert!(
        !says_rebasing(&harness),
        "the list read after it shows the card's own line"
    );
    assert!(harness.query_by_label("Rebase now").is_some());
}

#[test]
fn a_failed_rebase_puts_the_line_back_with_its_reason() {
    let (mut harness, held) = window("rebasenow-failed.json");
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    harness.get_by_label("Rebase").click();
    harness.run_steps(3);
    held.lock().unwrap()[0]
        .send(Err("push refused: stale lease".into()))
        .unwrap();
    harness.run_steps(6);
    assert!(!says_rebasing(&harness));
    assert!(harness.query_by_label("Rebase now").is_some());
    let reason = harness.query_all_by_label("push refused: stale lease");
    assert_eq!(reason.count(), 2, "under the button, and in the status bar");
}

fn auto_fix_on(harness: &Harness<'static, App>) -> bool {
    let switch = harness.get_by_label("Auto-fix");
    switch.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
}

#[test]
fn a_switch_pressed_twice_before_its_answer_is_sent_once() {
    let (mut harness, held) = window("rebasenow-twice.json");
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Automation")
        .click();
    harness.run_steps(4);
    let before = auto_fix_on(&harness);
    harness.get_by_label("Auto-fix").click();
    harness.run_steps(2);
    assert_eq!(auto_fix_on(&harness), !before, "the new state at once");
    assert!(harness.get_by_label("Auto-fix").accesskit_node().is_busy());
    harness.get_by_label("Auto-fix").click();
    harness.run_steps(2);
    assert_eq!(held.lock().unwrap().len(), 1, "sent once");
    assert_eq!(
        auto_fix_on(&harness),
        !before,
        "the second press changed nothing"
    );
    held.lock().unwrap()[0]
        .send(Err("no route".into()))
        .unwrap();
    harness.run_steps(6);
    assert_eq!(
        auto_fix_on(&harness),
        before,
        "a failure puts the old state back"
    );
    assert!(!harness.get_by_label("Auto-fix").accesskit_node().is_busy());
}

fn repaint_delay(harness: &Harness<'static, App>) -> std::time::Duration {
    harness
        .output()
        .viewport_output
        .get(&eframe::egui::ViewportId::ROOT)
        .expect("root viewport output")
        .repaint_delay
}

#[test]
fn a_succeeded_switch_keeps_its_new_state_when_follow_up_read_fails() {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rebasenow-read-fail.json");
    let _ = std::fs::remove_file(&layout);
    let data = world();
    let key = data.band.cards[0].key.clone();
    let (prw, held) = Fixed::new(data.clone(), TICKETS_WORLD, REVIEWS_WORLD).holding();
    let (prw, prs_held) = prw.holding_my_prs();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.focus_pane(prw_window::pane::Pane::Detail);
                app.state.selected = Some(key.clone());
                app
            });
    harness.run_steps(2);
    prs_held.lock().unwrap()[0].send(Ok(data)).unwrap();
    harness.run_steps(8);
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Automation")
        .click();
    harness.run_steps(4);

    let before = auto_fix_on(&harness);
    assert!(!before);
    harness.get_by_label("Auto-fix").click();
    harness.run_steps(2);
    assert_eq!(auto_fix_on(&harness), !before);
    assert!(harness.get_by_label("Auto-fix").accesskit_node().is_busy());

    held.lock().unwrap()[0].send(Ok(String::new())).unwrap();
    harness.run_steps(2);
    prs_held.lock().unwrap()[1]
        .send(Err("offline".into()))
        .unwrap();
    harness.run_steps(4);

    assert_eq!(auto_fix_on(&harness), !before);
    assert!(!harness.get_by_label("Auto-fix").accesskit_node().is_busy());
}

#[test]
fn a_failed_rebase_ask_repaints_at_once_with_its_reason() {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rebasenow-ask-fail.json");
    let _ = std::fs::remove_file(&layout);
    let data = world();
    let key = data.band.cards[0].key.clone();
    let (prw, rebase_held) = Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD).holding_rebase();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.focus_pane(prw_window::pane::Pane::Detail);
                app.state.selected = Some(key.clone());
                app.state
                    .folds
                    .keep(&Folds::part(&key, "row behind-1"), true);
                app
            });
    harness.run_steps(8);
    harness.get_by_label("Rebase now").click();
    harness.run_steps(2);
    assert_eq!(rebase_held.lock().unwrap().len(), 1);
    assert!(harness
        .get_by_label("Rebase now")
        .accesskit_node()
        .is_disabled());

    rebase_held.lock().unwrap()[0]
        .send(Err("cannot reach GitHub".into()))
        .unwrap();
    harness.step();
    assert_eq!(repaint_delay(&harness), std::time::Duration::ZERO);
    harness.step();
    assert!(!harness
        .get_by_label("Rebase now")
        .accesskit_node()
        .is_disabled());
    assert_eq!(harness.query_all_by_label("cannot reach GitHub").count(), 2);
}

#[test]
fn rebase_all_stays_hidden_until_the_list_reads_again() {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rebasenow-all-hidden.json");
    let _ = std::fs::remove_file(&layout);
    let mut data = world();
    let key0 = data.band.cards[0].key.clone();
    data.band.rebase_all = vec![key0.clone(), "api#214".into()];
    let (prw, held) = Fixed::new(data.clone(), TICKETS_WORLD, REVIEWS_WORLD).holding();
    let (prw, prs_held) = prw.holding_my_prs();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(layout, Box::new(prw));
                app.state.selected = Some(key0.clone());
                app
            });
    harness.run_steps(2);
    prs_held.lock().unwrap()[0].send(Ok(data)).unwrap();
    harness.run_steps(8);
    assert!(harness.query_by_label("Rebase all behind").is_some());

    harness.get_by_label("Rebase all behind").click();
    harness.run_steps(4);
    harness.get_by_label("Rebase all").click();
    harness.run_steps(3);
    assert_eq!(held.lock().unwrap().len(), 1);
    assert!(harness.query_by_label("Rebase all behind").is_none());

    held.lock().unwrap()[0].send(Ok("Rebased".into())).unwrap();
    harness.run_steps(4);
    assert!(!harness.state().state.pending.is_waiting());
    assert!(harness.query_by_label("Rebase all behind").is_none());
}

#[test]
fn rebase_now_takes_the_place_of_the_behind_line() {
    let (mut harness, _held) = window("rebasenow-line.json");
    assert!(harness
        .query_by_label("Behind main by 3 commits.")
        .is_some());
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    harness.get_by_label("Rebase").click();
    harness.run_steps(2);
    assert!(says_rebasing(&harness));
    assert!(harness
        .query_by_label("Behind main by 3 commits.")
        .is_none());
}

#[test]
fn each_refused_pr_gets_its_own_reason() {
    let facts = prw_window::rebaseask::RebaseFacts {
        refused: vec![
            "api #221: not yours".into(),
            "api #214: a rebase runs".into(),
        ],
        ..Default::default()
    };
    assert_eq!(facts.refusal_of("api#214"), "api #214: a rebase runs");
    assert_eq!(facts.refusal_of("api#221"), "api #221: not yours");
    assert_eq!(
        prw_window::rebaseask::RebaseFacts::default().refusal_of("api#1"),
        "Nothing to rebase"
    );
}

#[test]
fn rebase_all_says_why_in_the_band_when_the_ask_fails() {
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rebasenow-all-why.json");
    let _ = std::fs::remove_file(&layout);
    let mut data = world();
    let key0 = data.band.cards[0].key.clone();
    data.band.rebase_all = vec![key0.clone(), "api#214".into()];
    let (prw, held) = Fixed::new(data.clone(), TICKETS_WORLD, REVIEWS_WORLD).holding_rebase();
    let (prw, prs_held) = prw.holding_my_prs();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(2);
    prs_held.lock().unwrap()[0].send(Ok(data)).unwrap();
    harness.run_steps(8);
    harness.get_by_label("Rebase all behind").click();
    harness.run_steps(3);
    assert!(harness
        .get_by_label("Rebase all behind")
        .accesskit_node()
        .is_disabled());
    held.lock().unwrap()[0]
        .send(Err("cannot reach GitHub".into()))
        .unwrap();
    harness.run_steps(4);
    assert_eq!(
        harness.query_all_by_label("cannot reach GitHub").count(),
        2,
        "in the band, and in the status bar"
    );
}

fn check_calm_button(harness: &mut Harness<'static, App>, button_label: &str) {
    assert!(
        harness
            .query_all_by_label_contains(
                "Your branch moves onto main. Nobody's commits are lost; CI runs again."
            )
            .next()
            .is_some(),
        "calm rebase explanation is shown"
    );
    assert!(harness.get_by_label("Cancel").accesskit_node().is_focused());
    let rect = harness.get_by_label(button_label).rect();
    let green = prw_ui::theme::tokens(&harness.ctx).green.to_array();
    let ppp = harness.ctx.pixels_per_point();
    let x = ((rect.left() + 3.0) * ppp).to_u32().unwrap_or_default();
    let y = (rect.center().y * ppp).to_u32().unwrap_or_default();
    let image = harness.render().expect("render rebase question");
    assert_eq!(
        image.get_pixel(x, y).0,
        green,
        "{button_label} uses the solid main button fill"
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn rebase_question_for_one_and_several_prs_uses_calm_copy_main_button_and_keeps_cancel_focus() {
    let (mut harness, _held) = window("rebasenow-calm-one.json");
    harness.get_by_label("Rebase now").click();
    harness.run_steps(4);
    check_calm_button(&mut harness, "Rebase");

    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rebasenow-calm-all.json");
    let _ = std::fs::remove_file(&layout);
    let mut data = world();
    let key0 = data.band.cards[0].key.clone();
    data.band.rebase_all = vec![key0.clone(), "api#214".into()];
    let mut all_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(move |_cc| {
                let mut app = App::new(
                    layout,
                    Box::new(Fixed::new(data, TICKETS_WORLD, REVIEWS_WORLD)),
                );
                app.state.selected = Some(key0.clone());
                app
            });
    all_harness.run_steps(8);
    all_harness.get_by_label("Rebase all behind").click();
    all_harness.run_steps(4);
    check_calm_button(&mut all_harness, "Rebase all");
}
