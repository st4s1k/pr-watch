// Whether the main window shows: PR Watch is a menu-bar app, so closing the window hides it and the app goes on (the icon, its
// panel and the watcher stay), as the Swift app did. The panel's Open PR Watch and a click on the Dock icon show it again, and
// Quit ends the app: its close is the one that is let through. A hidden window runs no pass of its own, so while it is hidden
// each wake of the app (the icon's click, the panel's read, a click on the Dock icon) asks `eframe` for one pass of `ui`.
use eframe::egui::{Context, ViewportCommand, ViewportId};
use std::sync::mpsc::{channel, Receiver, Sender};

/// `eframe` shows the window after its first pass; the passes after it say hide again, a few to be sure.
const SETTLING: u8 = 3;

/// What the system asks of the app from outside: a launch or a Dock click while it runs, or Cmd-Q.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knock {
    /// The app is opened again: the window shows.
    Reopen,
    /// Cmd-Q or Quit in the app menu: it runs the app's own Quit.
    Quit,
}

/// What the main window is doing: shown, hidden by its close, or on its way out.
pub struct Presence {
    hidden: bool,
    quitting: bool,
    dock: Receiver<Knock>,
    sender: Sender<Knock>,
    /// The egui time of the last pass that ran `ui`: a wake at that same time has run no `ui` yet.
    painted_at: Option<f64>,
    /// Passes still to tell a window that starts hidden to hide: `eframe` shows every window after its first pass.
    settling: u8,
    /// A close ends the app instead of hiding the window (an uninstall ran).
    ends_on_close: bool,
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
            settling: 0,
            ends_on_close: false,
        }
    }
}

impl Presence {
    /// A window that opens hidden (a login launch, an update's relaunch of a hidden window): only the icon shows.
    pub fn hidden_at_start() -> Self {
        Presence {
            hidden: true,
            settling: SETTLING,
            ..Presence::default()
        }
    }

    /// A command to the main window, whichever window is being drawn (the panel's draws inside the same pass).
    fn tell(ctx: &Context, command: ViewportCommand) {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, command);
    }

    /// Where the system's knocks (a Dock click, a launch, Cmd-Q) are sent.
    pub fn knocks(&self) -> Sender<Knock> {
        self.sender.clone()
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// From now on a close of the window ends the app.
    pub fn close_ends_the_app(&mut self) {
        self.ends_on_close = true;
    }

    /// The window goes out of sight and the app goes on.
    pub fn hide(&mut self, ctx: &Context) {
        Self::tell(ctx, ViewportCommand::Visible(false));
        self.hidden = true;
    }

    /// Takes this frame's close request and knocks: a close hides the window (unless Quit asked for it), a reopen shows it.
    /// Gives whether Cmd-Q was knocked: the app answers it with its own Quit.
    pub fn frame(&mut self, ctx: &Context) -> bool {
        self.painted_at = Some(ctx.input(|i| i.time));
        if self.settling > 0 {
            self.settling -= 1;
            Self::tell(ctx, ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        let asked = ctx.input(|i| i.viewport().close_requested());
        if asked && !self.quitting && !self.ends_on_close {
            Self::tell(ctx, ViewportCommand::CancelClose);
            self.hide(ctx);
        }
        let knocks: Vec<Knock> = self.dock.try_iter().collect();
        if knocks.contains(&Knock::Reopen) {
            self.show(ctx);
        }
        knocks.contains(&Knock::Quit)
    }

    /// Brings the window forward, from out of sight or the Dock too.
    pub fn show(&mut self, ctx: &Context) {
        self.settling = 0;
        if self.hidden {
            Self::tell(ctx, ViewportCommand::Visible(true));
            self.hidden = false;
        }
        Self::tell(ctx, ViewportCommand::Minimized(false));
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
