use eframe::egui::{self, RichText, Ui};
use prw_dev::panes::DevCard;
use prw_dev::Board;
use prw_ui::theme;
use std::path::PathBuf;

pub struct DevPanes {
    board: Option<Board>,
    live_enabled: bool,
    connected: bool,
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
