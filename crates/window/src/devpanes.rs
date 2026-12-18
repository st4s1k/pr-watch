use crate::chatstate::ChatUse;
use crate::chattabs::ChatTabs;
use crate::panel::PanelCliSource;
use crate::prw::Prw;
use eframe::egui::{self, RichText, Ui};
use prw_dev::panes::DevCard;
use prw_dev::tray::menu::{Press as DevPress, Shown as DevShown};
use prw_dev::Board;
use prw_ui::theme;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const REVIVE_EVERY: f64 = 60.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Live {
    Off,
    Ready,
    Connected,
}

struct Connected {
    tools: PathBuf,
    board: Board,
}

pub struct DevPanes {
    board: Option<Board>,
    connecting: Option<Receiver<Option<Connected>>>,
    tools: Option<PathBuf>,
    live: Live,
    last_revive: Option<f64>,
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
            connecting: None,
            tools: None,
            live: Live::Off,
            last_revive: None,
            settle_busy_at: None,
            settle_restart: false,
        }
    }

    pub fn enable_live(&mut self) {
        if self.live == Live::Off {
            self.live = Live::Ready;
        }
    }

    pub fn set_board(&mut self, board: Board) {
        self.board = Some(board);
        self.connecting = None;
        self.live = Live::Off;
    }

    pub fn is_live(&self) -> bool {
        self.live != Live::Off
    }

    pub fn has_revived(&self) -> bool {
        self.last_revive.is_some()
    }

    pub fn wants_quit(&self) -> bool {
        self.board.as_ref().is_some_and(|b| b.restart.closed)
    }

    pub fn show_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(board) = &mut self.board {
            prw_dev::confirm::show_ctx(ctx, board);
        }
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

    pub fn take_discuss(&mut self) -> Option<prw_dev::discuss::Discuss> {
        self.board.as_mut().and_then(Board::take_discuss)
    }

    pub fn tray(&self) -> Option<DevShown> {
        let board = self.board.as_ref()?;
        (!board.read.is_null()).then(|| DevShown::of(&board.read))
    }

    pub fn builds_source(&self) -> Option<PanelCliSource> {
        let board = self.board.as_ref()?;
        if board.read.is_null() {
            return None;
        }
        let settings = prw_dev::read::settings(&board.read);
        Some(PanelCliSource {
            label: prw_dev::sources::Sources::builds_label(&settings),
            hover: prw_dev::sources::Sources::builds_hover(&settings),
        })
    }

    pub fn claude_usage_line(&self, read_on: bool) -> Option<crate::usageline::UsageLine> {
        if !read_on {
            return None;
        }
        let board = self.board.as_ref()?;
        if board.read.is_null() {
            return None;
        }
        let settings = prw_dev::read::settings(&board.read);
        if settings.on.none()
            || prw_dev::sources::Sources::in_use(&settings)
                != prw_dev::reader::sources::Step::Subscription
        {
            return None;
        }
        let usage = prw_dev::read::usage(&board.read);
        crate::usageline::UsageLine::from_usage(&usage)
    }

    pub fn tray_choose(&mut self, ctx: &egui::Context, press: DevPress) {
        if let Some(board) = &mut self.board {
            board.tray_press(ctx, press);
        }
    }

    pub fn check_settle(
        &mut self,
        tools: &Path,
        tabs: &mut ChatTabs,
        prw: &dyn Prw,
        now_secs: i64,
    ) {
        let now = UNIX_EPOCH + Duration::from_secs(u64::try_from(now_secs).unwrap_or(0));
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
        if let Some(rx) = self.connecting.take() {
            match rx.try_recv() {
                Ok(Some(connected)) => {
                    self.tools = Some(connected.tools);
                    if self.board.is_none() {
                        self.board = Some(connected.board);
                    }
                    ctx.request_repaint();
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {}
                Err(TryRecvError::Empty) => self.connecting = Some(rx),
            }
        }
        if self.live == Live::Ready {
            self.live = Live::Connected;
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let bg_ctx = ctx.clone();
            std::thread::spawn(move || {
                let connected = Self::tools_dir().map(|tools| {
                    let boot_tools = tools.clone();
                    std::thread::spawn(move || {
                        let _ = prw_dev::control::World::main(
                            &boot_tools,
                            &["boot".into()],
                            prw_dev::cmds::files::Who::Claude,
                        );
                    });
                    let board = Board::connect_live(&tools, &bg_ctx);
                    Connected { tools, board }
                });
                let _ = tx.send(connected);
                bg_ctx.request_repaint();
            });
            self.connecting = Some(rx);
        }
        if self.live != Live::Off {
            if let Some(tools) = &self.tools {
                let now = ctx.input(|i| i.time);
                if self.last_revive.is_none_or(|at| now - at >= REVIVE_EVERY) {
                    self.last_revive = Some(now);
                    let tools = tools.clone();
                    std::thread::spawn(move || {
                        let _ = prw_dev::control::World::press(
                            &tools,
                            &["revive-watchdog".into()],
                            prw_dev::cmds::files::Who::Claude,
                        );
                    });
                }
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

    pub fn has_board_read(&self) -> bool {
        self.board.as_ref().is_some_and(|b| !b.read.is_null())
    }

    pub fn status_summary(&self) -> Option<(usize, prw_ui::theme::Tone)> {
        let board = self.board.as_ref().filter(|b| !b.read.is_null())?;
        Some(prw_dev::summary(board))
    }

    pub fn draw_status_rows(&self, ui: &mut Ui) {
        if let Some(board) = &self.board {
            prw_dev::status::draw_rows(ui, board);
        }
    }

    pub fn done_width(&self, ui: &Ui) -> f32 {
        self.board
            .as_ref()
            .filter(|b| !b.read.is_null())
            .map_or(0.0, |board| prw_dev::donebutton::width(ui, board))
    }

    pub fn draw_done(&self, ui: &mut Ui) {
        if let Some(board) = &self.board {
            prw_dev::donebutton::show(ui, board);
        }
    }

    pub fn load_reading() -> prw_ui::loadreading::Reading {
        prw_dev::buildsdisk::BuildsDisk::reading()
    }
}
