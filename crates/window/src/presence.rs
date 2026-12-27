use eframe::egui::{Context, ViewportCommand, ViewportId};
use prw_types::leave::{Leave, LoginReply};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

const SETTLING: u8 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Knock {
    Reopen,
    CmdQ,
    Quit,
    Uninstall(Option<LoginReply>),
    Restart,
}

impl From<Leave> for Knock {
    fn from(leave: Leave) -> Knock {
        match leave {
            Leave::Quit => Knock::Quit,
            Leave::Uninstall(reply) => Knock::Uninstall(reply),
            Leave::Restart => Knock::Restart,
        }
    }
}

pub struct Presence {
    hidden: bool,
    quitting: bool,
    dock: Receiver<Knock>,
    sender: SyncSender<Knock>,
    painted_at: Option<f64>,
    settling: u8,
    ends_on_close: bool,
}

impl Default for Presence {
    fn default() -> Self {
        let (sender, dock) = sync_channel(64);
        Presence {
            hidden: false,
            quitting: false,
            dock,
            sender,
            painted_at: None,
            settling: 0,
            ends_on_close: false,
        }
    }
}

impl Presence {
    pub fn start_hidden(&mut self) {
        self.hidden = true;
        self.settling = SETTLING;
    }

    fn tell(ctx: &Context, command: ViewportCommand) {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, command);
    }

    pub fn knocks(&self) -> SyncSender<Knock> {
        self.sender.clone()
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn close_ends_the_app(&mut self) {
        self.ends_on_close = true;
    }

    pub fn hide_on_close(&mut self) {
        self.ends_on_close = false;
    }

    pub fn hide(&mut self, ctx: &Context) {
        Self::tell(ctx, ViewportCommand::Visible(false));
        self.hidden = true;
    }

    pub fn frame(&mut self, ctx: &Context) -> bool {
        self.painted_at = Some(ctx.input(|i| i.time));
        if self.settling > 0 {
            self.settling -= 1;
            Self::tell(ctx, ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        let asked = ctx.input(|i| i.viewport().close_requested());
        if asked && !self.quitting {
            if self.ends_on_close {
                return true;
            }
            Self::tell(ctx, ViewportCommand::CancelClose);
            self.hide(ctx);
        }
        false
    }

    pub fn knocked(&mut self, ctx: &Context) -> Option<Knock> {
        let knocks: Vec<Knock> = self.dock.try_iter().collect();
        if knocks.contains(&Knock::Reopen) {
            self.show(ctx);
        }
        if let Some(uninstall) = knocks
            .iter()
            .find(|knock| matches!(knock, Knock::Uninstall(_)))
        {
            return Some(uninstall.clone());
        }
        if knocks.contains(&Knock::Quit) {
            return Some(Knock::Quit);
        }
        knocks.into_iter().find(|knock| *knock != Knock::Reopen)
    }

    pub fn show(&mut self, ctx: &Context) {
        self.settling = 0;
        if self.hidden {
            Self::tell(ctx, ViewportCommand::Visible(true));
            self.hidden = false;
        }
        Self::tell(ctx, ViewportCommand::Minimized(false));
        Self::tell(ctx, ViewportCommand::Focus);
    }

    pub fn quit(&mut self, ctx: &Context) {
        self.quitting = true;
        Self::tell(ctx, ViewportCommand::Close);
    }

    pub fn keep_running(&mut self, ctx: &Context) {
        if (self.hidden || self.quitting)
            && self
                .painted_at
                .is_none_or(|at| (at - ctx.input(|i| i.time)).abs() < f64::EPSILON)
        {
            Self::tell(ctx, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
    }
}
