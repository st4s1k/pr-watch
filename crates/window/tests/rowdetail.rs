use crate::common;

use common::fixed::{Fixed, REVIEWS_CARDS_WORLD, STAGES_TICKETS_WORLD, WORLD};
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::folds::Folds;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use std::path::PathBuf;

fn pane_window(name: &str, pane: Pane) -> Harness<'static, App> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rowdetail");
    std::fs::create_dir_all(&dir).unwrap();
    let layout = dir.join(name);
    let _ = std::fs::remove_file(&layout);
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world");
    prs.jira_signed_in = true;
    let prw = Fixed::new(prs, STAGES_TICKETS_WORLD, REVIEWS_CARDS_WORLD);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(pane);
    harness.run_steps(6);
    harness
}

fn double_click(harness: &mut Harness<'static, App>, label: &str) {
    let rect = harness
        .get_by_role_and_label(egui::Role::Button, label)
        .rect();
    let at = egui::pos2(rect.center().x, rect.center().y);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(at));
    for _ in 0..2 {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run_steps(4);
}

#[test]
fn my_prs_single_click_keeps_detail_closed_while_double_click_and_button_open_it() {
    let mut harness = pane_window("myprs.json", Pane::List);
    assert!(!harness.state().on_screen(Pane::Detail));

    let detail_btn = harness.get_by_label("Open Detail for api#221").rect();
    let chat_btn = harness.get_by_label("Chat about api#221").rect();
    assert!(
        detail_btn.right() < chat_btn.left(),
        "Detail button stands to the left of Chat: detail={detail_btn:?}, chat={chat_btn:?}"
    );
    assert!(
        ((chat_btn.left() - detail_btn.right()) - theme::ICON_BAR_GAP).abs() <= 1.0,
        "4 px gap between Detail and Chat: {}",
        chat_btn.left() - detail_btn.right()
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Retry upload on timeout")
        .click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click must not open a closed Detail"
    );

    double_click(&mut harness, "Retry upload on timeout");
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "double-click opens Detail"
    );

    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Detail));

    harness.get_by_label("Open Detail for api#221").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "row Detail button opens Detail in one click"
    );
}

#[test]
fn my_tickets_single_click_folds_while_double_click_and_button_open_detail_without_flipping_fold() {
    let mut harness = pane_window("mytickets.json", Pane::Tickets);
    assert!(!harness.state().on_screen(Pane::Detail));
    let fold = Folds::ticket("API-212");
    assert!(!harness.state().state.folds.open(&fold, false));

    let detail_btn = harness.get_by_label("Open Detail for API-212").rect();
    let chat_btn = harness.get_by_label("Chat about API-212").rect();
    assert!(
        detail_btn.right() < chat_btn.left(),
        "Detail button stands to the left of Chat: detail={detail_btn:?}, chat={chat_btn:?}"
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Refunds for lost parcels")
        .click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().state.tickets.picked.as_deref(),
        Some("API-212")
    );
    assert!(
        harness.state().state.folds.open(&fold, false),
        "single-click keeps toggling the fold"
    );
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click must not open a closed Detail"
    );

    double_click(&mut harness, "Refunds for lost parcels");
    assert!(
        harness.state().on_screen(Pane::Detail),
        "double-click opens Detail"
    );
    assert!(
        harness.state().state.folds.open(&fold, false),
        "double-click preserves the fold state"
    );

    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    let was_open = harness.state().state.folds.open(&fold, false);
    harness.get_by_label("Open Detail for API-212").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().state.tickets.picked.as_deref(),
        Some("API-212")
    );
    assert!(
        harness.state().on_screen(Pane::Detail),
        "row Detail button opens Detail in one click"
    );
    assert_eq!(
        harness.state().state.folds.open(&fold, false),
        was_open,
        "row Detail button leaves fold unchanged"
    );
}

#[test]
fn pr_reviews_single_click_keeps_detail_closed_while_double_click_and_button_open_it() {
    let mut harness = pane_window("reviews.json", Pane::Reviews);
    let row = "Cap the daily orders per customer, #209, Checks failed · Inês fixes them";
    assert!(!harness.state().on_screen(Pane::Detail));

    harness
        .get_by_role_and_label(egui::Role::Button, row)
        .click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.reviews.picked(), Some("api#209"));
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click must not open a closed Detail"
    );

    double_click(&mut harness, row);
    assert_eq!(harness.state().state.reviews.picked(), Some("api#209"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "double-click opens Detail"
    );

    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Detail));

    harness.get_by_label("Open Detail for api#209").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.reviews.picked(), Some("api#209"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "row Detail button opens Detail in one click"
    );
}
