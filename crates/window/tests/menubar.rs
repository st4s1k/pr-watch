use crate::common::bars::{Bars, SlowCall};
use crate::panelled;

use eframe::egui::{
    self, Context, Key, Modifiers, OutputCommand, RawInput, ViewportCommand, ViewportEvent,
    ViewportId,
};
use egui_kittest::Harness;
use panelled::Panelled;
use prw_core::spans::Spans;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use prw_window::app::App;
use prw_window::helplinks::HelpLinks;
use prw_window::menuaction::MenuAction;
use prw_window::pane::Pane;
use prw_window::panelstate::{Outside, PanelAsk};
use prw_window::presence::{Knock, Presence};
use std::path::PathBuf;
use std::sync::mpsc::{channel, SyncSender};

const WORLD: &str = include_str!("worlds/panel.json");

fn built(name: &str, ready: impl FnOnce(App) -> App + 'static) -> Harness<'static, App> {
    let (prw, _) = Panelled::new(&[WORLD]);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("menubar")
        .join(name);
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(move |_cc| ready(App::new(layout, Box::new(prw))))
}

fn open(name: &str) -> Harness<'static, App> {
    let mut harness = built(name, |app| app);
    harness.run_steps(3);
    harness
}

fn open_hidden(name: &str) -> (Harness<'static, App>, SyncSender<Knock>) {
    let (hand, handed) = channel();
    let mut harness = built(name, move |app| {
        hand.send(app.knocks()).unwrap();
        app.start_hidden()
    });
    harness.run_steps(3);
    assert!(harness.state().is_hidden());
    (harness, handed.recv().unwrap())
}

fn open_with_icon(name: &str) -> (Harness<'static, App>, Bars) {
    let bars = Bars::default();
    let tray = bars.tray();
    let clock = bars.frame_clock();
    let mut harness = built(name, |app| app.with_tray(tray).with_frame_clock(clock));
    harness.run_steps(3);
    (harness, bars)
}

fn told(harness: &Harness<'static, App>) -> Vec<ViewportCommand> {
    harness.output().viewport_output[&ViewportId::ROOT]
        .commands
        .clone()
}

fn close_asked(harness: &mut Harness<'static, App>) {
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    harness.step();
}

fn shows(commands: &[ViewportCommand]) -> bool {
    commands.contains(&ViewportCommand::Visible(true))
}

#[test]
fn closing_the_window_hides_it_and_the_app_goes_on() {
    let mut harness = open("close.json");
    close_asked(&mut harness);
    let commands = told(&harness);
    assert!(
        commands.contains(&ViewportCommand::CancelClose),
        "the close is not let through: {commands:?}"
    );
    assert!(
        commands.contains(&ViewportCommand::Visible(false)),
        "the window goes out of sight: {commands:?}"
    );
    assert!(harness.state().is_hidden());
}

#[test]
fn a_hidden_window_asks_for_one_pass_of_ui_at_each_wake_so_the_icon_and_the_panel_live() {
    let ctx = Context::default();
    let mut presence = Presence::default();
    let paint_asked = |commands: Option<&Vec<ViewportCommand>>| {
        commands.is_some_and(|c| c.contains(&ViewportCommand::RequestPaintWhileHidden))
    };
    let pass = |presence: &mut Presence, time: f64| {
        let input = RawInput {
            time: Some(time),
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            presence.keep_running(ui.ctx());
            presence.frame(ui.ctx());
        });
        out.textures_delta.clear();
        paint_asked(Some(&out.viewport_output[&ViewportId::ROOT].commands))
    };
    let wake = |presence: &mut Presence| {
        let out = ctx.run_logic(&RawInput::default(), |ctx| presence.keep_running(ctx));
        paint_asked(out.viewport_commands.get(&ViewportId::ROOT))
    };
    pass(&mut presence, 0.5);
    assert!(!wake(&mut presence), "a shown window needs no such ask");
    presence.hide(&ctx);
    assert!(
        wake(&mut presence),
        "a hidden one has run no ui for this wake"
    );
    assert!(
        !pass(&mut presence, 1.0),
        "the pass that runs ui is not asked for again"
    );
    assert!(wake(&mut presence), "the next wake asks again");
}

#[test]
fn the_panels_open_pr_watch_shows_the_hidden_window_again() {
    let mut harness = open("open.json");
    close_asked(&mut harness);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .panel_outside(Outside::Pane(Pane::List), &ctx, 1.0);
    harness.step();
    let commands = told(&harness);
    assert!(shows(&commands), "{commands:?}");
    assert!(commands.contains(&ViewportCommand::Focus), "{commands:?}");
    assert!(!harness.state().is_hidden());
}

#[test]
fn a_click_on_the_dock_icon_shows_the_hidden_window_again() {
    let mut harness = open("dock.json");
    let dock = harness.state().knocks();
    close_asked(&mut harness);
    dock.send(Knock::Reopen).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(shows(&commands), "{commands:?}");
    assert!(commands.contains(&ViewportCommand::Focus), "{commands:?}");
    assert!(!harness.state().is_hidden());
}

#[test]
fn a_click_on_the_dock_icon_shows_a_window_that_started_hidden() {
    let (mut harness, dock) = open_hidden("dock-start-hidden.json");
    dock.send(Knock::Reopen).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(shows(&commands), "{commands:?}");
    assert!(!harness.state().is_hidden());
}

#[test]
fn prw_quit_ends_an_app_whose_window_started_hidden() {
    let (mut harness, knocks) = open_hidden("quit-start-hidden.json");
    knocks.send(Knock::Quit).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(commands.contains(&ViewportCommand::Close), "{commands:?}");
}

fn a_review_runs(harness: &mut Harness<'static, App>) {
    let answer = &mut harness.state_mut().state.panel.answer;
    answer.as_mut().unwrap().running = vec!["api #209".into()];
}

#[test]
fn prw_quit_ends_the_app_with_no_question_while_a_review_runs() {
    let mut harness = open("quit-review-runs.json");
    a_review_runs(&mut harness);
    let knocks = harness.state().knocks();
    knocks.send(Knock::Quit).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(commands.contains(&ViewportCommand::Close), "{commands:?}");
    assert_eq!(harness.state().state.panel.asking, None);
}

#[test]
fn prw_quit_ends_the_app_whose_window_already_asks_whether_to_quit() {
    let mut harness = open("quit-asked-already.json");
    a_review_runs(&mut harness);
    let knocks = harness.state().knocks();
    knocks.send(Knock::CmdQ).unwrap();
    harness.step();
    knocks.send(Knock::Quit).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(commands.contains(&ViewportCommand::Close), "{commands:?}");
}

#[test]
fn prw_quit_ends_the_app_also_when_another_knock_came_just_before_it() {
    for (name, before) in [("cmd-q", Knock::CmdQ), ("restart", Knock::Restart)] {
        let mut harness = open(&format!("quit-after-{name}.json"));
        a_review_runs(&mut harness);
        let knocks = harness.state().knocks();
        knocks.send(before).unwrap();
        knocks.send(Knock::Quit).unwrap();
        harness.step();
        let commands = told(&harness);
        assert!(commands.contains(&ViewportCommand::Close), "{commands:?}");
    }
}

#[test]
fn cmd_q_while_a_review_runs_asks_first() {
    let mut harness = open("cmd-q-review-runs.json");
    a_review_runs(&mut harness);
    let knocks = harness.state().knocks();
    knocks.send(Knock::CmdQ).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(!commands.contains(&ViewportCommand::Close), "{commands:?}");
    assert_eq!(harness.state().state.panel.asking, Some(PanelAsk::Quit));
}

#[test]
fn a_click_on_the_dock_icon_of_a_shown_window_changes_nothing() {
    let mut harness = open("dock-shown.json");
    let dock = harness.state().knocks();
    dock.send(Knock::Reopen).unwrap();
    harness.step();
    assert!(!shows(&told(&harness)));
}

#[test]
fn quit_ends_the_app_and_its_close_is_let_through() {
    let mut harness = open("quit.json");
    let ctx = harness.ctx.clone();
    harness.state_mut().panel_outside(Outside::Quit, &ctx, 1.0);
    harness.step();
    assert!(
        told(&harness).contains(&ViewportCommand::Close),
        "Quit asks the window to close"
    );
    close_asked(&mut harness);
    let commands = told(&harness);
    assert!(
        !commands.contains(&ViewportCommand::CancelClose),
        "the close that Quit asked for is not cancelled: {commands:?}"
    );
    assert!(!harness.state().is_hidden());
}

#[test]
fn cmd_q_runs_the_apps_quit_so_the_window_closes_and_its_close_is_let_through() {
    let mut harness = open("cmd-q.json");
    let knocks = harness.state().knocks();
    knocks.send(Knock::CmdQ).unwrap();
    harness.step();
    assert!(
        told(&harness).contains(&ViewportCommand::Close),
        "Cmd-Q asks the window to close"
    );
}

#[test]
fn a_launch_while_the_window_is_hidden_shows_it_and_brings_it_to_the_front() {
    let mut harness = open("launch.json");
    close_asked(&mut harness);
    assert!(harness.state().is_hidden());
    harness.state().knocks().send(Knock::Reopen).unwrap();
    harness.step();
    let commands = told(&harness);
    assert!(
        shows(&commands) && commands.contains(&ViewportCommand::Focus),
        "{commands:?}"
    );
}

fn drawn_marks(asked: &std::sync::Arc<std::sync::Mutex<panelled::Asked>>) -> usize {
    asked.lock().unwrap().drawn
}

#[test]
fn a_shown_window_marks_itself_drawn_at_each_frame() {
    let (prw, asked) = Panelled::new(&[WORLD]);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("menubar")
        .join("drawn.json");
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    let before = drawn_marks(&asked);
    assert!(before >= 3, "{before}");
    harness.step();
    assert_eq!(drawn_marks(&asked), before + 1);
}

fn hidden_window(
    name: &str,
) -> (
    Harness<'static, App>,
    std::sync::Arc<std::sync::Mutex<panelled::Asked>>,
) {
    let (prw, asked) = Panelled::new(&[WORLD]);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("menubar")
        .join(name);
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    close_asked(&mut harness);
    assert!(harness.state().is_hidden());
    (harness, asked)
}

#[test]
fn a_hidden_window_does_not_mark_itself_drawn() {
    let (mut harness, asked) = hidden_window("drawn-hidden.json");
    let before = drawn_marks(&asked);
    harness.run_steps(3);
    assert_eq!(drawn_marks(&asked), before);
}

#[test]
fn an_occluded_window_with_the_panel_closed_does_not_mark_itself_drawn() {
    let (prw, asked) = Panelled::new(&[WORLD]);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("menubar")
        .join("drawn-occluded.json");
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .occluded = Some(true);
    let before = drawn_marks(&asked);
    harness.run_steps(3);
    assert_eq!(drawn_marks(&asked), before);
    harness.state_mut().state.panel.open = true;
    harness.step();
    assert_eq!(drawn_marks(&asked), before + 1);
}

#[test]
fn a_hidden_window_with_the_menu_bar_panel_open_marks_itself_drawn() {
    let (mut harness, asked) = hidden_window("drawn-panel.json");
    harness.state_mut().state.panel.open = true;
    let before = drawn_marks(&asked);
    harness.step();
    assert_eq!(drawn_marks(&asked), before + 1);
}

fn logic_alone(harness: &mut Harness<'static, App>) -> Vec<ViewportCommand> {
    let ctx = harness.ctx.clone();
    let app = harness.state_mut();
    ctx.run_logic(&RawInput::default(), |ctx| app.run_logic(ctx))
        .viewport_commands
        .get(&ViewportId::ROOT)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_dock_click_on_a_hidden_window_is_taken_without_a_pass_of_ui() {
    let mut harness = open("dock-logic.json");
    let dock = harness.state().knocks();
    close_asked(&mut harness);
    dock.send(Knock::Reopen).unwrap();
    let commands = logic_alone(&mut harness);
    assert!(shows(&commands), "{commands:?}");
    assert!(!harness.state().is_hidden());
}

#[test]
fn a_quit_asked_of_a_hidden_window_is_taken_without_a_pass_of_ui() {
    let mut harness = open("quit-logic.json");
    let dock = harness.state().knocks();
    close_asked(&mut harness);
    dock.send(Knock::CmdQ).unwrap();
    let commands = logic_alone(&mut harness);
    assert!(commands.contains(&ViewportCommand::Close), "{commands:?}");
}

#[test]
fn a_dock_click_on_a_shown_window_in_the_logic_step_changes_nothing() {
    let mut harness = open("dock-shown-logic.json");
    let dock = harness.state().knocks();
    dock.send(Knock::Reopen).unwrap();
    let commands = logic_alone(&mut harness);
    assert!(!shows(&commands), "{commands:?}");
}

fn step_of_a_frame_slowed_by(
    harness: &mut Harness<'static, App>,
    bars: &Bars,
    slow: SlowCall,
) -> serde_json::Value {
    let dir = fresh_dir("prw-menubar-slow");
    let panel = &mut harness.state_mut().state.panel;
    panel.answer = None;
    panel.lost = Some("The state is not read".into());
    *bars.slow.lock().unwrap() = Some(slow);
    let ((), lines) = Spans::caught(&StateDir::new(&dir), || harness.step());
    let slowed = SlowCall::TAKES.as_secs_f64() * 1000.0;
    let line = lines
        .iter()
        .find(|line| line["ms"].as_f64() >= Some(slowed))
        .expect("the slow frame is written");
    line["step"].clone()
}

#[test]
fn a_seen_frame_slow_in_the_icon_or_in_its_menu_names_that_part() {
    for (slow, step) in [(SlowCall::Icon, "tray_icon"), (SlowCall::Menu, "tray_menu")] {
        let (mut harness, bars) = open_with_icon(&format!("slow-seen-{step}.json"));
        assert_eq!(step_of_a_frame_slowed_by(&mut harness, &bars, slow), step);
    }
}

#[test]
fn a_hidden_frame_slow_in_the_icon_or_in_its_menu_names_that_part() {
    for (slow, step) in [(SlowCall::Icon, "tray_icon"), (SlowCall::Menu, "tray_menu")] {
        let (mut harness, bars) = open_with_icon(&format!("slow-hidden-{step}.json"));
        close_asked(&mut harness);
        assert_eq!(step_of_a_frame_slowed_by(&mut harness, &bars, slow), step);
    }
}

fn offered(bars: &Bars, pane: Pane) -> bool {
    let menus = bars.app_menus.lock().unwrap();
    let menu = menus.last().expect("the app menu was set");
    #[cfg(feature = "dev")]
    let items = menu.view_panes.iter().chain(&menu.dev_panes);
    #[cfg(not(feature = "dev"))]
    let items = menu.view_panes.iter();
    items
        .into_iter()
        .find(|item| item.action == MenuAction::Show(pane))
        .expect("the pane is in the View menu")
        .enabled
}

#[test]
fn a_pane_opened_from_the_keyboard_is_in_the_app_menu_one_frame_later_set_once() {
    let (mut harness, bars) = open_with_icon("key-app-menu.json");
    #[cfg(all(feature = "plus", not(feature = "dev")))]
    let pane = Pane::Sessions;
    #[cfg(not(feature = "plus"))]
    let pane = Pane::Logs;
    #[cfg(feature = "dev")]
    let pane = Pane::Chat;
    assert!(offered(&bars, pane));
    let before = bars.app_menus.lock().unwrap().len();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num8);
    harness.step();
    assert!(harness.state().on_screen(pane));
    harness.step();
    assert!(!offered(&bars, pane), "a pane on screen is not offered");
    harness.run_steps(3);
    assert_eq!(bars.app_menus.lock().unwrap().len(), before + 1);
}

fn docs_opened(harness: &mut Harness<'static, App>, frames: usize) -> usize {
    (0..frames)
        .map(|_| {
            harness.step();
            let commands = &harness.output().platform_output.commands;
            commands
                .iter()
                .filter(|command| {
                    matches!(command, OutputCommand::OpenUrl(open) if open.url == HelpLinks::DOCS_URL)
                })
                .count()
        })
        .sum()
}

#[test]
fn an_app_menu_choice_is_done_once_in_a_seen_and_in_a_hidden_window() {
    let (mut harness, bars) = open_with_icon("choice-once.json");
    bars.choose_in_menu_bar(MenuAction::Documentation);
    assert_eq!(docs_opened(&mut harness, 4), 1);
    close_asked(&mut harness);
    bars.choose_in_menu_bar(MenuAction::Documentation);
    assert_eq!(docs_opened(&mut harness, 4), 1);
    assert!(harness.state().is_hidden());
}

#[test]
fn a_hidden_start_gets_its_app_menu_from_the_frames_it_asks_for_itself() {
    let bars = Bars::default();
    let tray = bars.tray();
    let mut harness = built("hidden-start.json", |app| {
        app.with_tray(tray).start_hidden()
    });
    for _ in 0..5 {
        let asked = harness.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        if !asked.is_zero() {
            break;
        }
        harness.step();
    }
    assert!(harness.state().is_hidden());
    assert_eq!(bars.app_menus.lock().unwrap().len(), 1);
}
