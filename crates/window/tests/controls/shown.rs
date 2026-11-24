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

macro_rules! find_in {
    ($harness:expr, $target:expr) => {{
        let target: Target = $target;
        let found: Vec<_> = match target.role {
            Some(role) => $harness
                .query_all_by_role_and_label(role, target.label)
                .collect(),
            None => $harness.query_all_by_label(target.label).collect(),
        };
        let count = found.len();
        let node = match target.nth {
            Nth::First => found.into_iter().next(),
            Nth::Last => found.into_iter().last(),
            Nth::At(at) => found.into_iter().nth(at),
        };
        (count, node)
    }};
}

pub enum Missed {
    Absent(usize),
    Locked,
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

    pub fn bring(&mut self, target: Target) {
        if let Shown::Window(harness) = self {
            if let (_, Some(node)) = find_in!(harness, target) {
                node.scroll_to_me();
            }
            harness.run_steps(3);
        }
    }

    pub fn click(&mut self, target: Target) -> Result<(), Missed> {
        let (found, locked) = match self {
            Shown::Window(harness) => Self::press_in(find_in!(harness, target)),
            Shown::Panel(harness) => Self::press_in(find_in!(harness, target)),
        };
        match locked {
            None => Err(Missed::Absent(found)),
            Some(true) => Err(Missed::Locked),
            Some(false) => Ok(()),
        }
    }

    fn press_in(found: (usize, Option<egui_kittest::Node<'_>>)) -> (usize, Option<bool>) {
        let (count, node) = found;
        let locked = node.map(|node| {
            let locked = node.accesskit_node().is_disabled();
            if !locked {
                node.click();
            }
            locked
        });
        (count, locked)
    }

    pub fn locked(&self, target: Target) -> Option<bool> {
        let node = match self {
            Shown::Window(harness) => find_in!(harness, target).1,
            Shown::Panel(harness) => find_in!(harness, target).1,
        };
        node.map(|node| node.accesskit_node().is_disabled())
    }

    pub fn hold_time(&mut self) {
        match self {
            Shown::Window(harness) => {
                let now = harness.ctx.input(|i| i.time);
                harness.input_mut().time = Some(now);
            }
            Shown::Panel(harness) => {
                let now = harness.ctx.input(|i| i.time);
                harness.input_mut().time = Some(now);
            }
        }
    }

    pub fn type_text(&mut self, target: Target, words: &str) -> Result<(), Missed> {
        self.bring(target);
        self.click(target)?;
        self.run_steps(2);
        let typed = match self {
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
        };
        if typed {
            Ok(())
        } else {
            Err(Missed::Absent(0))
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
