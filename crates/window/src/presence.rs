// Whether the main window shows: PR Watch is a menu-bar app, so closing the window hides it and the app goes on (the icon, its
// panel and the watcher stay), as the Swift app did. The panel's Open PR Watch and a click on the Dock icon show it again, and
// Quit ends the app: its close is the one that is let through. A hidden window runs no pass of its own, so while it is hidden
// each wake of the app (the icon's click, the panel's read, a click on the Dock icon) asks `eframe` for one pass of `ui`.
use eframe::egui::{Context, ViewportCommand, ViewportId};
use std::sync::mpsc::{channel, Receiver, Sender};

/// What the main window is doing: shown, hidden by its close, or on its way out.
pub struct Presence {
    hidden: bool,
    quitting: bool,
    dock: Receiver<()>,
    sender: Sender<()>,
    /// The egui time of the last pass that ran `ui`: a wake at that same time has run no `ui` yet.
    painted_at: Option<f64>,
}

impl Default for Presence {
    fn default() -> Self {
        let (sender, dock) = channel();
        Presence {
            hidden: false,
            quitting: false,
            dock,
            sender,
            painted_at: None,
        }
    }
}

impl Presence {
    /// A command to the main window, whichever window is being drawn (the panel's draws inside the same pass).
    fn tell(ctx: &Context, command: ViewportCommand) {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, command);
    }

    /// Where a click on the Dock icon is sent.
    pub fn dock_clicks(&self) -> Sender<()> {
        self.sender.clone()
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// The window goes out of sight and the app goes on.
    pub fn hide(&mut self, ctx: &Context) {
        Self::tell(ctx, ViewportCommand::Visible(false));
        self.hidden = true;
    }

    /// Takes this frame's close request and Dock clicks: a close hides the window (unless Quit asked for it), a Dock click
    /// shows it.
    pub fn frame(&mut self, ctx: &Context) {
        self.painted_at = Some(ctx.input(|i| i.time));
        let asked = ctx.input(|i| i.viewport().close_requested());
        if asked && !self.quitting {
            Self::tell(ctx, ViewportCommand::CancelClose);
            self.hide(ctx);
        }
        if self.dock.try_iter().count() > 0 {
            self.show(ctx);
        }
    }

    /// Brings the window forward, from out of sight too.
    pub fn show(&mut self, ctx: &Context) {
        if self.hidden {
            Self::tell(ctx, ViewportCommand::Visible(true));
            self.hidden = false;
        }
        Self::tell(ctx, ViewportCommand::Focus);
    }

    /// Quit: the window closes, and its close is let through.
    pub fn quit(&mut self, ctx: &Context) {
        self.quitting = true;
        Self::tell(ctx, ViewportCommand::Close);
    }

    /// Called by `eframe` at each wake of the app. A hidden window has run no `ui` for it (its time is the last pass's), so one
    /// pass of `ui` is asked for: the icon and the panel live there. A Dock click and a Quit that wait are served the same way.
    pub fn keep_running(&mut self, ctx: &Context) {
        if (self.hidden || self.quitting)
            && self.painted_at.is_none_or(|at| at == ctx.input(|i| i.time))
        {
            Self::tell(ctx, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
    }
}
