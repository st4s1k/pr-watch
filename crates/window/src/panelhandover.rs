use crate::panelstate::{PanelGo, PanelState};
use crate::panelview::PanelView;
use eframe::egui::{self, Key, Ui, ViewportCommand, ViewportId};
use prw_ui::theme;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Default)]
pub struct PanelSaid {
    pub go: Option<PanelGo>,
    pub close: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handed {
    Same,
    Changed,
    Opened,
}

pub struct PanelHandover {
    shown: Option<PanelState>,
    checking: bool,
    height: f32,
    seen_focus: bool,
    status_pressing: Arc<AtomicBool>,
    said: PanelSaid,
}

impl Default for PanelHandover {
    fn default() -> Self {
        PanelHandover {
            shown: None,
            checking: false,
            height: theme::PANEL_WIDTH,
            seen_focus: false,
            status_pressing: Arc::new(AtomicBool::new(false)),
            said: PanelSaid::default(),
        }
    }
}

impl PanelHandover {
    pub fn set_status_pressing(&mut self, status_pressing: Arc<AtomicBool>) {
        self.status_pressing = status_pressing;
    }
    pub fn hand(&mut self, state: &PanelState, checking: bool) -> Handed {
        if !state.open {
            self.shown = None;
            return Handed::Same;
        }
        let handed = match &self.shown {
            None => Handed::Opened,
            Some(shown) if shown.shows_same(state) && self.checking == checking => {
                return Handed::Same;
            }
            Some(_) => Handed::Changed,
        };
        if handed == Handed::Opened {
            self.seen_focus = false;
            self.said = PanelSaid::default();
        }
        self.shown = Some(state.shown_copy());
        self.checking = checking;
        handed
    }

    pub fn dismiss_outside(&mut self) {
        if self.shown.is_some() {
            self.said.close = true;
        }
    }

    pub fn take(&mut self) -> PanelSaid {
        std::mem::take(&mut self.said)
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let Some(state) = &self.shown else {
            return;
        };
        if let Some(go) = PanelView::show(ui, state, self.checking) {
            self.said.go = Some(go);
        }
        let (focused, escape, asked) = ui.input(|i| {
            (
                i.viewport().focused,
                i.key_pressed(Key::Escape),
                i.viewport().close_requested(),
            )
        });
        match focused {
            Some(true) => self.seen_focus = true,
            Some(false) if self.seen_focus => {
                self.seen_focus = false;
                if !self.status_pressing.load(Ordering::Acquire) {
                    self.said.close = true;
                }
            }
            _ => {}
        }
        self.said.close |= escape || asked;
        let wanted = ui.min_rect().height();
        if (wanted - self.height).abs() > 0.5 {
            self.height = wanted;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
                    theme::PANEL_WIDTH,
                    wanted,
                )));
        }
        if self.said.close || self.said.go.is_some() {
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
    }
}
