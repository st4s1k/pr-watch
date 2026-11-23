// The window: the egui_tiles tree that holds every pane, its kept layout, the keys and Check now. The top bar, the icon
// bar and the status bar are outside the tree (bars.rs); the sidebar, list, detail and bottom tabs are inside it, so each
// can be dragged, split, tabbed or closed.
use crate::activity::ActivityGo;
use crate::addrepo::AddRepo;
use crate::ask::Ask;
use crate::bars::Bars;
use crate::busyask::BusyAsk;
use crate::chatpane::ChatGo;
use crate::chatstate::{ChatEvent, ChatUse};
use crate::did::DidView;
use crate::diddialog::DidDialog;
use crate::draftrow::DraftGo;
use crate::errors::{ErrorsAsk, Reveal};
use crate::expand::ExpandView;
use crate::expanddialog::ExpandDialog;
use crate::folds::Folds;
use crate::heard::Heard;
use crate::keys::{Act, DoubleShift, Keys};
use crate::layout::Layout;
use crate::list::ListAction;
use crate::logspane::LogsGo;
use crate::look::Look;
use crate::menuicon::Ink;
use crate::mergedask::MergedAsk;
use crate::mergedview::MergedGo;
use crate::myprs::{Card, MyPrs, Watched};
use crate::pane::Pane;
use crate::panelstate::{Outside, PanelGo};
use crate::panelwindow::PanelWindow;
use crate::presence::Presence;
use crate::prw::{CardAction, Prw, TicketPress};
use crate::queue::QueueOpens;
use crate::queuepane::QueueGo;
use crate::raisedialog::RaiseDialog;
use crate::recentpane::RecentGo;
use crate::refusal::Refusal;
use crate::reviewnow::Polled;
use crate::reviewspane::ReviewsGo;
use crate::rowactions::Show;
use crate::screendialog::ScreenDialog;
use crate::search::{Found, Scope, Search, Sources};
use crate::sessions::Watch;
use crate::sessionspane::SessionsGo;
use crate::settings::{Section, SettingsAsk};
use crate::shell::{Shell, Told};
use crate::shutdownask::ShutdownAsk;
use crate::stages::{StagesView, REVIEW, TICKET};
use crate::stagesdialog::StagesDialog;
use crate::startask::StartAsk;
use crate::state::{SidebarView, State};
use crate::tickets::TicketsRead;
use crate::tools::ToolAsk;
use crate::tray::Tray;
use crate::traymenu::{Choice, TrayMenu};
use crate::updateline::UpdateDialog;
use crate::usagepane::UsageGo;
use crate::waitform::WaitForm;
use crate::welcome::{Go, Shown};
use crate::whatsnew::{WhatsNewDialog, WhatsNewState};
use eframe::egui::{self, Context, Frame, Ui};
use egui_tiles::{Container, Tile, TileId, Tree};
use prw_ui::theme;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

/// How often the window reads `/api/my-prs` from `prw serve`, in seconds.
const REFRESH_EVERY: f64 = 10.0;

/// How often the window wakes while a check or read is in flight.
const POLL_EVERY: Duration = Duration::from_millis(100);

pub struct App {
    pub tree: Tree<Pane>,
    pub state: State,
    /// What the status bar's left says of Check now: "Checking…", then the answer's words
    pub said: String,
    focused: Option<Pane>,
    double_shift: DoubleShift,
    layout: Layout,
    prw: Box<dyn Prw>,
    checking: Option<Receiver<String>>,
    reading: Option<Receiver<Result<MyPrs, String>>>,
    acting: Vec<(CardAction, Receiver<Result<String, String>>)>,
    /// A post-check read waiting for an overlapping earlier read to finish.
    reread: bool,
    /// The menu-bar icon, while the window runs it (`prw window`); none in a test.
    tray: Option<Tray>,
    /// Where the icon's panel stands, and what it has seen of its focus.
    panel_window: PanelWindow,
    /// Whether the main window shows or is hidden by its close, and what shows it again.
    presence: Presence,
    /// What the PR Watch app does around the window (`prw window --app`); none for a window opened by hand and in a test.
    shell: Option<Shell>,
    /// Why the app does not start, when it does not: the question that says so stands, and nothing else is drawn.
    refusal: Option<Refusal>,
}

impl App {
    /// The window; its layout is read from `layout` when that holds one, else the first layout is written there
    pub fn new(layout: PathBuf, prw: Box<dyn Prw>) -> Self {
        let (layout, tree, folds) = Layout::open(layout);
        let mut app = App {
            tree,
            state: State {
                folds,
                ..State::new()
            },
            said: String::new(),
            focused: None,
            double_shift: DoubleShift::default(),
            layout,
            prw,
            checking: None,
            reading: None,
            acting: Vec::new(),
            reread: false,
            tray: None,
            panel_window: PanelWindow::default(),
            presence: Presence::default(),
            shell: None,
            refusal: None,
        };
        app.read_my_prs();
        app.state.welcome.read(&*app.prw);
        app.state.settings.keys.read(&*app.prw);
        app.state.settings.appearance.read(&*app.prw);
        app
    }

    /// The window shows the menu-bar icon too, and opens its panel on a click.
    pub fn with_tray(mut self, tray: Tray) -> Self {
        self.tray = Some(tray);
        self
    }

    /// The window is the PR Watch app: its Quit stops everything, an update's swap makes it leave, and the rest of `Shell`.
    pub fn with_shell(mut self, shell: Shell) -> Self {
        self.shell = Some(shell);
        self.state.settings.tools.uninstall.in_app = true;
        self
    }

    /// The app must not start: the question says why, with a Quit, and nothing else is drawn.
    pub fn with_refusal(mut self, refusal: Refusal) -> Self {
        self.refusal = Some(refusal);
        self
    }

    /// The window opens hidden (a login launch): only the menu-bar icon shows.
    pub fn start_hidden(mut self) -> Self {
        self.presence = Presence::hidden_at_start();
        self
    }

    /// Where the system's clicks on a notification are sent, while the window is the app.
    pub fn heard_to(&self) -> Option<std::sync::mpsc::Sender<Heard>> {
        self.shell.as_ref().map(Shell::heard_to)
    }

    /// Whether the window's close hid it: the app runs on from the menu bar.
    pub fn is_hidden(&self) -> bool {
        self.presence.is_hidden()
    }

    /// Opens What's new for `version` and reads its notes.
    pub fn open_whats_new(&mut self, version: &str) {
        self.state.whats_new = Some(WhatsNewState::open(version, &*self.prw));
    }

    /// Keeps the look a pick of the top bar's theme menu asks for: it shows at once and `prw` keeps it.
    pub fn keep_look(&mut self, look: crate::appearance::Appearance) {
        self.state.settings.appearance.keep(look, &*self.prw);
    }

    /// Where a click on the Dock icon is sent: it shows the window again.
    pub fn dock_clicks(&self) -> std::sync::mpsc::Sender<()> {
        self.presence.dock_clicks()
    }

    /// The whole window: the three bars, then the tiles in what is left. A hidden window draws nothing and does only what the
    /// menu-bar icon and its panel need.
    pub fn show(&mut self, ui: &mut Ui) {
        self.presence.frame(ui.ctx());
        if let Some(refusal) = &self.refusal {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
            if refusal.show(ui.ctx()) {
                self.presence.quit(ui.ctx());
            }
            return;
        }
        self.poll_shell(ui.ctx());
        if self.presence.is_hidden() {
            let now = ui.ctx().input(|i| i.time);
            self.poll_panel(ui.ctx(), now);
            self.schedule_panel(ui.ctx(), now);
            return;
        }
        self.state.settings.appearance.apply(ui.ctx());
        let t = theme::tokens(ui.ctx());
        let now = ui.ctx().input(|i| i.time);
        self.poll_check();
        self.poll_actions();
        self.poll_read(ui.ctx());
        self.poll_tickets(now);
        self.poll_errors(now);
        self.poll_activity();
        self.poll_logs(now);
        self.poll_sessions(now);
        self.poll_reviews(now);
        self.poll_queue();
        self.poll_usage();
        self.poll_merged();
        self.poll_recent();
        self.poll_chat(now);
        self.state.update.poll(&*self.prw);
        self.poll_review_now();
        self.poll_panel(ui.ctx(), now);
        match self.state.welcome.poll() {
            Shown::Open => self.focus_pane(Pane::Welcome),
            Shown::Close => self.close_pane(Pane::Welcome),
            Shown::Keep => {}
        }
        if self.state.settings.poll(&*self.prw, now) {
            if let Some(accounts) = &self.state.settings.accounts {
                if self.set_jira_signed_in(accounts.jira.signed_in) {
                    self.read_my_prs_fresh();
                }
            }
        }
        let doubled = Keys::double_shift(ui.ctx(), &mut self.double_shift);
        if !self.state.settings.keys.is_recording() && self.state.search.is_none() {
            if doubled {
                self.open_search(Scope::All);
            }
            for act in Keys::pressed(ui.ctx(), &self.state.settings.keys.table) {
                self.act(act);
            }
        }
        let mut bars = Bars { app: self };
        bars.top(ui);
        bars.notices(ui);
        bars.status(ui);
        bars.icons(ui);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg))
            .show(ui, |ui| self.tiles_ui(ui));
        self.schedule_repaint(ui.ctx());
        self.keep_layout();
    }

    /// Does what a key or a button says
    pub fn act(&mut self, act: Act) {
        match act {
            Act::CheckNow => self.check_now(),
            Act::NextTab => self.next_tab(),
            Act::Tab(n) => self.nth_tab(n),
            Act::Search => self.open_search(Scope::All),
            Act::SearchWork => self.open_search(Scope::Work),
            Act::Find => self.open_search(Scope::of_pane(self.focused)),
        }
    }

    /// Opens the search popup over the window, on `scope`.
    fn open_search(&mut self, scope: Scope) {
        self.state.search = Some(Search::new(scope));
    }

    /// Does what Enter or a click on a find of the search popup says.
    fn open_found(&mut self, found: Found) {
        match found {
            Found::Action(act) => self.act(act),
            Found::Setting(section) => self.open_setting(section),
            Found::Pr { key, .. } => {
                self.state.selected = Some(key);
                self.focus_pane(Pane::Detail);
            }
            Found::Ticket(line) => {
                self.state.tickets.show_row(line.key);
                self.focus_pane(Pane::Tickets);
            }
        }
    }

    /// Shows Settings on `section`.
    fn open_setting(&mut self, section: Section) {
        self.state.settings.section = section;
        self.focus_pane(Pane::Settings);
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    /// Asks `prw` for a check of everything now. One at a time: a press while one runs does nothing.
    fn check_now(&mut self) {
        if self.is_checking() {
            return;
        }
        self.said = "Checking…".into();
        self.checking = Some(self.prw.check_now());
    }

    /// Takes the answer of Check now when it has come and triggers a fresh My PRs read
    fn poll_check(&mut self) {
        let Some(answer) = &self.checking else {
            return;
        };
        match answer.try_recv() {
            Ok(words) => {
                self.said = words;
                self.checking = None;
                self.read_my_prs_fresh();
                if self.on_screen(Pane::Reviews) {
                    self.state.reviews.refresh(&*self.prw);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.said = "Check now ended without an answer".into();
                self.checking = None;
            }
        }
    }

    /// Reads `/api/my-prs` from `prw serve`. One at a time: a second ask while one runs does nothing.
    pub fn read_my_prs(&mut self) {
        if self.reading.is_some() {
            return;
        }
        self.ask_my_prs();
    }

    /// Starts a read of `/api/my-prs`, and reads `/api/welcome` with it while the Welcome tab shows or no answer of it
    /// has come yet, and `/api/errors` (and Health while the Errors tab shows) as the badges count them.
    fn ask_my_prs(&mut self) {
        self.reading = Some(self.prw.my_prs());
        if self.tree.tiles.find_pane(&Pane::Welcome).is_some()
            || self.state.welcome.awaits_first_answer()
        {
            self.state.welcome.read(&*self.prw);
        }
        let shown = self.tree.tiles.find_pane(&Pane::Errors).is_some();
        self.state.errors.read_round(&*self.prw, shown);
        self.state.sessions.read_round(&*self.prw);
        self.state.queue.read_round(&*self.prw);
        self.state.update.read_round(&*self.prw);
        self.read_merged_and_recent();
    }

    /// Reads `/api/my-prs`, or queues one fresh read for as soon as an overlapping earlier read returns.
    fn read_my_prs_fresh(&mut self) {
        if self.reading.is_some() {
            self.reread = true;
            return;
        }
        self.reread = false;
        self.ask_my_prs();
    }

    /// Takes the answer of `/api/my-prs` when it arrives, and starts a periodic read every 10 s.
    /// A failed read keeps the last band and sets `state.read_failed`.
    fn poll_read(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if let Some(answer) = &self.reading {
            match answer.try_recv() {
                Ok(Ok(data)) => {
                    let signed_in = data.jira_signed_in;
                    self.state.my_prs = Some(data);
                    self.state.read_failed = None;
                    self.state.read_at = Some(now);
                    self.reading = None;
                    self.set_jira_signed_in(signed_in);
                    self.state.settings.keys.read_unloaded(&*self.prw);
                }
                Ok(Err(why)) => {
                    self.state.read_failed = Some(why);
                    self.state.read_at = Some(now);
                    self.reading = None;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.state.read_failed = Some("Reading My PRs ended without an answer".into());
                    self.state.read_at = Some(now);
                    self.reading = None;
                }
            }
            if std::mem::take(&mut self.reread) {
                self.ask_my_prs();
            }
            return;
        }
        match self.state.read_at {
            Some(at) if REFRESH_EVERY - (now - at) > 0.0 => {}
            _ => self.read_my_prs(),
        }
    }

    /// Notes whether Jira is signed in. Signed out, My tickets goes: its pane closes. True when it changed.
    fn set_jira_signed_in(&mut self, signed_in: bool) -> bool {
        if !signed_in {
            self.close_pane(Pane::Tickets);
        }
        self.state.set_jira_signed_in(signed_in)
    }

    /// Takes the answer of `/api/tickets` when it has come, and reads what is due while My tickets is shown, in its pane
    /// or as the sidebar's view.
    fn poll_tickets(&mut self, now: f64) {
        self.state.tickets.poll(&*self.prw, now);
        let sidebar = self.state.sidebar == SidebarView::MyTickets && self.state.jira_signed_in;
        if sidebar || self.tree.tiles.find_pane(&Pane::Tickets).is_some() {
            self.state.tickets.read_when_due(&*self.prw, now);
        }
        let keys: Vec<String> = self
            .state
            .tickets
            .answer
            .as_ref()
            .map(|tickets| tickets.lines().into_iter().map(|line| line.key).collect())
            .unwrap_or_default();
        let shown = self.on_screen(Pane::Tickets);
        self.state.tickets.chats.poll(&*self.prw, now, shown, &keys);
    }

    /// Takes the answers of the Errors reads and presses, says a press's words in the status bar, and reads the errors and
    /// Health once as the tab opens.
    fn poll_errors(&mut self, now: f64) {
        let shown = self.tree.tiles.find_pane(&Pane::Errors).is_some();
        self.state.errors.opened(&*self.prw, shown);
        if let Some(words) = self.state.errors.poll(&*self.prw, now) {
            self.said = words;
        }
    }

    /// Whether `pane` is on screen: in the tree, its tab the one shown, and no group above it hidden.
    fn on_screen(&self, pane: Pane) -> bool {
        let id = self.tree.tiles.find_pane(&pane);
        id.is_some_and(|id| self.tree.active_tiles().contains(&id))
    }

    /// Whether the Activity tab is on screen.
    fn activity_tab_shown(&self) -> bool {
        self.on_screen(Pane::Activity)
    }

    /// Whether the sidebar's Activity view is on screen.
    fn activity_side_shown(&self) -> bool {
        self.state.sidebar == SidebarView::Activity && self.on_screen(Pane::Sidebar)
    }

    /// Takes the answers of `/api/activity` (the tab's page and the sidebar's newest page), and reads each once as it comes
    /// on screen.
    fn poll_activity(&mut self) {
        let (tab, side) = (self.activity_tab_shown(), self.activity_side_shown());
        self.state.activity.opened(&*self.prw, tab);
        self.state.activity.poll(&*self.prw);
        self.state.activity.newest.opened(&*self.prw, side);
        self.state.activity.newest.poll();
    }

    /// Takes the answer of `/api/logs`, and follows the picked log while the Logs pane is on screen.
    fn poll_logs(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Logs);
        self.state.logs.poll(&*self.prw, now, shown);
    }

    /// Takes the answers of `/api/sessions` and of the open screen, and reads the list while the Sessions pane is on screen.
    fn poll_sessions(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Sessions);
        self.state.sessions.poll(&*self.prw, now, shown);
    }

    /// Takes the answer of `/api/reviews`, and reads again while the PR reviews pane is on screen.
    fn poll_reviews(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Reviews);
        self.state.reviews.poll(&*self.prw, now, shown);
    }

    /// Takes the answer of `/api/queue`, and reads it once as the Review queue pane comes on screen. The status bar's two items
    /// read it too, so the round that reads My PRs reads it with them.
    fn poll_queue(&mut self) {
        let shown = self.on_screen(Pane::Queue);
        self.state.queue.opened(&*self.prw, shown);
        self.state.queue.poll(&*self.prw);
    }

    /// Reads `/api/panel` for the top bar and the menu-bar icon (every few seconds, faster while its panel is open), sets the
    /// icon, opens the panel on a click on it and draws the panel while it is open.
    fn poll_panel(&mut self, ctx: &Context, now: f64) {
        self.state.panel.poll(&*self.prw, now);
        let mut chosen = Vec::new();
        if let Some(tray) = &mut self.tray {
            let ink = if ctx.system_theme() == Some(egui::Theme::Dark) {
                Ink::Light
            } else {
                Ink::Dark
            };
            tray.show(ctx, self.state.panel.shown(ink));
            tray.set_menu(
                TrayMenu {
                    answer: self.state.panel.answer.as_ref(),
                    lost: self.state.panel.lost.as_deref(),
                    checking: self.checking.is_some(),
                    login_on: self.shell.as_ref().is_some_and(Shell::login_is_on),
                }
                .entries(),
            );
            chosen.extend(tray.chosen());
            if let Some(click) = tray.clicked() {
                if self.state.panel.open {
                    self.close_panel(now);
                } else if !self.panel_window.just_closed(now) {
                    self.panel_window.place(click, ctx);
                    self.state.panel.open();
                }
            }
        }
        for choice in chosen {
            self.menu_chose(choice, ctx, now);
        }
        if !self.state.panel.open {
            return;
        }
        let shown = self
            .panel_window
            .show(ctx, &self.state.panel, self.is_checking());
        if shown.close {
            self.close_panel(now);
        }
        if let Some(go) = shown.go {
            self.panel_go(go, ctx, now);
        }
    }

    /// Does a press of the panel (its own, or the top bar's Power and interval, which are the same words): `PanelState` does
    /// its part through `prw`, and what is the window's comes back.
    pub fn panel_go(&mut self, go: PanelGo, ctx: &Context, now: f64) {
        if let Some(outside) = self.state.panel.go(go, &*self.prw) {
            self.panel_outside(outside, ctx, now);
        }
    }

    fn close_panel(&mut self, now: f64) {
        self.state.panel.close();
        self.panel_window.closed(now);
    }

    /// Does what the panel left to the window: a check, a PR on GitHub, a pane of the window (shown if the close hid it), or
    /// the end of the app.
    pub fn panel_outside(&mut self, outside: Outside, ctx: &Context, now: f64) {
        match outside {
            Outside::CheckNow => self.act(Act::CheckNow),
            Outside::Url(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Outside::Pane(pane) => {
                self.focus_pane(pane);
                self.presence.show(ctx);
                self.close_panel(now);
            }
            Outside::Update => {
                self.state.update.open();
                self.presence.show(ctx);
                self.close_panel(now);
            }
            Outside::Quit => self.quit(ctx, now),
        }
    }

    /// Quit. As the PR Watch app, the window and the icon go at once and everything stops first; the app ends when that is done.
    fn quit(&mut self, ctx: &Context, now: f64) {
        let Some(shell) = &mut self.shell else {
            return self.presence.quit(ctx);
        };
        if shell.is_uninstalled() {
            return self.presence.quit(ctx); // nothing is left to stop
        }
        shell.quit(now);
        self.close_panel(now);
        self.presence.hide(ctx);
        if let Some(tray) = &mut self.tray {
            tray.remove();
        }
        ctx.request_repaint();
    }

    /// An uninstall ran (Settings › Uninstall answered ok): the app takes its login item away and the dashboard is left stopped. The
    /// window stays to show what was removed; closing it or Quit ends the app, which moves itself to the Trash.
    fn uninstalled(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.uninstalled();
            self.presence.close_ends_the_app();
        }
    }

    /// What the app around the window has to say: a click on a notification, a stop that is done, an update's swap. And the
    /// question that says Open at Login failed, while it stands.
    fn poll_shell(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let shown = !self.presence.is_hidden();
        if self.shell.is_none() {
            return;
        }
        if self.state.settings.tools.uninstall.take_ran() {
            self.uninstalled();
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        let told = shell.poll(now, shown);
        if shell.is_stopping() {
            ctx.request_repaint_after(POLL_EVERY);
        }
        if let Some(go) = shell.failed().and_then(|failed| failed.show(ctx)) {
            shell.answered(go);
        }
        for told in told {
            match told {
                Told::Exit => self.presence.quit(ctx),
                Told::Heard(Heard::Card(key)) => {
                    self.state.selected = Some(key);
                    self.focus_pane(Pane::Detail);
                    self.presence.show(ctx);
                }
                Told::Heard(Heard::Link(url)) => ctx.open_url(egui::OpenUrl::new_tab(url)),
                Told::Heard(Heard::Show) => self.presence.show(ctx),
            }
        }
    }

    /// Does what a row of the icon's right-click menu says.
    fn menu_chose(&mut self, choice: Choice, ctx: &Context, now: f64) {
        match choice {
            Choice::OpenWindow => self.presence.show(ctx),
            Choice::CheckNow => self.panel_outside(Outside::CheckNow, ctx, now),
            Choice::PowerOn => self.panel_go(PanelGo::Power, ctx, now),
            Choice::Settings | Choice::Uninstall => {
                self.panel_outside(Outside::Pane(Pane::Settings), ctx, now)
            }
            Choice::Update => self.panel_outside(Outside::Update, ctx, now),
            Choice::ToggleLogin => {
                if let Some(shell) = &mut self.shell {
                    shell.toggle_login();
                    if shell.failed().is_some() {
                        self.presence.show(ctx);
                    }
                }
            }
            Choice::Quit => {
                self.panel_go(PanelGo::Quit, ctx, now);
                if self.state.panel.asking.is_some() {
                    self.presence.show(ctx);
                }
            }
        }
    }

    /// The next read of the panel while the window is hidden, and the repaints its panel wants while it is open.
    fn schedule_panel(&self, ctx: &Context, now: f64) {
        if self.state.panel.is_busy() || self.state.panel.open {
            ctx.request_repaint_after(POLL_EVERY);
        } else if let Some(wait) = self.state.panel.next_wait(now) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
    }

    /// Takes the answers of `/api/usage` and of the limits being saved, and reads Usage once as the pane comes on screen.
    fn poll_usage(&mut self) {
        let shown = self.on_screen(Pane::Usage);
        self.state.usage.opened(&*self.prw, shown);
        self.state.usage.poll(&*self.prw);
    }

    /// Whether a Merged list is on screen: My PRs or PR reviews, which they close.
    fn merged_shown(&self) -> bool {
        self.on_screen(Pane::List) || self.on_screen(Pane::Reviews)
    }

    /// Takes the answers of `/api/merged` and of its presses (their words go to the status bar), and reads the lists once as
    /// a list comes on screen and again when another repo is picked.
    fn poll_merged(&mut self) {
        let shown = self.merged_shown();
        let repo = self.state.repo_filter.clone();
        if let Some(words) = self.state.merged.poll(&*self.prw, shown, repo.as_deref()) {
            self.said = words;
        }
    }

    /// Takes the answer of `/api/recent`, and reads it once as the Recent pane comes on screen. Another repo picked is its first
    /// page again.
    fn poll_recent(&mut self) {
        let shown = self.on_screen(Pane::Recent);
        let repo = self.state.repo_filter.clone();
        self.state.recent.opened(&*self.prw, shown, repo.as_deref());
        self.state.recent.poll(&*self.prw);
    }

    /// The round that reads My PRs reads the Merged lists with it, only while My PRs or PR reviews shows, and Recent while it
    /// shows.
    fn read_merged_and_recent(&mut self) {
        let repo = self.state.repo_filter.clone();
        if self.merged_shown() {
            self.state.merged.read(&*self.prw, repo.as_deref());
        }
        if self.on_screen(Pane::Recent) {
            self.state.recent.read(&*self.prw);
        }
    }

    /// Does what a Merged list asked: × and Clear all go at once and are sent, Delete branch and Delete merged branches… ask
    /// first.
    fn merged_go(&mut self, go: MergedGo) {
        let (prw, merged) = (&*self.prw, &mut self.state.merged);
        match go {
            MergedGo::Remove(key) => merged.remove(prw, &key),
            MergedGo::Clear(which) => merged.clear(prw, which),
            MergedGo::Branch(key) => merged.ask_branch(&key),
            MergedGo::Branches(which) => merged.ask_branches(which),
        }
    }

    /// Does what the Recent pane asked: another page is read, an update line opens the Update available dialog.
    fn recent_go(&mut self, go: Option<RecentGo>) {
        match go {
            Some(RecentGo::Page(page)) => self.state.recent.page(&*self.prw, page),
            Some(RecentGo::Update) => self.state.update.open(),
            None => {}
        }
    }

    /// Does what the Usage pane asked: a read or a limit goes to `prw`, the gap as typed and the chart's view stay here.
    fn usage_go(&mut self, go: Option<UsageGo>) {
        if go == Some(UsageGo::Models) {
            self.state.folds.keep(&Folds::advanced("reviews"), true);
            self.open_setting(Section::Reviews);
            return;
        }
        let prw = &*self.prw;
        let usage = &mut self.state.usage;
        match go {
            Some(UsageGo::Refresh) => usage.refresh(prw),
            Some(UsageGo::Save(key, value)) => usage.save(key, value, prw),
            Some(UsageGo::Gap(text)) => usage.gap_draft = text,
            Some(UsageGo::View(view)) => usage.view = view,
            Some(UsageGo::Models) | None => {}
        }
    }

    /// Takes the answers of the Review now presses. `prw` queued the review (or says why it did not), and PR reviews is read
    /// again for the card it changed. When every worker is busy the question of how comes: asked here, or answered at once
    /// with the answer kept by "Do this every time".
    fn poll_review_now(&mut self) {
        let polled = self.state.reviews.now.poll();
        if polled.is_empty() {
            return;
        }
        for one in polled {
            match one {
                Polled::Done(words) => {
                    if !words.is_empty() {
                        self.said = words;
                    }
                }
                Polled::Refused => {}
                Polled::Busy(question) => match question.kept.clone() {
                    Some(how) => {
                        if let Some(press) = question.answer(&how, false) {
                            self.send_card_action(press);
                        }
                    }
                    None => self.state.busy = Some(BusyAsk::new(*question)),
                },
            }
        }
        self.state.reviews.read_after_press(&*self.prw);
    }

    /// Does what the PR reviews pane asked: a read goes to `prw`, Retry runs a check, a click opens or folds a card in the
    /// window, Review now is pressed, a press of a card is sent (after its question, when it asks one) or shows a
    /// session's screen.
    fn reviews_go(&mut self, go: Option<ReviewsGo>, ctx: &Context) {
        match go {
            Some(ReviewsGo::Refresh) => self.state.reviews.refresh(&*self.prw),
            Some(ReviewsGo::CheckNow) => self.act(Act::CheckNow),
            Some(ReviewsGo::Open { key }) => self.state.reviews.flip_open(&key),
            Some(ReviewsGo::Checks { key }) => self.state.reviews.flip_checks(&key),
            Some(ReviewsGo::Card(action)) => self.send_card_action(action),
            Some(ReviewsGo::ReviewNow { key, repo, number }) => {
                self.state.reviews.now.send(&*self.prw, &key, &repo, number);
            }
            Some(ReviewsGo::Copy(prompt)) => {
                ctx.copy_text(prompt);
                self.said = "Copied the prompt".into();
            }
            Some(ReviewsGo::Ask(ask)) => self.state.asking = Some(ask),
            Some(ReviewsGo::Watch(watch)) => self.watch(watch),
            Some(ReviewsGo::Stages { key }) => {
                self.state.expand = None;
                self.state.stages = Some(StagesView::open(&*self.prw, format!("{REVIEW}{key}")));
            }
            Some(ReviewsGo::Did {
                repo,
                number,
                panel,
            }) => self.state.did = Some(DidView::open(&*self.prw, repo, number, *panel)),
            Some(ReviewsGo::Merged(go)) => self.merged_go(go),
            None => {}
        }
    }

    /// Does what the Review queue pane asked: a read goes to `prw`, a click on a row shows its card (in PR reviews, or in
    /// Detail for a PR of yours), a press is sent (after its question, when it asks one), Copy as prompt copies.
    fn queue_go(&mut self, go: Option<QueueGo>, ctx: &Context) {
        match go {
            Some(QueueGo::Refresh) => self.state.queue.refresh(&*self.prw),
            Some(QueueGo::Open {
                key,
                opens: QueueOpens::Reviews,
            }) => {
                self.state.reviews.show(&key);
                self.focus_pane(Pane::Reviews);
            }
            Some(QueueGo::Open {
                key,
                opens: QueueOpens::Mine,
            }) => {
                self.state.selected = Some(key);
                self.focus_pane(Pane::Detail);
            }
            Some(QueueGo::Card(action)) => self.send_card_action(action),
            Some(QueueGo::Copy(prompt)) => {
                ctx.copy_text(prompt);
                self.said = "Copied the prompt".into();
            }
            Some(QueueGo::Ask(ask)) => self.state.asking = Some(ask),
            Some(QueueGo::Order(reorder)) => self.state.queue.press.order(reorder, &*self.prw),
            Some(QueueGo::Reset) => self.state.queue.press.reset(&*self.prw),
            Some(QueueGo::Workers { queue, n }) => {
                self.state.queue.press.workers(&queue, n, false, &*self.prw);
            }
            None => {}
        }
    }

    /// Does what the Sessions pane asked: a read or a page goes to `prw`, a row opens its screen in the dialog, a press is
    /// sent (after its question, when it asks one).
    fn sessions_go(&mut self, go: Option<SessionsGo>) {
        let prw = &*self.prw;
        let sessions = &mut self.state.sessions;
        match go {
            Some(SessionsGo::Refresh) => sessions.refresh(prw),
            Some(SessionsGo::Page(page)) => sessions.pick_page(prw, page),
            Some(SessionsGo::Open { id, name }) => sessions.open(prw, id, name),
            Some(SessionsGo::Press(action)) => self.send_card_action(action),
            Some(SessionsGo::Ask(ask)) => self.state.asking = Some(ask),
            None => {}
        }
    }

    /// Opens the chat of `using` in the Chat pane, which comes to the front.
    pub fn open_chat(&mut self, using: ChatUse) {
        self.state.chat.open(&*self.prw, using);
        self.focus_pane(Pane::Chat);
    }

    /// Takes what a chat's calls answered, and reads the thread (and the draft) while a pane of the chat is on screen. A chat
    /// that ended takes its panes with it; a card that opened a ticket shows My tickets.
    fn poll_chat(&mut self, now: f64) {
        for ask in self.state.tickets.asks.take_opened() {
            self.open_chat(ChatUse::needed(&ask));
        }
        let (chat, draft) = (self.on_screen(Pane::Chat), self.on_screen(Pane::Draft));
        match self.state.chat.poll(&*self.prw, now, chat, draft) {
            Some(ChatEvent::Ended) => {
                self.close_pane(Pane::Chat);
                self.close_pane(Pane::Draft);
                self.state.chat.close();
            }
            Some(ChatEvent::Tickets) => self.focus_pane(Pane::Tickets),
            None => {}
        }
    }

    /// Does what the Chat pane or the Draft pane asked. A send, Stop, End chat session, Undo, a card's button and each press on the
    /// draft go to `prw` as the page sends them; Open › shows the Draft pane.
    fn chat_go(&mut self, go: Option<ChatGo>) {
        let prw = &*self.prw;
        let chat = &mut self.state.chat;
        match go {
            Some(ChatGo::Open(using)) => chat.open(prw, using),
            Some(ChatGo::Send) => chat.send(prw),
            Some(ChatGo::Again) => chat.start_again(prw),
            Some(ChatGo::Stop) => chat.act(prw, "/api/chat/stop", serde_json::json!({})),
            Some(ChatGo::End) => chat.act(prw, "/api/chat/close", serde_json::json!({})),
            Some(ChatGo::Undo(n)) => chat.undo(prw, n),
            Some(ChatGo::Card(n, label)) => chat.card(prw, n, &label),
            Some(ChatGo::Terminal(session)) => self.watch(session),
            Some(ChatGo::Draft(go)) => self.draft_go(go),
            None => {}
        }
    }

    fn draft_go(&mut self, go: DraftGo) {
        let Some(id) = self.state.chat.id.clone() else {
            return;
        };
        let (prw, draft) = (&*self.prw, &mut self.state.chat.draft);
        match go {
            DraftGo::Open => {
                if self.tree.tiles.find_pane(&Pane::Draft).is_none() {
                    draft.note_opened();
                }
                self.focus_pane(Pane::Draft);
            }
            DraftGo::Create { anyway } => draft.create(prw, &id, anyway),
            DraftGo::Update => draft.update(prw, &id),
            DraftGo::Unlink(key) => draft.unlink(prw, &id, &key),
            DraftGo::Title(typed) => draft.retitle(prw, &id, &typed),
            DraftGo::Undo(n) => self.state.chat.undo(prw, n),
            DraftGo::Close => self.close_pane(Pane::Draft),
        }
    }

    /// Open terminal: the Sessions pane comes to the front and shows the screen of the session named, view only. Typing
    /// stays in your own terminal (`prw attach`).
    /// The panel of a pass that runs follows the card it came from: its steps move as the review does, and it leaves the live pass
    /// when the pass ends.
    fn follow_did(&mut self) {
        let (Some(view), Some(reviews)) =
            (self.state.did.as_mut(), self.state.reviews.answer.as_ref())
        else {
            return;
        };
        let fresh = reviews
            .card_of(&format!("{}#{}", view.repo, view.number))
            .and_then(|card| card.did.as_ref());
        view.follow(&*self.prw, fresh);
    }

    fn watch(&mut self, watch: Watch) {
        self.focus_pane(Pane::Sessions);
        self.state.sessions.open(&*self.prw, watch.id, watch.name);
    }

    /// Stages or Expand on a ticket: the map or the ticket opens in its dialog over the window, and the other one closes.
    fn show_view(&mut self, show: Show) {
        match show {
            Show::Stages(key) => {
                self.state.expand = None;
                self.state.stages = Some(StagesView::open(&*self.prw, format!("{TICKET}{key}")));
            }
            Show::Pr(key) => {
                self.state.expand = None;
                self.state.stages = Some(StagesView::open(&*self.prw, key));
            }
            Show::Expand(key) => {
                self.state.stages = None;
                self.state.expand = Some(ExpandView::open(&*self.prw, key));
            }
            Show::Chat(key) => {
                self.state.tickets.chats.refresh();
                self.open_chat(ChatUse::ticket(&key));
            }
        }
    }

    /// Does what the Activity tab asked: a read or a pick goes to `prw`, a row opens its page or Settings.
    fn activity_go(&mut self, go: Option<ActivityGo>, ctx: &Context) {
        let prw = &*self.prw;
        let activity = &mut self.state.activity;
        match go {
            Some(ActivityGo::Read) => activity.read(prw),
            Some(ActivityGo::Kind(kind)) => activity.pick_kind(prw, kind),
            Some(ActivityGo::Repo(repo)) => activity.pick_repo(prw, repo),
            Some(ActivityGo::Page(page)) => activity.page(prw, page),
            Some(ActivityGo::Open(url)) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Some(ActivityGo::Settings) => self.focus_pane(Pane::Settings),
            None => {}
        }
    }

    /// Does what the Logs pane asked: the other log is read at once, older lines are asked for, the file is shown in Finder
    /// (through the Errors press, which says its words in the status bar), or the Errors tab opens.
    fn logs_go(&mut self, go: Option<LogsGo>) {
        match go {
            Some(LogsGo::Pick(name)) => self.state.logs.pick(&*self.prw, name),
            Some(LogsGo::Older) => self.state.logs.older(&*self.prw),
            Some(LogsGo::ShowFile(name)) => {
                let ask = ErrorsAsk::Reveal(Reveal::Log(name));
                self.state.errors.ask(&*self.prw, ask);
            }
            Some(LogsGo::OpenErrors) => self.focus_pane(Pane::Errors),
            None => {}
        }
    }

    /// Does what the Errors tab asked: its presses go to `prw`, a copy says so in the status bar.
    fn errors_ask(&mut self, ask: Option<ErrorsAsk>) {
        match ask {
            Some(ErrorsAsk::Copied) => self.said = "Copied the details".into(),
            Some(ask) => self.state.errors.ask(&*self.prw, ask),
            None => {}
        }
    }

    /// Schedules the next frame while a check or read is in flight, or when the next 10 s refresh is due.
    fn schedule_repaint(&self, ctx: &Context) {
        if self.checking.is_some()
            || self.reading.is_some()
            || !self.acting.is_empty()
            || self.state.settings.has_pending()
            || self.state.welcome.is_reading()
            || self.state.tickets.is_reading()
            || self.state.tickets.asks.is_busy()
            || self.state.errors.is_reading()
            || self.state.activity.is_reading()
            || self.state.activity.newest.is_reading()
            || self.state.logs.is_reading()
            || self.state.sessions.is_reading()
            || self.state.reviews.is_reading()
            || self.state.queue.is_reading()
            || self.state.usage.is_reading()
            || self.state.update.is_busy()
            || self
                .state
                .whats_new
                .as_ref()
                .is_some_and(WhatsNewState::is_reading)
            || self.state.panel.is_busy()
            || self.state.panel.open
            || self.state.merged.is_reading()
            || self.state.recent.is_reading()
            || self.state.chat.is_busy()
            || self.state.reviews.now.is_pressing()
            || self.state.search.as_ref().is_some_and(Search::is_reading)
        {
            ctx.request_repaint_after(POLL_EVERY);
            return;
        }
        let now = ctx.input(|i| i.time);
        if let Some(wait) = self.state.panel.next_wait(now) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        if let Some(wait) = self.state.settings.next_sign_in_wait(now) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        if let Some(wait) = self.state.errors.next_wait(now) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        if let Some(wait) = self.state.logs.next_wait(now, self.on_screen(Pane::Logs)) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        let sessions_shown = self.on_screen(Pane::Sessions);
        if let Some(wait) = self.state.sessions.next_wait(now, sessions_shown) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        let reviews_shown = self.on_screen(Pane::Reviews);
        if let Some(wait) = self.state.reviews.next_wait(now, reviews_shown) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        let chat_shown = self.on_screen(Pane::Chat) || self.on_screen(Pane::Draft);
        if let Some(wait) = self.state.chat.next_wait(now, chat_shown) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
        if let Some(at) = self.state.read_at {
            let left = (REFRESH_EVERY - (now - at)).max(0.0);
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
    }

    /// Sends a card press to `prw`: a switch shows at once until the fresh read lands, a press `prw` offered
    /// (or Start a fix session) waits for what `prw` says next. The same press twice in flight is sent once.
    fn send_card_action(&mut self, action: CardAction) {
        let in_flight = || {
            self.acting
                .iter()
                .any(|(pending, _)| Self::same_control(pending, &action))
        };
        if Self::sent_once(&action) && in_flight() {
            return;
        }
        match &action {
            CardAction::AutoFix { key, on, .. } => {
                if let Some(card) = self.card_mut(key) {
                    card.auto_fix = *on;
                }
            }
            CardAction::AutoPush { key, on, .. } => {
                if let Some(card) = self.card_mut(key) {
                    card.auto_push = *on;
                }
            }
            CardAction::RepoAutoReview { repo, on } => {
                if let Some(watched) = self.watched_mut(repo) {
                    watched.auto_review = *on;
                }
            }
            CardAction::Ticket {
                key,
                press: TicketPress::Auto { on },
                ..
            } => {
                if let Some(card) = self.state.tickets.card_mut(key) {
                    card.prs.full = *on;
                }
            }
            CardAction::Press { .. }
            | CardAction::Approve { .. }
            | CardAction::Busy { .. }
            | CardAction::HeldMine { .. }
            | CardAction::Start { .. }
            | CardAction::Session { .. }
            | CardAction::Mine { .. }
            | CardAction::Ticket { .. } => {}
        }
        let receiver = self.prw.card_action(action.clone());
        self.acting.push((action, receiver));
    }

    /// The watched repo of the sidebar by its GitHub name.
    fn watched_mut(&mut self, repo: &str) -> Option<&mut Watched> {
        self.state
            .my_prs
            .as_mut()
            .and_then(|data| data.watched.iter_mut().find(|watched| watched.repo == repo))
    }

    fn card_mut(&mut self, key: &str) -> Option<&mut Card> {
        self.state
            .my_prs
            .as_mut()
            .and_then(|data| data.band.cards.iter_mut().find(|card| card.key == key))
    }

    /// Polls in-flight card bar actions, updates status text, reverts failed presses, and refreshes My PRs.
    fn poll_actions(&mut self) {
        let mut remaining = Vec::with_capacity(self.acting.len());
        let mut failed = Vec::new();
        let mut refresh = false;
        let mut ticket_pressed = false;
        let mut reviews_pressed = false;
        let mut queue_pressed = false;
        for (action, rx) in std::mem::take(&mut self.acting) {
            let ticket_press = matches!(action, CardAction::Ticket { .. });
            let reviews_press = matches!(
                action,
                CardAction::Approve { .. }
                    | CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
            );
            let queue_press = matches!(action, CardAction::Press { .. } | CardAction::Busy { .. });
            let finished = match rx.try_recv() {
                Ok(Ok(words)) => {
                    if !words.is_empty() {
                        self.said = words;
                    }
                    true
                }
                Ok(Err(why)) => {
                    if let CardAction::Ticket {
                        key,
                        press: TicketPress::Answer { text },
                        ..
                    } = &action
                    {
                        // the box comes back with what was written, and the reason under it
                        self.state.tickets.asks.unsent(key, text, why.clone());
                    }
                    self.said = why;
                    failed.push(action);
                    true
                }
                Err(TryRecvError::Empty) => {
                    remaining.push((action, rx));
                    false
                }
                Err(TryRecvError::Disconnected) => {
                    self.said = "Card action ended without an answer".into();
                    failed.push(action);
                    true
                }
            };
            refresh |= finished;
            ticket_pressed |= finished && ticket_press;
            reviews_pressed |= finished && reviews_press;
            queue_pressed |= finished && queue_press;
        }
        self.acting = remaining;
        for action in &failed {
            self.revert_action(action);
        }
        if refresh {
            self.read_my_prs_fresh();
        }
        if ticket_pressed {
            // the ticket's step moved or its switch flipped (or neither did): the list shows what `prw` kept now
            self.state.tickets.read(&*self.prw, TicketsRead::Kept);
        }
        if queue_pressed {
            // a Pause, Resume or Stop moves the review between the queue's rows
            self.state.queue.read_after_press(&*self.prw);
        }
        if reviews_pressed && self.on_screen(Pane::Reviews) {
            // an approval or a Pause changes the card: read again, once the press is in
            self.state.reviews.refresh(&*self.prw);
        }
    }

    /// Whether a press is sent once while it is in flight: the presses `prw` answers with words, not the switches,
    /// which show at once and may be flipped back before `prw` answers.
    fn sent_once(action: &CardAction) -> bool {
        match action {
            CardAction::Press { .. }
            | CardAction::Approve { .. }
            | CardAction::Busy { .. }
            | CardAction::HeldMine { .. }
            | CardAction::Start { .. }
            | CardAction::Mine { .. }
            | CardAction::Session { .. } => true,
            CardAction::Ticket { press, .. } => !matches!(press, TicketPress::Auto { .. }),
            CardAction::AutoFix { .. }
            | CardAction::AutoPush { .. }
            | CardAction::RepoAutoReview { .. } => false,
        }
    }

    fn same_control(a: &CardAction, b: &CardAction) -> bool {
        match (a, b) {
            (CardAction::AutoFix { key: x, .. }, CardAction::AutoFix { key: y, .. })
            | (CardAction::AutoPush { key: x, .. }, CardAction::AutoPush { key: y, .. }) => x == y,
            (
                CardAction::RepoAutoReview { repo: x, .. },
                CardAction::RepoAutoReview { repo: y, .. },
            ) => x == y,
            (
                CardAction::Press {
                    key: x, word: wx, ..
                },
                CardAction::Press {
                    key: y, word: wy, ..
                },
            ) => x == y && wx == wy,
            (CardAction::Start { key: x, .. }, CardAction::Start { key: y, .. })
            | (CardAction::Approve { key: x, .. }, CardAction::Approve { key: y, .. })
            | (CardAction::Busy { key: x, .. }, CardAction::Busy { key: y, .. })
            | (CardAction::HeldMine { key: x }, CardAction::HeldMine { key: y }) => x == y,
            (
                CardAction::Session {
                    id: x, word: wx, ..
                },
                CardAction::Session {
                    id: y, word: wy, ..
                },
            ) => x == y && wx == wy,
            (
                CardAction::Mine {
                    key: x, press: px, ..
                },
                CardAction::Mine {
                    key: y, press: py, ..
                },
            ) => x == y && px.same_control(py),
            (
                CardAction::Ticket {
                    key: x, press: px, ..
                },
                CardAction::Ticket {
                    key: y, press: py, ..
                },
            ) => x == y && px.same_control(py),
            _ => false,
        }
    }

    /// A failed switch goes back to what it was, unless a later press of it is still in flight.
    fn revert_action(&mut self, action: &CardAction) {
        if self
            .acting
            .iter()
            .any(|(pending, _)| Self::same_control(pending, action))
        {
            return;
        }
        match action {
            CardAction::AutoFix { key, on, .. } => {
                if let Some(card) = self.card_mut(key).filter(|card| card.auto_fix == *on) {
                    card.auto_fix = !*on;
                }
            }
            CardAction::AutoPush { key, on, .. } => {
                if let Some(card) = self.card_mut(key).filter(|card| card.auto_push == *on) {
                    card.auto_push = !*on;
                }
            }
            CardAction::RepoAutoReview { repo, on } => {
                if let Some(watched) = self.watched_mut(repo).filter(|w| w.auto_review == *on) {
                    watched.auto_review = !*on;
                }
            }
            CardAction::Ticket {
                key,
                press: TicketPress::Auto { on },
                ..
            } => {
                if let Some(card) = self
                    .state
                    .tickets
                    .card_mut(key)
                    .filter(|card| card.prs.full == *on)
                {
                    card.prs.full = !*on;
                }
            }
            CardAction::Press { .. }
            | CardAction::Approve { .. }
            | CardAction::Busy { .. }
            | CardAction::HeldMine { .. }
            | CardAction::Start { .. }
            | CardAction::Session { .. }
            | CardAction::Mine { .. }
            | CardAction::Ticket { .. } => {}
        }
    }

    /// The panes that are in the tree, in the order of `Pane::ALL`
    fn shown(&self) -> Vec<Pane> {
        Pane::ALL
            .into_iter()
            .filter(|pane| self.tree.tiles.find_pane(pane).is_some())
            .collect()
    }

    fn nth_tab(&mut self, n: u8) {
        let at = usize::from(n).checked_sub(1);
        if let Some(pane) = at.and_then(|at| self.shown().get(at).copied()) {
            self.focus_pane(pane);
        }
    }

    /// The panes of a tab group with two tabs or more, in tab order: the group of the pane last clicked or switched to,
    /// else the first such group. A pane alone in its group has no next tab, so it is never stepped through.
    fn tabs_to_step(&self) -> Vec<(TileId, Pane)> {
        let tiles = &self.tree.tiles;
        let group_of = |pane: &Pane| {
            let parent = tiles.parent_of(tiles.find_pane(pane)?)?;
            let Some(Tile::Container(Container::Tabs(tabs))) = tiles.get(parent) else {
                return None;
            };
            let panes: Vec<(TileId, Pane)> = tabs
                .children
                .iter()
                .filter_map(|id| match tiles.get(*id) {
                    Some(Tile::Pane(pane)) => Some((*id, *pane)),
                    _ => None,
                })
                .collect();
            (panes.len() > 1).then_some(panes)
        };
        self.focused
            .as_ref()
            .and_then(group_of)
            .or_else(|| self.shown().iter().find_map(group_of))
            .unwrap_or_default()
    }

    /// Ctrl+Tab: the tab after the shown one in the group, wrapping round
    fn next_tab(&mut self) {
        let group = self.tabs_to_step();
        let at = group
            .iter()
            .position(|(id, _)| self.tree.active_tiles().contains(id));
        let next = group.get(at.map_or(0, |at| (at + 1) % group.len()));
        if let Some((_, pane)) = next.copied() {
            self.focus_pane(pane);
        }
    }

    pub fn reset_layout(&mut self) {
        self.tree = Layout::default_tree();
    }

    /// Writes the layout when it changed; every frame ends with it, and so does the window
    pub fn keep_layout(&mut self) {
        self.layout.keep(&self.tree, &self.state.folds);
    }

    /// Brings a closed pane back. `Pane::UiKit` opens as a tab in the main pane's tab group when one is present so its
    /// index and page have room; otherwise a linear root gives it half the window instead of a narrow strip.
    pub fn show_pane(&mut self, pane: Pane) {
        if self.tree.tiles.find_pane(&pane).is_some() {
            return;
        }
        let Some(root) = self.tree.root() else {
            self.tree = Tree::new_tabs(Layout::tree_id(), vec![pane]);
            return;
        };
        if pane.opens_in_the_main_tabs() {
            let host = [Pane::List, Pane::Detail].into_iter().find_map(|anchor| {
                let anchor_id = self.tree.tiles.find_pane(&anchor)?;
                let parent = self.tree.tiles.parent_of(anchor_id)?;
                matches!(
                    self.tree.tiles.get(parent),
                    Some(Tile::Container(Container::Tabs(_)))
                )
                .then_some(parent)
            });
            if let Some(tabs_id) = host {
                let id = self.tree.tiles.insert_pane(pane);
                if let Some(Tile::Container(Container::Tabs(tabs))) =
                    self.tree.tiles.get_mut(tabs_id)
                {
                    tabs.add_child(id);
                    return;
                }
            }
        }
        let id = self.tree.tiles.insert_pane(pane);
        let root_is_linear = matches!(
            self.tree.tiles.get(root),
            Some(Tile::Container(Container::Linear(_)))
        );
        let child = if root_is_linear {
            self.tree.tiles.insert_tab_tile(vec![id])
        } else {
            id
        };
        if let Some(Tile::Container(container)) = self.tree.tiles.get_mut(root) {
            match container {
                Container::Linear(linear) => {
                    let share = if pane.opens_in_the_main_tabs() {
                        linear
                            .children
                            .iter()
                            .map(|c| linear.shares[*c])
                            .sum::<f32>()
                            .max(1.0)
                    } else {
                        pane.strip_share()
                    };
                    linear.add_child(child);
                    linear.shares.set_share(child, share);
                }
                _ => container.add_child(child),
            }
        }
    }

    /// Makes a pane the shown tab of its tab group, and its group visible
    pub fn focus_pane(&mut self, pane: Pane) {
        self.show_pane(pane);
        self.focused = Some(pane);
        self.tree
            .make_active(|_, tile| matches!(tile, Tile::Pane(p) if *p == pane));
        if let Some(id) = self.tree.tiles.find_pane(&pane) {
            if let Some(parent) = self.tree.tiles.parent_of(id) {
                self.tree.tiles.set_visible(parent, true);
            }
        }
    }

    /// Help › Welcome: shows the tab and reads what is missing now.
    pub fn show_welcome(&mut self) {
        self.focus_pane(Pane::Welcome);
        self.state.welcome.read_by_hand(&*self.prw);
    }

    /// Goes where a Welcome row's button leads: a Settings section, or the Add repo dialog.
    fn go(&mut self, go: Option<Go>) {
        match go {
            Some(Go::Settings(section)) => self.open_setting(section),
            Some(Go::AddRepo) => {
                self.state.add_repo.get_or_insert_with(AddRepo::new);
            }
            None => {}
        }
    }

    /// Takes a pane out of the tree; nothing happens when it is not there.
    pub fn close_pane(&mut self, pane: Pane) {
        if let Some(id) = self.tree.tiles.find_pane(&pane) {
            self.tree.remove_recursively(id);
        }
        if self.focused == Some(pane) {
            self.focused = None;
        }
    }

    /// Hides or shows the bottom tabs (the tab group that holds Recent)
    pub fn toggle_bottom(&mut self) {
        let group = self
            .tree
            .tiles
            .find_pane(&Pane::Recent)
            .and_then(|id| self.tree.tiles.parent_of(id));
        match group {
            Some(group) => self.tree.tiles.toggle_visibility(group),
            None => self.show_pane(Pane::Recent),
        }
    }

    /// The panes, drawn
    pub fn tiles_ui(&mut self, ui: &mut Ui) {
        self.state.settings.begin_frame();
        let mut look = Look {
            state: &mut self.state,
            focused: &mut self.focused,
            t: theme::tokens(ui.ctx()),
            action: None,
            card_action: None,
            settings_asks: Vec::new(),
            go: None,
            tickets_read: None,
            errors_ask: None,
            activity_go: None,
            logs_go: None,
            sessions_go: None,
            reviews_go: None,
            queue_go: None,
            usage_go: None,
            recent_go: None,
            chat_go: None,
            show: None,
        };
        self.tree.ui(&mut look, ui);
        let (action, card_action, mut settings_asks, go, tickets_read) = (
            look.action,
            look.card_action,
            look.settings_asks,
            look.go,
            look.tickets_read,
        );
        let (errors_ask, show) = (look.errors_ask, look.show);
        let (activity_go, logs_go, sessions_go) =
            (look.activity_go, look.logs_go, look.sessions_go);
        let (reviews_go, queue_go, usage_go) = (look.reviews_go, look.queue_go, look.usage_go);
        let (recent_go, chat_go) = (look.recent_go, look.chat_go);
        self.go(go);
        self.errors_ask(errors_ask);
        self.activity_go(activity_go, ui.ctx());
        self.logs_go(logs_go);
        self.sessions_go(sessions_go);
        self.reviews_go(reviews_go, ui.ctx());
        self.queue_go(queue_go, ui.ctx());
        self.usage_go(usage_go);
        self.recent_go(recent_go);
        self.chat_go(chat_go);
        if let Some(pane) = show {
            self.focus_pane(pane);
        }
        if let Some(read) = tickets_read {
            self.state.tickets.read(&*self.prw, read);
        }
        self.state.settings.finish_frame(&mut settings_asks);
        for ask in settings_asks {
            if ask == SettingsAsk::Tool(ToolAsk::OpenAddRepo) {
                self.state.add_repo.get_or_insert_with(AddRepo::new);
                continue;
            }
            self.state.settings.send(ask, &*self.prw);
        }
        if let Some(watch) = self.state.watch.take() {
            self.watch(watch);
        }
        if let Some(show) = self.state.show.take() {
            self.show_view(show);
        }
        if let Some((repo, number, panel)) = self.state.did_wanted.take() {
            self.state.did = Some(DidView::open(&*self.prw, repo, number, panel));
        }
        if let Some(keys) = self.state.rebase_wanted.take() {
            self.state.rebase.ask(&*self.prw, keys);
        }
        if let Some(said) = self.state.rebase.poll(&mut self.state.asking) {
            self.said = said;
        }
        if self.state.rebase.is_reading() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let answered = Ask::show(ui.ctx(), &mut self.state.asking);
        let waited = WaitForm::show(ui.ctx(), &mut self.state.wait_form);
        ScreenDialog::show(ui.ctx(), &mut self.state.sessions.screen);
        StagesDialog::show(ui.ctx(), &mut self.state.stages, &*self.prw);
        self.follow_did();
        DidDialog::show(ui.ctx(), &mut self.state.did, &*self.prw);
        ExpandDialog::show(
            ui.ctx(),
            &mut self.state.expand,
            self.state.tickets.answer.as_ref(),
            &mut self.state.tickets.asks,
        );
        self.state.tickets.asks.flush(&*self.prw);
        let started = StartAsk::show(ui.ctx(), &mut self.state.starting);
        let busy = BusyAsk::show(ui.ctx(), &mut self.state.busy);
        if let Some(go) = ShutdownAsk::show(ui.ctx(), &self.state.panel) {
            let now = ui.ctx().input(|i| i.time);
            self.panel_go(go, ui.ctx(), now);
        }
        UpdateDialog::show(ui.ctx(), &mut self.state.update, &*self.prw);
        WhatsNewDialog::show(ui.ctx(), &mut self.state.whats_new);
        RaiseDialog::show(ui.ctx(), &mut self.state.queue.press, &*self.prw);
        MergedAsk::show(ui.ctx(), &mut self.state.merged, &*self.prw);
        if let Some(words) = AddRepo::show(ui.ctx(), &mut self.state.add_repo, &*self.prw) {
            self.said = words;
            self.state.settings.tools.repos.reread(&*self.prw);
            self.read_my_prs_fresh();
        }
        let sources = Sources {
            table: &self.state.settings.keys.table,
            cards: self
                .state
                .my_prs
                .as_ref()
                .map_or(&[][..], |data| &data.band.cards[..]),
            jira_signed_in: self.state.jira_signed_in,
        };
        if let Some(found) = Search::show(ui.ctx(), &mut self.state.search, &sources, &*self.prw) {
            self.open_found(found);
        }
        match action {
            Some(ListAction::Refresh) => self.read_my_prs(),
            Some(ListAction::CheckNow) => self.act(Act::CheckNow),
            Some(ListAction::Merged(go)) => self.merged_go(go),
            Some(ListAction::Card(pressed)) => self.send_card_action(pressed),
            None => {}
        }
        let switched = self.state.repo_switch.take();
        if let Some(card_action) = card_action
            .or(answered)
            .or(waited)
            .or(started)
            .or(busy)
            .or(switched)
        {
            self.send_card_action(card_action);
        }
    }
}

impl eframe::App for App {
    /// At each wake of the app, shown or not: a hidden window asks for one pass of `ui` for the icon and the panel.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.presence.keep_running(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn on_exit(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.on_exit();
        }
        self.keep_layout();
    }
}
