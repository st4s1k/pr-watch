use crate::panelled;

use eframe::egui::{
    self, ViewportBuilder, ViewportCommand, ViewportEvent, ViewportId, ViewportOutput,
};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use panelled::Panelled;
use prw_window::app::App;
use prw_window::appmenu::AppMenu;
use prw_window::panel::PanelPress;
use prw_window::panelstate::{PanelGo, PanelState};
use prw_window::tray::{Bar, Click, Item, Listen, Tray};
use prw_window::traymenu::Entry;
use std::path::PathBuf;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/panel.json");

fn panel_id() -> ViewportId {
    ViewportId::from_hash_of("prw menu-bar panel")
}

#[derive(Clone, Default)]
struct Clicks(Arc<Mutex<Option<SyncSender<Click>>>>);

struct FakeBar(Clicks);
struct FakeItem;

impl Bar for FakeBar {
    fn item(&self, _autosave_name: &str, listen: Listen) -> Option<Box<dyn Item>> {
        *self.0 .0.lock().unwrap() = Some(listen.clicks);
        Some(Box::new(FakeItem))
    }
}

impl Item for FakeItem {
    fn set_icon(&self, _rgba: Vec<u8>, _side: u32, _template: bool) {}
    fn set_title(&self, _title: &str) {}
    fn set_tooltip(&self, _tip: &str) {}
    fn set_menu(&self, _entries: &[Entry]) {}
    fn set_app_menu(&self, _menu: &AppMenu) {}
}

struct Running {
    harness: Harness<'static, App>,
    clicks: Clicks,
}

impl Running {
    fn new(name: &str) -> Running {
        let (prw, _) = Panelled::new(&[WORLD]);
        let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("panelkept")
            .join(name);
        std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
        let _ = std::fs::remove_file(&layout);
        let clicks = Clicks::default();
        let tray = Tray::new(Box::new(FakeBar(clicks.clone())));
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(1400.0, 900.0))
                .build_eframe(move |_cc| App::new(layout, Box::new(prw)).with_tray(tray));
        harness.ctx.set_embed_viewports(false);
        for _ in 0..20 {
            if harness.state().state.panel.answer.is_some() {
                break;
            }
            harness.step();
        }
        harness.step();
        Running { harness, clicks }
    }

    fn click(&mut self) {
        let sender = self.clicks.0.lock().unwrap().clone();
        sender
            .expect("the icon was made")
            .send(Click {
                x: 800.0,
                y: 0.0,
                width: 24.0,
                height: 24.0,
                display: None,
            })
            .unwrap();
        self.harness.step();
    }

    fn wait_past_reopen(&mut self) {
        self.harness.run_steps(30);
    }

    fn declared(&self) -> Option<&ViewportOutput> {
        self.harness.output().viewport_output.get(&panel_id())
    }

    fn builder(&self) -> ViewportBuilder {
        self.declared()
            .expect("the panel's window is declared in this pass")
            .builder
            .clone()
    }

    fn told(&self) -> Vec<ViewportCommand> {
        self.declared()
            .map(|panel| panel.commands.clone())
            .unwrap_or_default()
    }

    fn panel(&self) -> Harness<'static> {
        let draw = self
            .declared()
            .and_then(|panel| panel.viewport_ui_cb.clone())
            .expect("the panel's window draws in its own pass");
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(300.0, 760.0))
            .build_ui(move |ui| draw(ui))
    }

    fn open(&self) -> bool {
        self.harness.state().state.panel.open
    }
}

fn inner_sizes(panel: &Harness<'static>) -> usize {
    panel.output().viewport_output[&ViewportId::ROOT]
        .commands
        .iter()
        .filter(|command| matches!(command, ViewportCommand::InnerSize(_)))
        .count()
}

fn focused(panel: &mut Harness<'static>, focused: bool) {
    panel
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .focused = Some(focused);
    panel.step();
}

#[test]
fn a_closed_panel_keeps_its_window_hidden_in_every_pass() {
    let mut run = Running::new("closed.json");
    run.click();
    assert!(run.open());
    run.click();
    assert!(!run.open());
    run.harness.run_steps(3);
    assert_eq!(run.builder().visible, Some(false));
}

#[test]
fn the_window_is_made_hidden_before_the_first_click() {
    let run = Running::new("before.json");
    assert_eq!(run.builder().visible, Some(false));
}

#[test]
fn opening_again_shows_the_same_window_at_the_icon_and_focuses_it() {
    let mut run = Running::new("again.json");
    run.click();
    run.click();
    run.wait_past_reopen();
    run.click();
    assert!(run.open());
    assert_eq!(run.builder().visible, Some(true));
    let others: Vec<ViewportId> = run
        .harness
        .output()
        .viewport_output
        .keys()
        .copied()
        .filter(|id| *id != ViewportId::ROOT)
        .collect();
    assert_eq!(others, [panel_id()]);
    let told = run.told();
    assert!(told.contains(&ViewportCommand::Focus), "{told:?}");
    assert!(
        told.iter()
            .any(|command| matches!(command, ViewportCommand::OuterPosition(_))),
        "{told:?}"
    );
}

#[test]
fn a_closed_panel_draws_nothing_and_an_open_one_draws_its_content() {
    let mut run = Running::new("draws.json");
    run.click();
    let mut panel = run.panel();
    panel.run_steps(3);
    assert!(panel.query_by_label("Shut down").is_some());
    run.click();
    let mut closed = run.panel();
    closed.run_steps(5);
    assert!(closed.query_by_label("Shut down").is_none());
    assert_eq!(inner_sizes(&closed), 0);
}

#[test]
fn a_hidden_main_window_still_declares_the_panel_in_each_pass() {
    let mut run = Running::new("main-hidden.json");
    run.harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    run.harness.step();
    assert!(run.harness.state().is_hidden());
    run.harness.run_steps(3);
    assert_eq!(run.builder().visible, Some(false));
    run.click();
    assert_eq!(run.builder().visible, Some(true));
}

#[test]
fn a_press_in_the_panel_reaches_the_app() {
    let mut run = Running::new("press.json");
    run.click();
    let mut panel = run.panel();
    panel.run_steps(3);
    panel.get_by_label("queued, 2").click();
    panel.run_steps(2);
    run.harness.step();
    assert_eq!(run.harness.state().state.panel.pick, "queued");
}

#[test]
fn escape_in_the_panel_hides_it() {
    let mut run = Running::new("escape.json");
    run.click();
    let mut panel = run.panel();
    panel.run_steps(3);
    panel.key_press(egui::Key::Escape);
    panel.step();
    run.harness.step();
    assert!(!run.open());
    assert_eq!(run.builder().visible, Some(false));
}

#[test]
fn the_panel_hides_when_it_loses_the_focus_it_had() {
    let mut run = Running::new("focus.json");
    run.click();
    let mut panel = run.panel();
    focused(&mut panel, false);
    run.harness.step();
    assert!(run.open(), "no focus seen yet: the panel stays");
    focused(&mut panel, true);
    focused(&mut panel, false);
    run.harness.step();
    assert!(!run.open());
}

#[test]
fn the_panel_asks_for_its_height_once_per_change() {
    let mut run = Running::new("height.json");
    run.click();
    let mut panel = run.panel();
    panel.get_by_label("queued, 2").click();
    panel.step();
    run.harness.step();
    let mut asked = 0;
    for _ in 0..6 {
        panel.step();
        asked += inner_sizes(&panel);
    }
    assert_eq!(asked, 1);
}

fn note_seen(drop_press: bool) -> PanelState {
    let (mut prw, asked) = Panelled::new(&[WORLD]);
    prw.drop_press = drop_press;
    let mut state = PanelState::default();
    state.poll(&prw, 0.0);
    state.go(PanelGo::NoteSeen, &prw);
    state.poll(&prw, 0.1);
    let asked = asked.lock().unwrap();
    assert_eq!(asked.presses, [PanelPress::PauseNoteSeen]);
    assert_eq!(
        asked.panel_reads, 2,
        "the panel is read again after a press"
    );
    drop(asked);
    state
}

#[test]
fn a_panel_press_that_ends_without_an_answer_says_so() {
    assert_eq!(
        note_seen(true).failed.as_deref(),
        Some("The press ended without an answer")
    );
}

#[test]
fn a_panel_press_that_is_answered_says_nothing() {
    assert_eq!(note_seen(false).failed, None);
}
