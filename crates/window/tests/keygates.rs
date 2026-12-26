use crate::common::watching::{window, Seen, Watching};
use eframe::egui::{self, Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::ask::Ask;
use prw_window::chatstate::ChatUse;
use prw_window::myprs::Card;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::slot::Slot;
use prw_window::waitform::WaitForm;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

fn shift_tap(harness: &mut Harness<'static, App>, down: f64, up: f64) {
    harness.input_mut().time = Some(down);
    harness.event(Event::ModifiersChanged(Modifiers::SHIFT));
    harness.step();
    harness.input_mut().time = Some(up);
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.step();
}

fn step_at(harness: &mut Harness<'static, App>, at: f64) {
    harness.input_mut().time = Some(at);
    harness.step();
}

fn ctrl_shortcut_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::CTRL
    } else {
        Modifiers::CTRL | Modifiers::COMMAND
    }
}

fn assert_shortcuts_blocked(
    harness: &mut Harness<'static, App>,
    seen: &Arc<Mutex<Seen>>,
    context: &str,
) {
    let view_before = harness.state().frame.view;
    let open_before: Vec<_> = Slot::ALL
        .into_iter()
        .map(|slot| harness.state().frame.open_in(slot))
        .collect();
    let checks_before = seen.lock().unwrap().checks;

    for (modifiers, key) in [
        (Modifiers::COMMAND, Key::Num1),
        (Modifiers::COMMAND, Key::Num2),
        (Modifiers::COMMAND, Key::Num8),
        (ctrl_shortcut_modifiers(), Key::Tab),
        (Modifiers::COMMAND, Key::F),
        (Modifiers::COMMAND | Modifiers::SHIFT, Key::P),
        (Modifiers::COMMAND, Key::R),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run_steps(2);
    }

    let now = harness.ctx.input(|i| i.time);
    shift_tap(harness, now + 0.5, now + 0.55);
    shift_tap(harness, now + 0.7, now + 0.75);
    harness.run_steps(2);

    assert_eq!(
        harness.state().frame.view,
        view_before,
        "{context}: view must not switch"
    );
    let open_after: Vec<_> = Slot::ALL
        .into_iter()
        .map(|slot| harness.state().frame.open_in(slot))
        .collect();
    assert_eq!(
        open_after, open_before,
        "{context}: tool panes must not switch"
    );
    assert!(
        harness.state().state.search.is_none(),
        "{context}: search must not open"
    );
    assert_eq!(
        seen.lock().unwrap().checks,
        checks_before,
        "{context}: check-now must not fire"
    );
}

#[test]
fn modals_block_global_shortcuts_and_double_shift() {
    let (prw, seen) = Watching::new();
    let mut harness = window("keygates-settings.json", prw.answering_checks());
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(3);
    assert_eq!(harness.state().frame.modal, Some(Pane::Settings));
    assert_shortcuts_blocked(&mut harness, &seen, "Settings modal");

    let (prw, seen) = Watching::new();
    let mut harness = window("keygates-welcome.json", prw.answering_checks());
    harness.state_mut().focus_pane(Pane::Welcome);
    harness.run_steps(3);
    assert_eq!(harness.state().frame.modal, Some(Pane::Welcome));
    assert_shortcuts_blocked(&mut harness, &seen, "Welcome modal");

    let (prw, seen) = Watching::new();
    let mut harness = window("keygates-ask.json", prw.answering_checks());
    harness.state_mut().state.asking = Some(Ask::new(
        "Drop this draft?",
        "The text will be lost.",
        "Drop",
        CardAction::Start {
            key: "api#1".into(),
            repo: "api".into(),
            number: prw_types::PrNumber::new(1),
        },
    ));
    harness.run_steps(3);
    assert!(
        harness.ctx.memory(|m| m.top_modal_layer().is_some()),
        "Ask opens an egui modal layer"
    );
    assert_shortcuts_blocked(&mut harness, &seen, "Ask modal");

    let (prw, seen) = Watching::new();
    let mut harness = window("keygates-waitform.json", prw.answering_checks());
    harness.state_mut().state.wait_form = Some(WaitForm::new(&Card {
        key: "api#221".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(221),
        wait_ticket: "API-12".into(),
        ..Card::default()
    }));
    harness.run_steps(3);
    assert!(
        harness.ctx.memory(|m| m.top_modal_layer().is_some()),
        "WaitForm opens an egui modal layer"
    );
    assert_shortcuts_blocked(&mut harness, &seen, "WaitForm modal");
}

#[test]
fn screen_dialog_blocks_global_shortcuts_and_keeps_its_keys() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .answering_checks()
        .with_keys(BTreeMap::from([("check-now".into(), "Ctrl+R".into())]));
    let mut harness = window("keygates-screen.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Sessions);
    harness.run_steps(6);

    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(6);
    assert!(harness.state().state.sessions.screen.is_some());

    assert_shortcuts_blocked(&mut harness, &seen, "ScreenDialog view-only");

    harness
        .get_by_role_and_label(egui::Role::CheckBox, "Allow input")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Button, "Allow input")
        .click();
    harness.run_steps(4);

    let checks_before = seen.lock().unwrap().checks;
    harness.key_press_modifiers(ctrl_shortcut_modifiers(), Key::R);
    harness.run_steps(4);

    assert_eq!(
        seen.lock().unwrap().checks,
        checks_before,
        "Ctrl+R must not fire Check now while ScreenDialog is open"
    );
    let sent: String = seen
        .lock()
        .unwrap()
        .keys
        .iter()
        .map(|(_, bytes)| bytes.as_str())
        .collect();
    assert_eq!(
        sent, "\u{12}",
        "Ctrl+R must reach ScreenDialog without global shortcuts stealing it"
    );

    let now = harness.ctx.input(|i| i.time);
    shift_tap(&mut harness, now + 0.5, now + 0.55);
    shift_tap(&mut harness, now + 0.7, now + 0.75);
    harness.run_steps(2);
    assert!(
        harness.state().state.search.is_none(),
        "Double-Shift must not open Search over interactive ScreenDialog"
    );
}

#[test]
fn text_edit_focus_blocks_double_shift() {
    let (prw, _seen) = Watching::new();
    let mut harness = window("keygates-textedit.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(8);

    harness.get_by_label("Message").click();
    harness.run_steps(3);
    assert!(
        harness.ctx.egui_wants_keyboard_input(),
        "Message TextEdit owns keyboard input"
    );

    let now = harness.ctx.input(|i| i.time);
    shift_tap(&mut harness, now + 0.5, now + 0.55);
    shift_tap(&mut harness, now + 0.7, now + 0.75);
    harness.run_steps(2);

    assert!(
        harness.state().state.search.is_none(),
        "Double-Shift must not open Search while a TextEdit has focus"
    );
}

#[test]
fn double_shift_resets_across_modal_and_text_edit_suppression() {
    let (prw, _seen) = Watching::new();
    let mut harness = window("keygates-reset.json", prw);
    let base = harness.ctx.input(|i| i.time) + 1.0;

    shift_tap(&mut harness, base, base + 0.05);
    harness.state_mut().focus_pane(Pane::Settings);
    step_at(&mut harness, base + 0.10);
    harness.state_mut().close_pane(Pane::Settings);
    step_at(&mut harness, base + 0.15);
    shift_tap(&mut harness, base + 0.20, base + 0.25);
    assert!(
        harness.state().state.search.is_none(),
        "Shift tap before modal must not combine with tap right after closing it"
    );

    let t2 = base + 1.0;
    harness.state_mut().focus_pane(Pane::Settings);
    step_at(&mut harness, t2);
    shift_tap(&mut harness, t2 + 0.05, t2 + 0.10);
    harness.state_mut().close_pane(Pane::Settings);
    step_at(&mut harness, t2 + 0.15);
    shift_tap(&mut harness, t2 + 0.20, t2 + 0.25);
    assert!(
        harness.state().state.search.is_none(),
        "Shift tap during modal must not combine with tap right after closing it"
    );

    let t3 = base + 2.0;
    harness.state_mut().open_chat(ChatUse::clean());
    for step in 0..8 {
        step_at(&mut harness, t3 + f64::from(step) * 0.02);
    }
    if let Some(id) = harness.ctx.memory(egui::Memory::focused) {
        harness.ctx.memory_mut(|m| m.surrender_focus(id));
    }
    step_at(&mut harness, t3 + 0.20);
    assert!(!harness.ctx.egui_wants_keyboard_input());

    let t4 = base + 3.0;
    shift_tap(&mut harness, t4, t4 + 0.05);
    if let Some(chat) = harness.state_mut().state.chats.current_mut() {
        chat.focus = true;
    }
    step_at(&mut harness, t4 + 0.08);
    step_at(&mut harness, t4 + 0.11);
    assert!(
        harness.ctx.egui_wants_keyboard_input(),
        "chat TextEdit took focus without a pointer click"
    );
    harness.state_mut().close_pane(Pane::Chat);
    step_at(&mut harness, t4 + 0.14);
    step_at(&mut harness, t4 + 0.17);
    assert!(!harness.ctx.egui_wants_keyboard_input());
    shift_tap(&mut harness, t4 + 0.20, t4 + 0.25);
    assert!(
        harness.state().state.search.is_none(),
        "Shift tap before TextEdit focus must not combine with tap right after blurring"
    );

    let t5 = base + 4.0;
    harness.state_mut().open_chat(ChatUse::clean());
    for step in 0..6 {
        step_at(&mut harness, t5 + f64::from(step) * 0.02);
    }
    if let Some(chat) = harness.state_mut().state.chats.current_mut() {
        chat.focus = true;
    }
    step_at(&mut harness, t5 + 0.20);
    step_at(&mut harness, t5 + 0.22);
    assert!(harness.ctx.egui_wants_keyboard_input());
    shift_tap(&mut harness, t5 + 0.25, t5 + 0.30);
    harness.state_mut().close_pane(Pane::Chat);
    step_at(&mut harness, t5 + 0.33);
    step_at(&mut harness, t5 + 0.36);
    assert!(!harness.ctx.egui_wants_keyboard_input());
    shift_tap(&mut harness, t5 + 0.40, t5 + 0.45);
    assert!(
        harness.state().state.search.is_none(),
        "Shift tap during TextEdit focus must not combine with tap right after blurring"
    );

    shift_tap(&mut harness, t5 + 0.55, t5 + 0.60);
    assert!(
        harness.state().state.search.is_some(),
        "Double-Shift still opens Search when nothing suppresses it"
    );
}
