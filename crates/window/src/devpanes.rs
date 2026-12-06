use crate::chatstate::ChatUse;
use crate::chattabs::ChatTabs;
use crate::prw::Prw;
use eframe::egui::{self, RichText, Ui};
use prw_dev::panes::DevCard;
use prw_dev::Board;
use prw_ui::theme;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct DevPanes {
    board: Option<Board>,
    live_enabled: bool,
    connected: bool,
    settle_busy_at: Option<SystemTime>,
    settle_restart: bool,
}

impl Default for DevPanes {
    fn default() -> Self {
        Self::new()
    }
}

impl DevPanes {
    pub fn new() -> Self {
        DevPanes {
            board: None,
            live_enabled: false,
            connected: false,
            settle_busy_at: None,
            settle_restart: false,
        }
    }

    pub fn enable_live(&mut self) {
        self.live_enabled = true;
    }

    pub fn set_board(&mut self, board: Board) {
        self.board = Some(board);
        self.connected = true;
    }

    pub fn tools_dir() -> Option<PathBuf> {
        prw_dev::cmds::tools_folder()
    }

    pub fn board(&self) -> Option<&Board> {
        self.board.as_ref()
    }

    pub fn board_mut(&mut self) -> Option<&mut Board> {
        self.board.as_mut()
    }

    pub fn check_settle(
        &mut self,
        tools: &Path,
        tabs: &mut ChatTabs,
        prw: &dyn Prw,
        now: SystemTime,
    ) {
        let Some(state) = tabs
            .tabs
            .iter_mut()
            .find(|tab| tab.using.as_ref().is_some_and(ChatUse::is_dev_chat))
        else {
            self.settle_busy_at = None;
            self.settle_restart = false;
            return;
        };
        if self.settle_restart && !state.is_clearing() {
            self.settle_restart = false;
            state.start_again(prw);
            return;
        }
        if state.thread.as_ref().is_some_and(|thread| thread.busy) {
            self.settle_busy_at.get_or_insert(now);
            return;
        }
        let Some(busy_at) = self.settle_busy_at.take() else {
            return;
        };
        if prw_dev::settle::fresh_flag(tools, busy_at, now) {
            state.clear(prw);
            self.settle_restart = true;
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.live_enabled && !self.connected && self.board.is_none() {
            self.connected = true;
            if let Some(tools) = Self::tools_dir() {
                self.board = Some(Board::connect_live(tools, ctx));
            }
        }
        if let Some(board) = &mut self.board {
            board.tick(ctx);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, card: DevCard) {
        if let Some(board) = &mut self.board {
            card.draw(ui, board);
        } else {
            let t = theme::tokens(ui.ctx());
            egui::Frame::new()
                .inner_margin(theme::PANE_TEXT_PAD)
                .show(ui, |ui| {
                    ui.label(RichText::new("Dev tools folder not found.").color(t.muted));
                });
        }
    }
}
