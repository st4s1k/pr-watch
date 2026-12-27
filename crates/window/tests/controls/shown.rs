use super::scene::{Nth, Surface, Target};
use crate::common::fixed::Fixed;
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::panelstate::{Outside, PanelState};
use prw_window::panelview::PanelView;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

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

const WAITS: usize = 100;

pub struct VisibleControl {
    pub label: String,
    pub role: egui::Role,
    pub toggled: Option<bool>,
    pub disabled: bool,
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
    pub fn of(surface: Surface, name: &str, prw: Fixed) -> Shown {
        match surface {
            Surface::Pane(pane) => Self::window(pane, name, prw),
            Surface::Panel => Self::panel(prw),
        }
    }

    fn window(pane: Pane, name: &str, prw: Fixed) -> Shown {
        Self::window_with(pane, name, Box::new(prw))
    }

    pub fn window_with(pane: Pane, name: &str, prw: Box<dyn prw_window::prw::Prw>) -> Shown {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("controls");
        std::fs::create_dir_all(&dir).unwrap();
        let name: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let walker = std::thread::current()
            .name()
            .filter(|thread| thread.starts_with("walk"))
            .map(|thread| format!("-{thread}"))
            .unwrap_or_default();
        let layout = dir.join(format!("{name}{walker}.json"));
        let _ = std::fs::remove_file(&layout);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(1400.0, 900.0))
                .build_eframe(|_cc| App::new(layout, prw));
        harness.run_steps(3);
        harness.state_mut().focus_pane(pane);
        harness.run_steps(8);
        Shown::Window(Box::new(harness))
    }

    fn panel(prw: Fixed) -> Shown {
        let state = Rc::new(RefCell::new(PanelState::default()));
        state.borrow_mut().poll(&prw, 0.0);
        state.borrow_mut().poll(&prw, 0.0);
        let shared = Rc::clone(&state);
        let calls = Arc::clone(&prw.calls);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(300.0, 760.0))
                .build_ui(move |ui| {
                    let go = PanelView::show(ui, &shared.borrow(), false);
                    if let Some(go) = go {
                        let outside = shared.borrow_mut().go(go, &prw);
                        if let Some(words) = outside.as_ref().and_then(Self::said) {
                            calls.lock().unwrap().push(words);
                        }
                    }
                });
        harness.run();
        Shown::Panel(Box::new(harness))
    }

    fn said(outside: &Outside) -> Option<String> {
        match outside {
            Outside::Pane(pane) => Some(format!("the window shows {}", pane.title())),
            Outside::Settings(_) => Some("the window shows Settings".into()),
            Outside::Uninstall => Some("the window shows Uninstall PR Watch?".into()),
            Outside::Quit => Some("PR Watch quits".into()),
            Outside::Update => Some("the window shows Update available".into()),
            Outside::CheckNow | Outside::Url(_) => None,
        }
    }

    pub fn run_steps(&mut self, steps: usize) {
        match self {
            Shown::Window(harness) => harness.run_steps(steps),
            Shown::Panel(harness) => harness.run_steps(steps),
        }
    }

    pub fn bring(&mut self, target: Target) {
        if let Shown::Window(harness) = self {
            for _ in 0..WAITS {
                if find_in!(harness, target).0 > 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
                harness.run_steps(1);
            }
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

    pub fn click_opening(&mut self, target: Target) -> Result<Vec<String>, Missed> {
        self.click(target)?;
        let urls = match self {
            Shown::Window(harness) => {
                harness.step();
                harness
                    .output()
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|cmd| match cmd {
                        egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                        _ => None,
                    })
                    .collect()
            }
            Shown::Panel(harness) => {
                harness.step();
                harness
                    .output()
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|cmd| match cmd {
                        egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                        _ => None,
                    })
                    .collect()
            }
        };
        Ok(urls)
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

    pub fn has_busy(&self, words: &str) -> bool {
        let has = |harness: &Harness<'_, App>| {
            harness
                .query_all_by_label_contains(words)
                .any(|node| node.accesskit_node().is_busy())
                || harness.root().children_recursive().any(|node| {
                    let info = node.accesskit_node();
                    info.is_busy()
                        && info
                            .value()
                            .is_some_and(|value| value == words || value.contains(words))
                })
        };
        let panel_has = |harness: &Harness<'_>| {
            harness
                .query_all_by_label_contains(words)
                .any(|node| node.accesskit_node().is_busy())
                || harness.root().children_recursive().any(|node| {
                    let info = node.accesskit_node();
                    info.is_busy()
                        && info
                            .value()
                            .is_some_and(|value| value == words || value.contains(words))
                })
        };
        match self {
            Shown::Window(harness) => has(harness),
            Shown::Panel(harness) => panel_has(harness),
        }
    }

    pub fn toggled(&self, target: Target) -> Option<bool> {
        let node = match self {
            Shown::Window(harness) => find_in!(harness, target).1,
            Shown::Panel(harness) => find_in!(harness, target).1,
        }?;
        node.accesskit_node()
            .toggled()
            .map(|t| t == egui::accesskit::Toggled::True)
    }

    pub fn is_covered(&self, target: Target) -> bool {
        let (ctx, node) = match self {
            Shown::Window(harness) => (&harness.ctx, find_in!(harness, target).1),
            Shown::Panel(harness) => (&harness.ctx, find_in!(harness, target).1),
        };
        let Some(node) = node else {
            return false;
        };
        let (id, _) = node.accesskit_node().locate();
        let own = ctx.viewport(|viewport| {
            let mut layers = viewport.prev_pass.widgets.layers();
            layers
                .find(|(_, widgets)| widgets.iter().any(|one| one.id.accesskit_id() == id))
                .map(|(layer, _)| *layer)
        });
        ctx.layer_id_at(node.rect().center()) != own
    }

    pub fn is_busy(&self, target: Target) -> bool {
        let node = match self {
            Shown::Window(harness) => find_in!(harness, target).1,
            Shown::Panel(harness) => find_in!(harness, target).1,
        };
        node.is_some_and(|node| node.accesskit_node().is_busy())
    }

    pub fn focus_pane(&mut self, pane: Pane) {
        if let Shown::Window(harness) = self {
            harness.state_mut().focus_pane(pane);
            harness.run_steps(3);
        }
    }

    pub fn visible_controls(&self) -> Vec<VisibleControl> {
        let collect = |root: egui_kittest::Node<'_>| {
            root.children_recursive()
                .filter_map(|node| {
                    let info = node.accesskit_node();
                    let label = info.label()?;
                    if label.is_empty() {
                        return None;
                    }
                    let toggled = info.toggled().map(|t| t == egui::accesskit::Toggled::True);
                    Some(VisibleControl {
                        label,
                        role: info.role(),
                        toggled,
                        disabled: info.is_disabled(),
                    })
                })
                .collect()
        };
        match self {
            Shown::Window(harness) => collect(harness.root()),
            Shown::Panel(harness) => collect(harness.root()),
        }
    }

    pub fn has_text_contains(&self, text: &str) -> bool {
        let has = |root: egui_kittest::Node<'_>| {
            root.children_recursive().any(|node| {
                let info = node.accesskit_node();
                info.label().is_some_and(|label| label.contains(text))
                    || info.value().is_some_and(|value| value.contains(text))
            })
        };
        match self {
            Shown::Window(harness) => has(harness.root()),
            Shown::Panel(harness) => has(harness.root()),
        }
    }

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
