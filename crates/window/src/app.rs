use crate::activity::ActivityGo;
use crate::addrepo::AddRepo;
use crate::appmenu::AppMenu;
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
use crate::framelayout::FrameLayout;
use crate::heard::Heard;
use crate::keys::{Act, DoubleShift, Keys};
use crate::layout::Layout;
use crate::list::ListAction;
use crate::logspane::LogsGo;
use crate::look::Look;
use crate::mainview::MainView;
use crate::menuaction::MenuAction;
use crate::menuicon::Ink;
use crate::mergedask::MergedAsk;
use crate::mergedview::MergedGo;
use crate::myprs::MyPrs;
use crate::pane::Pane;
use crate::panelgrip::PanelGrip;
use crate::panelsizes::PanelSizes;
use crate::panelstate::{Outside, PanelGo};
use crate::panelwindow::PanelWindow;
use crate::pending::{self, Control, Ended, Listed};
use crate::presence::Presence;
#[cfg(feature = "dev")]
use crate::profile::Profiler;
use crate::prw::{CardAction, Prw, TicketPress};
use crate::queue::QueueOpens;
use crate::queuepane::QueueGo;
use crate::raisedialog::RaiseDialog;
use crate::recentpane::RecentGo;
use crate::refusal::Refusal;
use crate::reviewspane::ReviewsGo;
use crate::rowactions::Show;
use crate::screendialog::ScreenDialog;
use crate::search::{Found, Scope, Search, Sources};
use crate::sessions::Watch;
use crate::sessionspane::SessionsGo;
use crate::settings::{Section, SettingsAsk};
use crate::shell::{Shell, Told};
use crate::shutdownask::ShutdownAsk;
use crate::slot::Slot;
use crate::stages::{StagesView, REVIEW, TICKET};
use crate::stagesdialog::StagesDialog;
use crate::standalone::Standalone;
use crate::startask::StartAsk;
use crate::state::State;
use crate::tool::Tool;
use crate::tooldrag::ToolDrag;
use crate::tools::ToolAsk;
use crate::tray::Tray;
use crate::traymenu::{Choice, TrayMenu};
use crate::updateline::UpdateDialog;
use crate::usagepane::UsageGo;
use crate::waitform::WaitForm;
use crate::welcome::{Go, Shown};
use crate::whatsnew::{WhatsNewDialog, WhatsNewState};
use crate::windowhosts::WindowHosts;
use eframe::egui::{self, Context, Frame, Panel, Rect, Ui};
use prw_ui::theme;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

const REFRESH_EVERY: f64 = 10.0;

const POLL_EVERY: Duration = Duration::from_millis(100);

pub struct App {
    pub frame: FrameLayout,
    pub tool_drag: ToolDrag,
    pub state: State,
    pub said: String,
    focused: Option<Pane>,
    pane_rects: HashMap<Pane, Rect>,
    double_shift: DoubleShift,
    layout: Layout,
    prw: Box<dyn Prw>,
    checking: Option<Receiver<String>>,
    reading: Option<Receiver<Result<MyPrs, String>>>,
    changes: Option<Receiver<()>>,
    reread: bool,
    tray: Option<Tray>,
    panel_window: PanelWindow,
    presence: Presence,
    shell: Option<Shell>,
    refusal: Option<Refusal>,
    hosts: WindowHosts,
    root_focused: bool,
    #[cfg(feature = "dev")]
    pub profiler: Profiler,
}

impl App {
    pub fn new(layout: PathBuf, prw: Box<dyn Prw>) -> Self {
        #[cfg(feature = "dev")]
        let profile = layout.with_extension("puffin");
        let (layout, frame, folds) = Layout::open(layout);
        let changes = prw.changes();
        let mut app = App {
            frame,
            tool_drag: ToolDrag::default(),
            state: State {
                folds,
                ..State::new()
            },
            said: String::new(),
            focused: None,
            pane_rects: HashMap::new(),
            double_shift: DoubleShift::default(),
            layout,
            prw,
            checking: None,
            reading: None,
            changes,
            reread: false,
            tray: None,
            panel_window: PanelWindow::default(),
            presence: Presence::default(),
            shell: None,
            refusal: None,
            hosts: WindowHosts::default(),
            root_focused: true,
            #[cfg(feature = "dev")]
            profiler: Profiler::new(profile),
        };
        app.read_my_prs();
        app.state.welcome.read(&*app.prw);
        app.state.settings.keys.read(&*app.prw);
        app.state.settings.appearance.read(&*app.prw);
        app
    }

    pub fn with_tray(mut self, tray: Tray) -> Self {
        self.tray = Some(tray);
        self
    }

    pub fn with_shell(mut self, shell: Shell) -> Self {
        self.shell = Some(shell);
        self.state.settings.tools.uninstall.in_app = true;
        self
    }

    pub fn with_refusal(mut self, refusal: Refusal) -> Self {
        self.refusal = Some(refusal);
        self
    }

    pub fn start_hidden(mut self) -> Self {
        self.presence = Presence::hidden_at_start();
        self
    }

    pub fn heard_to(&self) -> Option<std::sync::mpsc::Sender<Heard>> {
        self.shell.as_ref().map(Shell::heard_to)
    }

    pub fn is_hidden(&self) -> bool {
        self.presence.is_hidden()
    }

    pub fn open_whats_new(&mut self, version: &str) {
        self.state.whats_new = Some(WhatsNewState::open(version, &*self.prw));
    }

    pub fn keep_look(&mut self, look: crate::appearance::Appearance) {
        self.state.settings.appearance.keep(look, &*self.prw);
    }

    pub fn knocks(&self) -> std::sync::mpsc::Sender<crate::presence::Knock> {
        self.presence.knocks()
    }

    pub fn show(&mut self, ui: &mut Ui) {
        #[cfg(feature = "dev")]
        self.profiler.new_frame();
        crate::profile_fn!();
        let quit_knocked = self.presence.frame(ui.ctx());
        if let Some(refusal) = &self.refusal {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
            if refusal.show(ui.ctx()) || quit_knocked {
                self.presence.quit(ui.ctx());
            }
            return;
        }
        self.poll_shell(ui.ctx());
        if quit_knocked {
            let now = ui.ctx().input(|i| i.time);
            self.menu_chose(Choice::Quit, ui.ctx(), now);
        }
        if self.presence.is_hidden() {
            self.close_windows();
            let now = ui.ctx().input(|i| i.time);
            self.poll_panel(ui.ctx(), now);
            self.schedule_panel(ui.ctx(), now);
            return;
        }
        self.state.settings.appearance.apply(ui.ctx());
        let now = ui.ctx().input(|i| i.time);
        self.poll_changes();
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
        self.take_back_focus(ui.ctx());
        let doubled = Keys::double_shift(ui.ctx(), &mut self.double_shift);
        if !self.state.settings.keys.is_recording() && self.state.search.is_none() {
            #[cfg(feature = "dev")]
            self.profiler.press(ui.ctx());
            if doubled {
                self.open_search(Scope::All);
            }
            for act in Keys::pressed(ui.ctx(), &self.state.settings.keys.table) {
                self.act(act);
            }
        }
        self.tool_drag.begin_frame();
        let mut bars = Bars { app: self };
        bars.top(ui);
        bars.notices(ui);
        bars.status(ui);
        bars.left_icons(ui);
        bars.right_icons(ui);
        self.drop_tool(ui);
        self.frame_ui(ui);
        if std::mem::take(&mut self.hosts.raise_main) {
            self.presence.show(ui.ctx());
        }
        self.schedule_repaint(ui.ctx());
        if !ui.input(|i| i.pointer.any_down()) {
            self.keep_layout();
        }
        #[cfg(feature = "dev")]
        self.profiler.show(ui.ctx());
    }

    fn drop_tool(&mut self, ui: &Ui) {
        let area = ui.available_rect_before_wrap();
        let frame = &self.frame;
        let held = self.tool_drag.held();
        let zone = |slot: Slot| {
            let shown = |other: Slot| {
                other == slot
                    || (frame.slot(other).open.is_some() && frame.slot(other).open != held)
            };
            frame.sizes.zone(slot, area, shown)
        };
        if let Some((tool, slot, at)) = self.tool_drag.frame(ui.ctx(), zone) {
            self.frame.move_tool(tool, slot, at);
        }
    }

    fn take_back_focus(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.viewport().focused) != Some(false);
        if focused
            && !self.root_focused
            && self.focused.is_some_and(|pane| pane.standalone().is_some())
        {
            self.focused = None;
        }
        self.root_focused = focused;
    }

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

    fn open_search(&mut self, scope: Scope) {
        self.hosts.search = self.focused.and_then(Pane::standalone);
        self.state.search = Some(Search::new(scope));
    }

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

    fn open_setting(&mut self, section: Section) {
        self.state.settings.section = section;
        self.focus_pane(Pane::Settings);
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    fn check_now(&mut self) {
        if self.is_checking() {
            return;
        }
        self.said = "Checking…".into();
        self.checking = Some(self.prw.check_now());
    }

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

    pub fn read_my_prs(&mut self) {
        if self.reading.is_some() {
            return;
        }
        self.ask_my_prs();
    }

    fn ask_my_prs(&mut self) {
        self.reading = Some(self.prw.my_prs());
        if self.on_screen(Pane::Welcome) || self.state.welcome.awaits_first_answer() {
            self.state.welcome.read(&*self.prw);
        }
        let shown = self.on_screen(Pane::Errors);
        self.state.errors.read_round(&*self.prw, shown);
        self.state.sessions.read_round(&*self.prw);
        self.state.queue.read_round(&*self.prw);
        self.state.update.read_round(&*self.prw);
        self.read_merged_and_recent();
    }

    fn read_my_prs_fresh(&mut self) {
        if self.reading.is_some() {
            self.reread = true;
            return;
        }
        self.reread = false;
        self.ask_my_prs();
    }

    fn poll_read(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if let Some(answer) = &self.reading {
            let landed = match answer.try_recv() {
                Ok(Ok(data)) => {
                    let signed_in = data.jira_signed_in;
                    self.state.my_prs = Some(data);
                    self.state.read_failed = None;
                    self.state.read_at = Some(now);
                    self.reading = None;
                    self.set_jira_signed_in(signed_in);
                    self.state.settings.keys.read_unloaded(&*self.prw);
                    true
                }
                Ok(Err(why)) => {
                    self.state.read_failed = Some(why);
                    self.state.read_at = Some(now);
                    self.reading = None;
                    false
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.state.read_failed = Some("Reading My PRs ended without an answer".into());
                    self.state.read_at = Some(now);
                    self.reading = None;
                    false
                }
            };
            if std::mem::take(&mut self.reread) {
                self.ask_my_prs();
            } else if landed {
                self.state.pending.listed(Listed::MyPrs);
            }
            return;
        }
        match self.state.read_at {
            Some(at) if REFRESH_EVERY - (now - at) > 0.0 => {}
            _ => self.read_my_prs(),
        }
    }

    fn set_jira_signed_in(&mut self, signed_in: bool) -> bool {
        if !signed_in {
            self.close_pane(Pane::Tickets);
        }
        self.state.set_jira_signed_in(signed_in)
    }

    fn poll_tickets(&mut self, now: f64) {
        let landed = self.state.tickets.poll(&*self.prw, now);
        if landed && !self.state.tickets.is_reading() {
            self.state.pending.listed(Listed::Tickets);
        }
        if self.state.jira_signed_in {
            self.state.tickets.read_when_due(&*self.prw, now);
        }
        let shown = self.on_screen(Pane::Tickets);
        self.state.tickets.poll_chats(&*self.prw, now, shown);
    }

    fn poll_errors(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Errors);
        self.state.errors.opened(&*self.prw, shown);
        if let Some(words) = self.state.errors.poll(&*self.prw, now) {
            self.said = words;
        }
    }

    pub fn on_screen(&self, pane: Pane) -> bool {
        self.frame.on_screen(pane)
    }

    pub fn pane_rect(&self, pane: Pane) -> Option<Rect> {
        self.pane_rects.get(&pane).copied()
    }

    fn activity_tab_shown(&self) -> bool {
        self.on_screen(Pane::Activity)
    }

    fn poll_activity(&mut self) {
        let tab = self.activity_tab_shown();
        self.state.activity.opened(&*self.prw, tab);
        self.state.activity.poll(&*self.prw);
    }

    fn poll_logs(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Logs);
        self.state.logs.poll(&*self.prw, now, shown);
    }

    fn poll_sessions(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Sessions);
        if self.state.sessions.poll(&*self.prw, now, shown) {
            self.state.pending.listed(Listed::Sessions);
        }
    }

    fn poll_reviews(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Reviews);
        if self.state.reviews.poll(&*self.prw, now, shown) {
            self.state.pending.listed(Listed::Reviews);
        }
    }

    fn poll_changes(&mut self) {
        let mut changed = false;
        let mut disconnected = false;
        if let Some(changes) = &self.changes {
            loop {
                match changes.try_recv() {
                    Ok(()) => changed = true,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.changes = None;
        }
        if changed {
            if self.on_screen(Pane::Reviews) {
                self.state.reviews.refresh(&*self.prw);
            }
            if self.on_screen(Pane::List) || self.on_screen(Pane::Detail) {
                self.read_my_prs_fresh();
            }
        }
    }

    fn poll_queue(&mut self) {
        let shown = self.on_screen(Pane::Queue);
        self.state.queue.opened(&*self.prw, shown);
        if self.state.queue.poll(&*self.prw) {
            self.state.pending.listed(Listed::Queue);
        }
    }

    fn poll_panel(&mut self, ctx: &Context, now: f64) {
        crate::profile_fn!();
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
                    login_on: self.shell.as_mut().and_then(|shell| shell.login_is_on(now)),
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
        self.sync_app_menu(ctx);
        self.run_menu_actions(ctx);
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

    fn main_shown(&self, ctx: &Context) -> bool {
        !self.presence.is_hidden() && ctx.input(|i| i.viewport().minimized) != Some(true)
    }

    fn sync_app_menu(&mut self, ctx: &Context) {
        crate::profile_fn!();
        let menu = AppMenu::build(&self.frame, self.state.jira_signed_in, self.main_shown(ctx));
        if let Some(tray) = &mut self.tray {
            tray.set_app_menu(menu);
        }
    }

    fn run_menu_actions(&mut self, ctx: &Context) {
        let actions = self
            .tray
            .as_ref()
            .map(Tray::menu_actions)
            .unwrap_or_default();
        if actions.is_empty() {
            return;
        }
        let stuck = !self.main_shown(ctx);
        for action in actions {
            let standalone = match action {
                MenuAction::Settings | MenuAction::Welcome => true,
                MenuAction::Show(pane) => pane.standalone().is_some(),
                MenuAction::ResetLayout => false,
            };
            if stuck || !standalone {
                self.presence.show(ctx);
            }
            self.menu_action(action);
        }
        ctx.request_repaint();
    }

    pub fn panel_go(&mut self, go: PanelGo, ctx: &Context, now: f64) {
        if let Some(outside) = self.state.panel.go(go, &*self.prw) {
            self.panel_outside(outside, ctx, now);
        }
    }

    fn close_panel(&mut self, now: f64) {
        self.state.panel.close();
        self.panel_window.closed(now);
    }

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

    fn quit(&mut self, ctx: &Context, now: f64) {
        let Some(shell) = &mut self.shell else {
            return self.presence.quit(ctx);
        };
        if shell.is_uninstalled() {
            return self.presence.quit(ctx);
        }
        shell.quit(now);
        self.close_panel(now);
        self.presence.hide(ctx);
        if let Some(tray) = &mut self.tray {
            tray.remove();
        }
        ctx.request_repaint();
    }

    fn uninstalled(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.uninstalled();
            self.presence.close_ends_the_app();
        }
    }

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

    fn schedule_panel(&self, ctx: &Context, now: f64) {
        if self.state.panel.open {
            ctx.request_repaint_after(POLL_EVERY);
        } else if let Some(wait) = self.state.panel.next_wait(now) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
    }

    fn poll_usage(&mut self) {
        let shown = self.on_screen(Pane::Usage);
        self.state.usage.opened(&*self.prw, shown);
        self.state.usage.poll(&*self.prw);
    }

    fn merged_shown(&self) -> bool {
        self.on_screen(Pane::List) || self.on_screen(Pane::Reviews)
    }

    fn poll_merged(&mut self) {
        let shown = self.merged_shown();
        let repo = self.state.repo_filter.clone();
        if let Some(words) = self.state.merged.poll(&*self.prw, shown, repo.as_deref()) {
            self.said = words;
        }
    }

    fn poll_recent(&mut self) {
        let shown = self.on_screen(Pane::Recent);
        let repo = self.state.repo_filter.clone();
        self.state.recent.opened(&*self.prw, shown, repo.as_deref());
        self.state.recent.poll(&*self.prw);
    }

    fn read_merged_and_recent(&mut self) {
        let repo = self.state.repo_filter.clone();
        if self.merged_shown() {
            self.state.merged.read(&*self.prw, repo.as_deref());
        }
        if self.on_screen(Pane::Recent) {
            self.state.recent.read(&*self.prw);
        }
    }

    fn merged_go(&mut self, go: MergedGo) {
        let (prw, merged) = (&*self.prw, &mut self.state.merged);
        match go {
            MergedGo::Remove(key) => merged.remove(prw, &key),
            MergedGo::Clear(which) => merged.clear(prw, which),
            MergedGo::Branch(key) => merged.ask_branch(&key),
            MergedGo::Branches(which) => merged.ask_branches(which),
        }
    }

    fn recent_go(&mut self, go: Option<RecentGo>) {
        match go {
            Some(RecentGo::Page(page)) => self.state.recent.page(&*self.prw, page),
            Some(RecentGo::Update) => self.state.update.open(),
            None => {}
        }
    }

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

    fn reviews_go(&mut self, go: Option<ReviewsGo>, ctx: &Context) {
        match go {
            Some(ReviewsGo::Refresh) => self.state.reviews.refresh(&*self.prw),
            Some(ReviewsGo::CheckNow) => self.act(Act::CheckNow),
            Some(ReviewsGo::Open { key }) => self.state.reviews.flip_open(&key),
            Some(ReviewsGo::Checks { key }) => self.state.reviews.flip_checks(&key),
            Some(ReviewsGo::Card(action)) => self.send_card_action(action),
            Some(ReviewsGo::ReviewNow { key, repo, number }) => {
                self.state.reviews.now.forget(&key);
                self.send_card_action(CardAction::ReviewNow { key, repo, number });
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
            None => {}
        }
    }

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

    pub fn open_chat(&mut self, using: ChatUse) {
        self.state.chat.open(&*self.prw, using);
        self.focus_pane(Pane::Chat);
    }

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
                if !self.frame.on_screen(Pane::Draft) {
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

    fn errors_ask(&mut self, ask: Option<ErrorsAsk>) {
        match ask {
            Some(ErrorsAsk::Copied) => self.said = "Copied the details".into(),
            Some(ask) => self.state.errors.ask(&*self.prw, ask),
            None => {}
        }
    }

    fn schedule_repaint(&mut self, ctx: &Context) {
        if self.state.pending.take_fresh() {
            ctx.request_repaint();
        }
        if self.state.panel.open {
            ctx.request_repaint_after(POLL_EVERY);
        }
        let now = ctx.input(|i| i.time);
        let my_prs_wait = self
            .state
            .read_at
            .filter(|_| self.reading.is_none())
            .map(|at| (REFRESH_EVERY - (now - at)).max(0.0));
        let waits = [
            self.state.panel.next_wait(now),
            self.state.settings.next_sign_in_wait(now),
            self.state.errors.next_wait(now),
            self.state.logs.next_wait(now, self.on_screen(Pane::Logs)),
            self.state
                .sessions
                .next_wait(now, self.on_screen(Pane::Sessions)),
            self.state
                .reviews
                .next_wait(now, self.on_screen(Pane::Reviews)),
            self.state
                .chat
                .next_wait(now, self.on_screen(Pane::Chat), self.on_screen(Pane::Draft)),
            self.state
                .settings
                .next_tool_wait(now)
                .filter(|_| self.on_screen(Pane::Settings)),
            my_prs_wait,
        ];
        if let Some(soonest) = waits.into_iter().flatten().reduce(f64::min) {
            ctx.request_repaint_after(Duration::from_secs_f64(soonest));
        }
    }

    fn send_card_action(&mut self, action: CardAction) {
        let prw = &*self.prw;
        self.state.pending.press(action, |action| action.send(prw));
    }

    fn poll_actions(&mut self) {
        let mut refresh = false;
        let mut ticket_pressed = false;
        let mut reviews_pressed = false;
        let mut queue_pressed = false;
        let mut sessions_pressed = false;
        let mut review_now_pressed = false;
        for Ended { action, result } in self.state.pending.poll() {
            refresh = true;
            ticket_pressed |= matches!(action, CardAction::Ticket { .. });
            reviews_pressed |= matches!(
                action,
                CardAction::Approve { .. }
                    | CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
            );
            queue_pressed |= matches!(
                action,
                CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
                    | CardAction::Queue { .. }
            );
            sessions_pressed |= matches!(action, CardAction::Session { .. });
            review_now_pressed |= matches!(action, CardAction::ReviewNow { .. });
            match result {
                Ok(pending::Heard::Words(words)) => {
                    if !words.is_empty() {
                        self.said = words;
                    }
                }
                Ok(pending::Heard::Busy(question)) => match question.kept.clone() {
                    Some(how) => {
                        if let Some(press) = question.answer(&how, false) {
                            self.send_card_action(press);
                        }
                    }
                    None => self.state.busy = Some(BusyAsk::new(*question)),
                },
                Ok(pending::Heard::Raise(ask)) => self.state.queue.raising = Some(*ask),
                Err(why) => match &action {
                    CardAction::ReviewNow { key, .. } => {
                        for (control, target) in action.keys() {
                            self.state.pending.clear_reasons(&control, &[target]);
                        }
                        self.state.reviews.now.refuse(key, why);
                    }
                    CardAction::Ticket {
                        key,
                        press: TicketPress::Answer { text },
                        ..
                    } => {
                        self.state.tickets.asks.unsent(key, text, why.clone());
                        self.said = why;
                    }
                    CardAction::Queue { .. } => {}
                    CardAction::AutoFix { .. }
                    | CardAction::AutoPush { .. }
                    | CardAction::Press { .. }
                    | CardAction::Start { .. }
                    | CardAction::Approve { .. }
                    | CardAction::Session { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
                    | CardAction::Ticket { .. }
                    | CardAction::Mine { .. }
                    | CardAction::RepoAutoReview { .. } => self.said = why,
                },
            }
        }
        if sessions_pressed {
            self.state.sessions.refresh(&*self.prw);
        }
        if refresh {
            self.read_my_prs_fresh();
        }
        if ticket_pressed {
            self.state.tickets.read_after_press(&*self.prw);
        }
        if queue_pressed {
            self.state.queue.read_after_press(&*self.prw);
        }
        if review_now_pressed {
            self.state.reviews.read_after_press(&*self.prw);
        }
        if reviews_pressed && self.on_screen(Pane::Reviews) {
            self.state.reviews.refresh(&*self.prw);
        }
    }

    fn ordered_panes(&self) -> Vec<Pane> {
        let mut panes: Vec<Pane> = MainView::shown(self.state.jira_signed_in)
            .iter()
            .map(|view| view.pane())
            .collect();
        for slot in Slot::ALL {
            for tool in &self.frame.slot(slot).tools {
                panes.push(tool.pane());
            }
        }
        panes
    }

    fn nth_tab(&mut self, n: u8) {
        let at = usize::from(n).checked_sub(1);
        if let Some(pane) = at.and_then(|at| self.ordered_panes().get(at).copied()) {
            self.focus_pane(pane);
        }
    }

    fn next_tab(&mut self) {
        if let Some(tool) = self.focused.and_then(Pane::tool) {
            if let Some(slot) = self.frame.slot_of(tool) {
                let tools = &self.frame.slot(slot).tools;
                if tools.len() > 1 {
                    let at = tools.iter().position(|t| *t == tool).unwrap_or(0);
                    let next = tools[(at + 1) % tools.len()];
                    self.focus_pane(next.pane());
                    return;
                }
            }
        }
        let views = MainView::shown(self.state.jira_signed_in);
        let at = views
            .iter()
            .position(|v| *v == self.frame.view)
            .unwrap_or(0);
        let next = views[(at + 1) % views.len()];
        self.set_view(next);
    }

    pub fn set_view(&mut self, view: MainView) {
        self.frame.set_view(view);
        self.focused = Some(view.pane());
    }

    pub fn toggle_tool(&mut self, tool: Tool) {
        self.frame.toggle_tool(tool);
        if self.on_screen(tool.pane()) {
            self.focused = Some(tool.pane());
        } else if self.focused == Some(tool.pane()) {
            self.focused = None;
        }
    }

    pub fn reset_layout(&mut self) {
        self.close_windows();
        self.frame = FrameLayout::default();
    }

    pub fn keep_layout(&mut self) {
        crate::profile_fn!();
        self.layout.keep(&self.frame, &self.state.folds);
    }

    pub fn menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::Settings => self.focus_pane(Pane::Settings),
            MenuAction::ResetLayout => self.reset_layout(),
            MenuAction::Show(pane) => self.focus_pane(pane),
            MenuAction::Welcome => self.show_welcome(),
        }
    }

    pub fn focus_pane(&mut self, pane: Pane) {
        if pane.standalone().is_none() && self.focused.and_then(Pane::standalone).is_some() {
            self.hosts.raise_main = true;
        }
        self.frame.focus_pane(pane);
        self.focused = Some(pane);
        if let Some(window) = pane.standalone() {
            self.hosts.focus = Some(window);
        }
    }

    pub fn show_welcome(&mut self) {
        self.focus_pane(Pane::Welcome);
        self.state.welcome.read_by_hand(&*self.prw);
    }

    fn go(&mut self, go: Option<Go>) {
        match go {
            Some(Go::Settings(section)) => self.open_setting(section),
            Some(Go::AddRepo) => {
                self.hosts.add_repo = Some(Standalone::Welcome);
                self.state.add_repo.get_or_insert_with(AddRepo::new);
            }
            None => {}
        }
    }

    pub fn close_pane(&mut self, pane: Pane) {
        self.frame.close_pane(pane);
        if self.focused == Some(pane) {
            self.focused = None;
        }
        if let Some(window) = pane.standalone() {
            self.hosts.closed(window, &mut self.state.add_repo);
        }
    }

    fn close_windows(&mut self) {
        for window in self.frame.windows.clone() {
            self.close_pane(window.pane());
        }
    }

    fn clip_slot(ui: &mut Ui, look: &mut Look<'_>, tool: Tool) {
        let rect = ui.max_rect();
        ui.allocate_rect(rect, egui::Sense::hover());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.shrink_clip_rect(rect);
        look.tool_slot(&mut child, tool);
    }

    pub fn frame_ui(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        self.state.settings.begin_frame();
        self.pane_rects.clear();
        let left_open = self.frame.left_top.open;
        let right_open = self.frame.right_top.open;
        let bottom_left = self.frame.left_bottom.open;
        let bottom_right = self.frame.right_bottom.open;
        let middle = self.frame.middle_pane();
        let t = theme::tokens(ui.ctx());
        let mut look = Look {
            state: &mut self.state,
            focused: &mut self.focused,
            pane_rects: &mut self.pane_rects,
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
        };
        let sizes = self.frame.sizes;
        let mut seen = sizes;
        if bottom_left.is_some() || bottom_right.is_some() {
            let max_bottom = PanelSizes::bottom_limit(ui.available_height());
            let wanted = sizes.bottom_fit(ui.available_height());
            let grip = PanelGrip::tall(ui, "slot_bottom", wanted);
            grip.hold(ui);
            let bottom = Panel::bottom("slot_bottom")
                .resizable(true)
                .default_size(wanted)
                .size_range(theme::BOTTOM_MIN..=max_bottom)
                .frame(Frame::new().fill(t.bg))
                .show(ui, |ui| match (bottom_left, bottom_right) {
                    (Some(left), Some(right)) => {
                        let max_half = PanelSizes::half_limit(ui.available_width());
                        let wanted = sizes.half_fit(ui.available_width());
                        let half_grip = PanelGrip::wide(ui, "slot_left_bottom", wanted);
                        half_grip.hold(ui);
                        let half = Panel::left("slot_left_bottom")
                            .resizable(true)
                            .default_size(wanted)
                            .size_range(theme::SIDE_MIN..=max_half)
                            .frame(Frame::new().fill(t.bg))
                            .show(ui, |ui| look.tool_slot(ui, left));
                        egui::CentralPanel::default()
                            .frame(Frame::new().fill(t.bg))
                            .show(ui, |ui| look.tool_slot(ui, right));
                        Some(half_grip.kept(sizes.bottom_left, half.response.rect.width()))
                    }
                    (Some(tool), None) | (None, Some(tool)) => {
                        look.tool_slot(ui, tool);
                        None
                    }
                    (None, None) => None,
                });
            seen.bottom = grip.kept(sizes.bottom, bottom.response.rect.height());
            if let Some(half) = bottom.inner {
                seen.bottom_left = half;
            }
        }
        let width = ui.available_width();
        let max_side = PanelSizes::side_limit(width);
        if let Some(tool) = left_open {
            let fill = if tool == Tool::Repos { t.side } else { t.bg };
            let wanted = sizes.left_fit(width);
            let grip = PanelGrip::wide(ui, "slot_left_top", wanted);
            grip.hold(ui);
            let left = Panel::left("slot_left_top")
                .resizable(true)
                .default_size(wanted)
                .size_range(theme::SIDE_MIN..=max_side)
                .frame(Frame::new().fill(fill))
                .show(ui, |ui| Self::clip_slot(ui, &mut look, tool));
            seen.left = grip.kept(sizes.left, left.response.rect.width());
        }
        if let Some(tool) = right_open {
            let fill = if tool == Tool::Repos { t.side } else { t.bg };
            let wanted = sizes.right_fit(width);
            let grip = PanelGrip::wide(ui, "slot_right_top", wanted);
            grip.hold(ui);
            let right = Panel::right("slot_right_top")
                .resizable(true)
                .default_size(wanted)
                .size_range(theme::SIDE_MIN..=max_side)
                .frame(Frame::new().fill(fill))
                .show(ui, |ui| Self::clip_slot(ui, &mut look, tool));
            seen.right = grip.kept(sizes.right, right.response.rect.width());
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg))
            .show(ui, |ui| look.draw(ui, middle));
        let drawn = self
            .hosts
            .draw(ui.ctx(), &mut self.frame.windows, &*self.prw, &mut look);
        let (action, card_action, mut settings_asks, go, tickets_read) = (
            look.action,
            look.card_action,
            look.settings_asks,
            look.go,
            look.tickets_read,
        );
        let errors_ask = look.errors_ask;
        let (activity_go, logs_go, sessions_go) =
            (look.activity_go, look.logs_go, look.sessions_go);
        let (reviews_go, queue_go, usage_go) = (look.reviews_go, look.queue_go, look.usage_go);
        let (recent_go, chat_go) = (look.recent_go, look.chat_go);
        if self.on_screen(Pane::Reviews) {
            if let Some(reviews) = &self.state.reviews.answer {
                let prw = &*self.prw;
                self.state
                    .draw_lag
                    .record(reviews, prw_core::clock::now(), |key, state, gap| {
                        prw.draw_lag(key, state, gap)
                    });
            }
        }
        self.frame.sizes = seen;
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
        if let Some(read) = tickets_read {
            self.state.tickets.read(&*self.prw, read);
        }
        self.state.settings.finish_frame(&mut settings_asks);
        for ask in settings_asks {
            if ask == SettingsAsk::Tool(ToolAsk::OpenAddRepo) {
                self.hosts.add_repo = Some(Standalone::Settings);
                self.state.add_repo.get_or_insert_with(AddRepo::new);
                continue;
            }
            self.state.settings.send(ask, &*self.prw);
        }
        self.hosts.keep_only(&self.frame.windows);
        if drawn.doubled {
            self.open_search(Scope::All);
        }
        for act in drawn.acts {
            self.act(act);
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
            self.state.pending.clear_reasons(&Control::Rebase, &keys);
            self.state.rebase.ask(&*self.prw, keys);
        }
        if let Some(refused) = self.state.rebase.poll(&mut self.state.asking) {
            let mut said = Vec::new();
            for (key, why) in refused {
                self.state.pending.fail(&[(Control::Rebase, key)], &why);
                if !said.contains(&why) {
                    said.push(why);
                }
            }
            self.said = said.join("; ");
        }
        let answered = Ask::show(ui.ctx(), &mut self.state.asking);
        let waited = WaitForm::show(ui.ctx(), &mut self.state.wait_form);
        ScreenDialog::show(ui.ctx(), &mut self.state.sessions.screen, &*self.prw);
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
        if let Some(action) = RaiseDialog::show(ui.ctx(), &mut self.state.queue.raising) {
            self.send_card_action(action);
        }
        MergedAsk::show(ui.ctx(), &mut self.state.merged, &*self.prw);
        let added = drawn.added.or_else(|| {
            if self.hosts.add_repo.is_none() {
                AddRepo::show(ui.ctx(), &mut self.state.add_repo, &*self.prw)
            } else {
                None
            }
        });
        if let Some(words) = added {
            self.said = words;
            self.state.settings.tools.repos.reread(&*self.prw);
            self.read_my_prs_fresh();
        }
        let found = drawn.found.or_else(|| {
            if self.hosts.search.is_some() {
                return None;
            }
            let sources = Sources::new(
                &self.state.settings.keys.table,
                self.state.my_prs.as_ref(),
                self.state.read_at,
                self.state.jira_signed_in,
            );
            Search::show(ui.ctx(), &mut self.state.search, &sources, &*self.prw)
        });
        if let Some(found) = found {
            self.open_found(found);
        }
        match action {
            Some(ListAction::Refresh) => self.read_my_prs(),
            Some(ListAction::CheckNow) => self.act(Act::CheckNow),
            Some(ListAction::Merged(go)) => self.merged_go(go),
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
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.sync_app_menu(ctx);
        self.run_menu_actions(ctx);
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
