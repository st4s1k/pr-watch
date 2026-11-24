// The window as a menu-bar app (part 35b): closing the main window hides it and the app goes on, with its icon and its panel;
// the panel's Open PR Watch and a click on the Dock icon show it again; Quit ends it. Drawn headless by egui_kittest, which
// never opens a window: the harness reads the commands the app sends to its window.
#[path = "common/panelled.rs"]
mod panelled;

use eframe::egui::{self, Context, RawInput, ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::Harness;
use panelled::Panelled;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::panelstate::Outside;
use prw_window::presence::{Knock, Presence};
use prw_window::window::Window;
use std::path::PathBuf;

const WORLD: &str = include_str!("worlds/panel.json");

fn open(name: &str) -> Harness<'static, App> {
    let (prw, _) = Panelled::new(&[WORLD]);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("menubar")
        .join(name);
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

/// What the app told its window in the last frame.
fn told(harness: &Harness<'static, App>) -> Vec<ViewportCommand> {
    harness.output().viewport_output[&ViewportId::ROOT]
        .commands
        .clone()
}

/// The close button (or Cmd+W) pressed: the window says it was asked to close.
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
    // a pass that ran `ui` at `time`: the app's `logic` first, then its `ui`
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
    // a wake that ran no pass: only the app's `logic`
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
    knocks.send(Knock::Quit).unwrap();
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
