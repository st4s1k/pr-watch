use crate::common;

use common::watching::{window, window_sized, Watching};
use eframe::egui::{self, vec2, Rect, Role, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::app::App;
use prw_window::ask::Ask;
use prw_window::loginitem::LoginFailed;
use prw_window::minepress::MinePress;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::settings::Section;

const PANEL: &str = include_str!("worlds/panel.json");

fn panel(name: &str, world: &str) -> Harness<'static, App> {
    crate::topbar::open(name, world).0
}

fn noted() -> String {
    let mut world: serde_json::Value = serde_json::from_str(PANEL).unwrap();
    world["pauseNote"] = serde_json::json!({"text": "Pause is now Manual.", "back": null});
    world["providerNote"] = serde_json::json!({"text": "The provider changed."});
    world.to_string()
}

fn settings(name: &str, section: Section, size: egui::Vec2) -> Harness<'static, App> {
    let mut harness = window_sized(name, Watching::new().0, size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = section;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    harness
}

fn click<S>(harness: &mut Harness<'static, S>, name: &str) {
    harness.get_by_label(name).scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

fn button<S>(harness: &Harness<'static, S>, name: &str) -> Rect {
    harness
        .get_all_by_role_and_label(Role::Button, name)
        .next_back()
        .unwrap_or_else(|| panic!("no button named {name}"))
        .rect()
}

fn shut_down(name: &str) -> Harness<'static, App> {
    let mut harness = panel(name, PANEL);
    harness
        .get_by_role_and_label(Role::Button, "Shut down")
        .click();
    harness.run_steps(4);
    harness
}

fn uninstall(name: &str) -> Harness<'static, App> {
    let mut harness = settings(name, Section::Accounts, vec2(1400.0, 900.0));
    click(&mut harness, "Uninstall PR Watch");
    harness
}

fn login_failed() -> Harness<'static, ()> {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(900.0, 600.0))
            .build_ui(|ui| {
                let failed = LoginFailed {
                    way: "on",
                    detail: "not in a bundle".into(),
                };
                let _ = failed.show(ui.ctx());
            });
    harness.run_steps(4);
    harness
}

fn rebase() -> Harness<'static, Option<Ask>> {
    let action = CardAction::Mine {
        key: "api#1".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(1),
        press: MinePress::Rebase {
            keys: vec!["api#1".into()],
        },
    };
    let ask = Ask::calm("Rebase api #1 on main?", "CI runs again.", "Rebase", action);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(900.0, 600.0))
            .build_ui_state(
                |ui, asking: &mut Option<Ask>| {
                    let _ = Ask::show(ui.ctx(), asking);
                },
                Some(ask),
            );
    harness.run_steps(4);
    harness
}

fn at_the_right<S>(harness: &Harness<'static, S>, title: &str, width: f32, press: &str) {
    let right = harness.get_by_label(title).rect().left() + width;
    let rect = button(harness, press);
    assert!(
        (rect.right() - right).abs() < 1.5,
        "{press} ends at {} and the dialog at {right}",
        rect.right()
    );
}

fn cancel_left_of<S>(harness: &Harness<'static, S>, cancel: &str, press: &str) {
    let (cancel, press) = (button(harness, cancel), button(harness, press));
    assert!(
        cancel.right() <= press.left(),
        "Cancel {cancel:?} sits left of the press {press:?}"
    );
}

#[test]
fn foot_cancel_sits_left_of_the_press() {
    let harness = shut_down("foot-shut-down.json");
    cancel_left_of(&harness, "Cancel", "Shut down");
    at_the_right(
        &harness,
        "Shut down PR Watch?",
        theme::ASK_WIDTH,
        "Shut down",
    );

    let harness = rebase();
    cancel_left_of(&harness, "Cancel", "Rebase");
    at_the_right(
        &harness,
        "Rebase api #1 on main?",
        theme::ASK_WIDTH,
        "Rebase",
    );

    let harness = login_failed();
    cancel_left_of(&harness, "Got it", "Open Login Items");
    let title = "Open at Login could not be turned on";
    at_the_right(&harness, title, theme::ASK_WIDTH, "Open Login Items");

    let harness = uninstall("foot-uninstall.json");
    cancel_left_of(&harness, "Cancel", "Uninstall");
    let title = "Uninstall PR Watch?";
    at_the_right(&harness, title, theme::DIALOG_WIDTH, "Uninstall");

    let mut harness = settings(
        "foot-add-repo.json",
        Section::ReposRules,
        vec2(1400.0, 900.0),
    );
    click(&mut harness, "Pick from GitHub\u{2026}");
    at_the_right(&harness, "Add repo", theme::DIALOG_WIDTH, "Cancel");
}

fn one_height<S>(harness: &Harness<'static, S>, cancel: &str, press: &str) {
    let (cancel, press) = (button(harness, cancel), button(harness, press));
    assert!(
        (cancel.top() - press.top()).abs() < 0.1 && (cancel.bottom() - press.bottom()).abs() < 0.1,
        "the box button {cancel:?} and the press {press:?} are one height"
    );
}

#[test]
fn the_buttons_of_a_foot_are_one_height() {
    one_height(&rebase(), "Cancel", "Rebase");
    one_height(&login_failed(), "Got it", "Open Login Items");
    one_height(&shut_down("height-shut-down.json"), "Cancel", "Shut down");
}

fn wears_power_fill<S>(harness: &Harness<'static, S>, name: &str) {
    let t = theme::tokens(&harness.ctx);
    let want = button(harness, name);
    let found = harness.output().shapes.iter().any(|clipped| {
        let Shape::Rect(shape) = &clipped.shape else {
            return false;
        };
        shape.fill == t.red_wash
            && shape.stroke.color == t.red_edge
            && shape.rect.center().distance(want.center()) < 2.0
            && (shape.rect.width() - want.width()).abs() < 3.0
    });
    assert!(found, "{name} has no red fill and edge at {want:?}");
}

#[test]
fn danger_press_wears_power_fill() {
    let mut power = panel("fill-power.json", PANEL);
    power
        .get_by_role_and_label(Role::Button, "Shut down")
        .hover();
    power.run_steps(4);
    wears_power_fill(&power, "Shut down");
    wears_power_fill(&shut_down("fill-shut-down.json"), "Shut down");
    wears_power_fill(&uninstall("fill-uninstall.json"), "Uninstall");
}

#[test]
fn modal_close_mark_closes() {
    for pane in [Pane::Settings, Pane::Welcome] {
        let mut harness = window(&format!("close-{pane:?}.json"), Watching::new().0);
        harness.state_mut().focus_pane(pane);
        harness.run_steps(8);
        let modal = harness.state().pane_rect(pane).unwrap();
        let mark = button(&harness, "Close");
        assert!(
            (mark.right() - modal.right()).abs() < 1.5 && (mark.top() - modal.top()).abs() < 1.5,
            "{pane:?}: Close {mark:?} is at the top right of {modal:?}"
        );
        let under: Vec<String> = harness
            .query_all_by(|node| matches!(node.role(), Role::Button | Role::Link | Role::ComboBox))
            .filter(|node| {
                node.rect() != mark
                    && modal.expand(1.0).contains_rect(node.rect())
                    && node.rect().intersects(mark.shrink(1.0))
            })
            .map(|node| format!("{:?}", node.rect()))
            .collect();
        assert!(under.is_empty(), "{pane:?}: the mark covers {under:?}");
        harness.get_by_role_and_label(Role::Button, "Close").click();
        harness.run_steps(4);
        assert!(!harness.state().on_screen(pane), "{pane:?} closed");
    }
}

#[test]
fn usage_scrollbar_shown() {
    let mut harness = window("usage-scrollbar.json", Watching::new().0);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(30);
    let modal = harness.state().pane_rect(Pane::Usage).unwrap();
    let bar = harness.output().shapes.iter().any(|clipped| {
        let Shape::Rect(shape) = &clipped.shape else {
            return false;
        };
        let rect = shape.rect;
        shape.fill != egui::Color32::TRANSPARENT
            && rect.width() <= 12.0
            && rect.height() >= 40.0
            && rect.right() <= modal.right() + 1.0
            && rect.left() >= modal.right() - 16.0
    });
    assert!(bar, "no scrollbar at the right of {modal:?}");
}

#[test]
fn no_button_says_ok() {
    let harness = panel("no-ok-notices.json", &noted());
    assert_eq!(
        harness
            .query_all_by_role_and_label(Role::Link, "Got it")
            .count(),
        2
    );
    for role in [Role::Button, Role::Link] {
        assert!(harness.query_by_role_and_label(role, "OK").is_none());
    }
    let harness = login_failed();
    assert!(harness
        .query_by_role_and_label(Role::Button, "OK")
        .is_none());
    harness.get_by_role_and_label(Role::Button, "Got it");
}

fn one_row(harness: &Harness<'static, App>, names: &[&str]) {
    for name in names {
        let found: Vec<Rect> = harness
            .query_all_by_label(name)
            .map(|node| node.rect())
            .collect();
        assert!(!found.is_empty(), "no {name}");
        for rect in found {
            assert!(
                rect.height() <= theme::CONTROL_HIGH + 2.0,
                "{name} wraps: {rect:?}"
            );
        }
    }
}

#[test]
fn buttons_keep_one_row_at_min_width() {
    let small = vec2(800.0, 500.0);
    let mut harness = window_sized("narrow-chat.json", Watching::new().0, small);
    harness.state_mut().focus_pane(Pane::Chat);
    harness.run_steps(10);
    one_row(&harness, &["New chat"]);

    let mut harness = window_sized("narrow-errors.json", Watching::new().0, small);
    harness.state_mut().focus_pane(Pane::Errors);
    harness.run_steps(10);
    one_row(&harness, &["Acknowledge all"]);

    let harness = settings("narrow-repos.json", Section::ReposRules, small);
    one_row(&harness, &["Pick from GitHub\u{2026}", "Undo last save"]);

    let mut harness = settings("narrow-groups.json", Section::ReposRules, small);
    click(&mut harness, "Groups & presets");
    one_row(&harness, &["+ Add group"]);
}

#[test]
fn long_presses_widen_the_dialog_and_stay_right_of_its_title() {
    let mut world: serde_json::Value = serde_json::from_str(PANEL).unwrap();
    world["running"] = serde_json::json!(["api #7"]);
    let mut harness = panel("long-presses.json", &world.to_string());
    harness
        .get_by_role_and_label(Role::Button, "Shut down")
        .click();
    harness.run_steps(6);
    let title = harness.get_by_label("Shut down PR Watch?").rect();
    let cancel = button(&harness, "Cancel");
    assert!(
        cancel.left() >= title.left() - 1.5,
        "Cancel {cancel:?} spills left of the title {title:?}"
    );
}
