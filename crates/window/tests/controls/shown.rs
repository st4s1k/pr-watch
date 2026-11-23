// What a scene draws: the window over a `prw`, or the menu-bar panel over one. Both are an egui_kittest harness, so a control is
// found by its accessible label and pressed the same way on each.
use crate::common::fixed::Fixed;
use crate::scene::{Nth, Surface, Target};
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::panelstate::{Outside, PanelState};
use prw_window::panelview::PanelView;
use prw_window::window::Window;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// Does `$act` (`scroll_to_me`, `click`) to the node of `$target` in `$harness`: how many nodes carry its label, and whether
/// there was one.
macro_rules! click_in {
    ($harness:expr, $target:expr, $act:ident) => {{
        let target: Target = $target;
        let found: Vec<_> = match target.role {
            Some(role) => $harness
                .query_all_by_role_and_label(role, target.label)
                .collect(),
            None => $harness.query_all_by_label(target.label).collect(),
        };
        let node = match target.nth {
            Nth::First => found.first(),
            Nth::Last => found.last(),
            Nth::At(at) => found.get(at),
        };
        match node {
            Some(node) => {
                node.$act();
                (found.len(), true)
            }
            None => (found.len(), false),
        }
    }};
}

pub enum Shown {
    Window(Box<Harness<'static, App>>),
    Panel(Box<Harness<'static>>),
}

impl Shown {
    /// The surface `surface` names, over `prw`; `name` makes the window's layout file its own.
    pub fn of(surface: Surface, name: &str, prw: Fixed) -> Shown {
        match surface {
            Surface::Pane(pane) => Self::window(pane, name, prw),
            Surface::Panel => Self::panel(prw),
        }
    }

    fn window(pane: Pane, name: &str, prw: Fixed) -> Shown {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("controls");
        std::fs::create_dir_all(&dir).unwrap();
        let name: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let layout = dir.join(format!("{name}.json"));
        let _ = std::fs::remove_file(&layout);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1400.0, 900.0))
            .with_context_setup(Window::setup)
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
        harness.run_steps(3);
        if !matches!(pane, Pane::List | Pane::Detail) {
            harness.state_mut().close_pane(Pane::List);
            harness.state_mut().close_pane(Pane::Detail);
        }
        harness.state_mut().focus_pane(pane);
        harness.run_steps(8);
        Shown::Window(Box::new(harness))
    }

    /// The panel as the menu-bar icon opens it, over the answer `prw` gives it.
    fn panel(prw: Fixed) -> Shown {
        let state = Rc::new(RefCell::new(PanelState::default()));
        state.borrow_mut().poll(&prw, 0.0);
        state.borrow_mut().poll(&prw, 0.0);
        let shared = state.clone();
        let calls = prw.calls.clone();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(300.0, 760.0))
            .with_context_setup(Window::setup)
            .build_ui(move |ui| {
                let go = PanelView::show(ui, &shared.borrow(), false);
                if let Some(go) = go {
                    let outside = shared.borrow_mut().go(go, &prw);
                    // what the panel asks the window to do is no request of `prw`, but it is what the press did
                    if let Some(words) = outside.as_ref().and_then(Self::said) {
                        calls.lock().unwrap().push(words);
                    }
                }
            });
        harness.run();
        Shown::Panel(Box::new(harness))
    }

    /// The words a press of the panel that is for the window to do goes by in the controls list: "the window shows Logs".
    fn said(outside: &Outside) -> Option<String> {
        match outside {
            Outside::Pane(pane) => Some(format!("the window shows {}", pane.title())),
            Outside::Quit => Some("PR Watch quits".into()),
            Outside::Update => Some("the window shows Update available".into()),
            Outside::CheckNow | Outside::Url(_) => None,
        }
    }

    pub fn run_steps(&mut self, steps: usize) {
        match self {
            Shown::Window(harness) => harness.run_steps(steps),
            Shown::Panel(harness) => harness.run_steps(steps),
        };
    }

    /// The node `target` names, pressed; the number of nodes with its label when there is none.
    pub fn click(&mut self, target: Target) -> Result<(), usize> {
        // a long section is scrolled to its control first, as a person's hand would
        match self {
            Shown::Window(harness) => {
                click_in!(harness, target, scroll_to_me);
                harness.run_steps(3);
            }
            Shown::Panel(_) => {}
        }
        let (found, clicked) = match self {
            Shown::Window(harness) => click_in!(harness, target, click),
            Shown::Panel(harness) => click_in!(harness, target, click),
        };
        if clicked {
            Ok(())
        } else {
            Err(found)
        }
    }

    /// Types `words` into the first node of `target`'s label; false when there is none.
    pub fn type_text(&mut self, target: Target, words: &str) -> bool {
        // the field takes the focus first, as a click in it does
        if self.click(target).is_err() {
            return false;
        }
        self.run_steps(2);
        match self {
            Shown::Window(harness) => harness
                .query_all_by_label(target.label)
                .next()
                .map(|node| node.type_text(words))
                .is_some(),
            Shown::Panel(harness) => harness
                .query_all_by_label(target.label)
                .next()
                .map(|node| node.type_text(words))
                .is_some(),
        }
    }

    /// The pointer rests on the node labelled `label`.
    pub fn hover(&mut self, label: &str) {
        match self {
            Shown::Window(harness) => harness.get_by_label(label).hover(),
            Shown::Panel(harness) => harness.get_by_label(label).hover(),
        }
    }

    pub fn has(&self, label: &str) -> bool {
        match self {
            Shown::Window(harness) => harness.query_all_by_label(label).next().is_some(),
            Shown::Panel(harness) => harness.query_all_by_label(label).next().is_some(),
        }
    }

    /// The labels the surface offers now (the last ones), to say what a missing control could be.
    pub fn labels(&self) -> String {
        let labels = |root: egui_kittest::Node<'_>| -> Vec<String> {
            root.children_recursive()
                .filter_map(|node| node.accesskit_node().label())
                .filter(|label| !label.is_empty())
                .collect()
        };
        let mut all = match self {
            Shown::Window(harness) => labels(harness.root()),
            Shown::Panel(harness) => labels(harness.root()),
        };
        all.dedup();
        let from = all.len().saturating_sub(70);
        all[from..].join(" | ")
    }
}
