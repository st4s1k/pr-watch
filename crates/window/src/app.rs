use crate::activity::ActivityGo;
use crate::addrepo::{AddRepo, Picked};
use crate::appmenu::AppMenu;
use crate::ask::Ask;
use crate::asked::Asked;
use crate::bars::Bars;
use crate::busyask::BusyAsk;
use crate::chatbox::ChatBox;
use crate::chatpane::ChatGo;
use crate::chatstate::{ChatEvent, ChatUse};
use crate::desk::{Desk, NoDesk};
use crate::did::DidView;
use crate::diddialog::DidDialog;
use crate::draftrow::DraftGo;
use crate::errors::{ErrorsAsk, Reveal};
use crate::expand::ExpandView;
use crate::expanddialog::ExpandDialog;
use crate::folds::Folds;
use crate::framelayout::FrameLayout;
use crate::frames::Frames;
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
use crate::modalhost::ModalHost;
use crate::myprs::MyPrs;
use crate::pane::Pane;
use crate::panelstate::{Outside, PanelGo};
use crate::panelwindow::PanelWindow;
use crate::pending::{self, Control, Ended, Listed};
use crate::presence::Presence;
#[cfg(feature = "dev")]
use crate::profile::Profiler;
use crate::prw::{CardAction, Prw};
use crate::queue::QueueOpens;
use crate::queuepane::QueueGo;
use crate::raisedialog::RaiseDialog;
use crate::recentpane::RecentGo;
use crate::refusal::Refusal;
use crate::reviewask::ReviewAsk;
use crate::reviewspane::ReviewsGo;
use crate::rowactions::Show;
use crate::said::{Press, Said};
use crate::screendialog::ScreenDialog;
use crate::search::{Found, Scope, Search, Sources};
use crate::sessions::Watch;
use crate::sessionspane::SessionsGo;
use crate::settings::{Section, SettingsAsk};
use crate::shell::{Shell, Told};
use crate::shutdownask::ShutdownAsk;
use crate::slot::Slot;
use crate::slotpanels::SlotPanels;
use crate::stages::{StagesView, REVIEW, TICKET};
use crate::stagesdialog::StagesDialog;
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
#[cfg(feature = "dev")]
use crate::windowhosts::WindowHosts;
use eframe::egui::{self, Context, Rect, Ui};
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
    pub said: Said,
    focused: Option<Pane>,
    pane_rects: HashMap<Pane, Rect>,
    double_shift: DoubleShift,
    layout: Layout,
    prw: Box<dyn Prw>,
    checking: Option<Receiver<Result<String, String>>>,
    reading: Option<Receiver<Result<MyPrs, String>>>,
    changes: Option<Receiver<()>>,
    reread: bool,
    tray: Option<Tray>,
    desk: Box<dyn Desk>,
    panel_window: PanelWindow,
    presence: Presence,
    quit_reason: Option<&'static str>,
    shell: Option<Shell>,
    refusal: Option<Refusal>,
    timing: Frames,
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
            said: Said::default(),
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
            desk: Box::new(NoDesk),
            panel_window: PanelWindow::default(),
            presence: Presence::default(),
            quit_reason: None,
            shell: None,
            refusal: None,
            timing: Frames::default(),
            #[cfg(feature = "dev")]
            profiler: Profiler::new(profile),
        };
        app.read_my_prs();
        app.state.welcome.read(&*app.prw);
        app.state.settings.keys.read(&*app.prw);
        app.state.settings.appearance.read(&*app.prw);
        app
    }

    #[must_use]
    pub fn with_tray(mut self, tray: Tray) -> Self {
        self.tray = Some(tray);
        self
    }

    #[must_use]
    pub fn with_desk(mut self, desk: Box<dyn Desk>) -> Self {
        self.desk = desk;
        self
    }

    #[must_use]
    pub fn with_shell(mut self, shell: Shell) -> Self {
        self.shell = Some(shell);
        self.state.settings.tools.uninstall.in_app = true;
        self
    }

    #[must_use]
    pub fn with_refusal(mut self, refusal: Refusal) -> Self {
        self.refusal = Some(refusal);
        self
    }

    #[must_use]
    pub fn start_hidden(mut self) -> Self {
        self.presence = Presence::hidden_at_start();
        self
    }

    pub fn heard_to(&self) -> Option<std::sync::mpsc::SyncSender<Heard>> {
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

    pub fn knocks(&self) -> std::sync::mpsc::SyncSender<crate::presence::Knock> {
        self.presence.knocks()
    }

    pub fn show(&mut self, ui: &mut Ui) {
        #[cfg(feature = "dev")]
        self.profiler.new_frame();
        crate::profile_fn!();
        let quit_knocked = self.timed("presence", |app| app.presence.frame(ui.ctx()));
        if let Some(refusal) = &self.refusal {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
            if refusal.show(ui.ctx()) || quit_knocked.is_some() {
                self.presence.quit(ui.ctx());
            }
            return;
        }
        self.timed("poll_shell", |app| app.poll_shell(ui.ctx()));
        #[cfg(feature = "dev")]
        self.timed("dev_panes", |app| {
            app.state.dev_panes.tick(ui.ctx());
            if app.state.dev_panes.wants_quit() {
                if let Some(shell) = &mut app.shell {
                    shell.leave_alone();
                }
                app.presence.quit(ui.ctx());
            }
        });
        if let Some(reason) = quit_knocked {
            self.timed("quit", |app| {
                app.quit_reason = Some(reason);
                let now = ui.ctx().input(|i| i.time);
                app.menu_chose(Choice::Quit, ui.ctx(), now);
            });
        }
        if self.presence.is_hidden() {
            self.timed("close_windows", Self::close_windows);
            let now = ui.ctx().input(|i| i.time);
            self.timed("poll_panel", |app| app.poll_panel(ui.ctx(), now));
            self.schedule_panel(ui.ctx(), now);
            return;
        }
        self.timed("appearance", |app| {
            app.state.settings.appearance.apply(ui.ctx());
        });
        let now = ui.ctx().input(|i| i.time);
        self.timed("poll_changes", Self::poll_changes);
        self.timed("poll_check", Self::poll_check);
        self.timed("poll_actions", Self::poll_actions);
        self.timed("poll_read", |app| app.poll_read(ui.ctx()));
        self.timed("poll_tickets", |app| app.poll_tickets(now));
        self.timed("poll_errors", |app| app.poll_errors(now));
        self.timed("poll_activity", Self::poll_activity);
        self.timed("poll_logs", |app| app.poll_logs(now));
        self.timed("poll_sessions", |app| app.poll_sessions(now));
        self.timed("poll_reviews", |app| app.poll_reviews(now));
        self.timed("poll_queue", Self::poll_queue);
        self.timed("poll_usage", Self::poll_usage);
        self.timed("poll_merged", Self::poll_merged);
        self.timed("poll_history", |app| app.state.history.poll(&*app.prw));
        self.timed("poll_recent", Self::poll_recent);
        self.timed("poll_chat", |app| app.poll_chat(now));
        self.timed("poll_update", |app| app.state.update.poll(&*app.prw));
        if let Some(bundle) = self.state.update.take_switch_to() {
            self.switch_app(&bundle, ui.ctx());
        }
        self.timed("poll_panel", |app| app.poll_panel(ui.ctx(), now));
        match self.state.welcome.poll() {
            Shown::Open => self.focus_pane(Pane::Welcome),
            Shown::Close => self.close_pane(Pane::Welcome),
            Shown::Keep => {}
        }
        if std::mem::take(&mut self.state.settings.github_tokens.saved) {
            self.state.welcome.read(&*self.prw);
        }
        if self.state.settings.poll(&*self.prw, now) {
            if let Some(accounts) = &self.state.settings.accounts {
                if self.set_jira_signed_in(cfg!(feature = "plus") && accounts.jira.signed_in) {
                    self.read_my_prs_fresh();
                }
            }
        }
        if std::mem::take(&mut self.state.settings.repos_changed) {
            self.read_my_prs_fresh();
        }
        self.timing.step("poll_settings");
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
        if let Some(chat) = self.state.chats.current_mut() {
            ChatBox::copied(ui.ctx(), &mut chat.input, &*self.desk);
        }
        self.state.chats.forget(ui.ctx());
        self.timing.step("keys");
        self.tool_drag.begin_frame();
        let mut bars = Bars { app: self };
        bars.top(ui);
        bars.notices(ui);
        bars.status(ui);
        bars.left_icons(ui);
        bars.right_icons(ui);
        self.timing.step("bars");
        self.timed("drop_tool", |app| app.drop_tool(ui));
        self.frame_ui(ui);
        self.timed("schedule_repaint", |app| app.schedule_repaint(ui.ctx()));
        if !ui.input(|i| i.pointer.any_down()) {
            self.timed("keep_layout", Self::keep_layout);
        }
        #[cfg(feature = "dev")]
        self.profiler.show(ui.ctx());
    }

    fn timed<T>(&mut self, step: &'static str, work: impl FnOnce(&mut Self) -> T) -> T {
        let done = work(self);
        self.timing.step(step);
        done
    }

    fn drop_tool(&mut self, ui: &Ui) {
        let area = ui.available_rect_before_wrap();
        let frame = &self.frame;
        let held = self.tool_drag.held();
        let zone = |slot: Slot| {
            let shown = |other: Slot| {
                other == slot || (frame.open_in(other).is_some() && frame.open_in(other) != held)
            };
            frame.sizes.zone(slot, area, shown)
        };
        if let Some((tool, slot, at)) = self.tool_drag.frame(ui.ctx(), zone) {
            self.frame.move_tool(tool, slot, at);
        }
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::CheckNow => self.check_now(),
            Act::NextTab => self.next_tab(),
            Act::Tab(n) => self.nth_tab(n),
            Act::Search => self.open_search(Scope::All),
            Act::SearchWork => self.open_search(Scope::Work),
            Act::Find => self.open_search(Scope::of_pane(self.focused)),
            Act::Ask => self.ask(),
        }
    }

    pub fn ask(&mut self) {
        self.open_chat(ChatUse::clean());
        if let Some(chat) = self.state.chats.current_mut() {
            chat.focus = true;
        }
    }

    fn open_search(&mut self, scope: Scope) {
        self.state.search = Some(Search::new(scope));
    }

    fn open_found(&mut self, found: Found) {
        match found {
            Found::Action(act) => self.act(act),
            Found::Setting(section) => self.open_setting(section),
            Found::Pr { key, .. } => self.show_mine(key),
            Found::Ticket(line) => {
                self.state.tickets.show_row(line.key);
                self.focus_pane(Pane::Tickets);
            }
        }
    }

    fn show_mine(&mut self, key: String) {
        self.state.selected = Some(key);
        self.focus_pane(Pane::List);
        self.focus_pane(Pane::Detail);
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
        self.said.wait(Press::Check, "Checking…");
        self.checking = Some(self.prw.check_now());
    }

    fn poll_check(&mut self) {
        let Some(answer) = &self.checking else {
            return;
        };
        match answer.try_recv() {
            Ok(result) => {
                self.said.answer(Press::Check, result);
                self.checking = None;
                self.read_my_prs_fresh();
                if self.on_screen(Pane::Reviews) {
                    self.state.reviews.refresh(&*self.prw);
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.said
                    .failed(Press::Check, "Check now ended without an answer".into());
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
        #[cfg(feature = "plus")]
        if self.on_screen(Pane::List) {
            let open = self.state.folds.open(&Folds::history("all"), false);
            self.state.history.read(&*self.prw, open);
        }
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
                    let signed_in = cfg!(feature = "plus") && data.jira_signed_in;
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
        #[cfg(not(feature = "plus"))]
        {
            let _ = now;
            return;
        }
        #[cfg(feature = "plus")]
        {
            let landed = self.state.tickets.poll(&*self.prw, now);
            self.state.tickets.follow_pick(&*self.prw);
            if landed && !self.state.tickets.is_reading() {
                self.state.pending.listed(Listed::Tickets);
            }
            if self.state.jira_signed_in {
                self.state.tickets.read_when_due(&*self.prw, now);
            }
            let shown = self.on_screen(Pane::Tickets);
            self.state.tickets.poll_chats(&*self.prw, now, shown);
        }
    }

    fn poll_errors(&mut self, now: f64) {
        let shown = self.on_screen(Pane::Errors);
        self.state.errors.opened(&*self.prw, shown);
        if let Some(result) = self.state.errors.poll(&*self.prw, now) {
            self.said.answer(Press::Errors, result);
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
        if !self.presence.is_hidden() || self.state.panel.open {
            self.prw.drawn();
        }
        self.state.panel.poll(&*self.prw, now);
        if let Some(bundle) = self.state.panel.take_switch_to() {
            self.switch_app(&bundle, ctx);
        }
        let mut chosen = Vec::new();
        if let Some(tray) = &mut self.tray {
            let ink = if ctx.system_theme() == Some(egui::Theme::Dark) {
                Ink::Light
            } else {
                Ink::Dark
            };
            tray.show(ctx, self.state.panel.shown(ink));
            let menu = TrayMenu {
                answer: self.state.panel.answer.as_ref(),
                lost: self.state.panel.lost.as_deref(),
                checking: self.checking.is_some(),
                login_on: self.shell.as_mut().and_then(|shell| shell.login_is_on(now)),
            };
            #[cfg(feature = "dev")]
            let entries = menu.entries_with_dev(self.state.dev_panes.tray().as_ref());
            #[cfg(not(feature = "dev"))]
            let entries = menu.entries();
            tray.set_menu(entries);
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
        for action in actions {
            if let Some(url) = self.menu_action(action) {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            } else {
                self.presence.show(ctx);
            }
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
            Outside::Settings(section) => {
                self.open_setting(section);
                self.presence.show(ctx);
                self.close_panel(now);
            }
            Outside::Update => {
                self.state.update.open();
                self.presence.show(ctx);
                self.close_panel(now);
            }
            Outside::Quit => {
                let reason = self.quit_reason.take().unwrap_or("tray menu");
                self.quit(ctx, now, reason);
            }
        }
    }

    fn quit(&mut self, ctx: &Context, now: f64, reason: &str) {
        let Some(shell) = &mut self.shell else {
            return self.presence.quit(ctx);
        };
        if shell.is_uninstalled() {
            return self.presence.quit(ctx);
        }
        shell.quit(now, reason);
        self.finish_leaving(ctx, now);
    }

    fn switch_app(&mut self, bundle: &std::path::Path, ctx: &Context) {
        let shown = !self.presence.is_hidden();
        let Some(shell) = &mut self.shell else {
            return;
        };
        shell.switch_to(bundle, shown, "switch to PR Watch Plus");
        self.finish_leaving(ctx, ctx.input(|i| i.time));
    }

    fn finish_leaving(&mut self, ctx: &Context, now: f64) {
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

    fn poll_swap(&mut self, ctx: &Context) {
        let shown = !self.presence.is_hidden();
        let Some(shell) = &mut self.shell else {
            return;
        };
        if shell.swapped(shown) {
            self.presence.quit(ctx);
        } else if shell.is_leaving() {
            ctx.request_repaint_after(POLL_EVERY);
        }
    }

    fn poll_shell(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if self.shell.is_none() {
            return;
        }
        if self.state.settings.tools.uninstall.take_ran() {
            self.uninstalled();
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        let told = shell.poll(now);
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
                    self.show_mine(key);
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
                self.panel_outside(Outside::Pane(Pane::Settings), ctx, now);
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
                self.quit_reason.get_or_insert("tray menu");
                self.panel_go(PanelGo::Quit, ctx, now);
                if self.state.panel.asking.is_some() {
                    self.presence.show(ctx);
                }
            }
            #[cfg(feature = "dev")]
            Choice::DevPauseAll => self
                .state
                .dev_panes
                .tray_choose(ctx, prw_dev::tray::menu::Press::PauseAll),
            #[cfg(feature = "dev")]
            Choice::DevResumeAll => self
                .state
                .dev_panes
                .tray_choose(ctx, prw_dev::tray::menu::Press::ResumeAll),
            #[cfg(feature = "dev")]
            Choice::DevStopNow => {
                self.state
                    .dev_panes
                    .tray_choose(ctx, prw_dev::tray::menu::Press::StopNow);
                self.presence.show(ctx);
            }
            #[cfg(feature = "dev")]
            Choice::DevStopAfter => self
                .state
                .dev_panes
                .tray_choose(ctx, prw_dev::tray::menu::Press::StopAfter),
            #[cfg(feature = "dev")]
            Choice::DevStartAll => self
                .state
                .dev_panes
                .tray_choose(ctx, prw_dev::tray::menu::Press::StartAll),
        }
    }

    fn schedule_panel(&self, ctx: &Context, now: f64) {
        if self.state.panel.open
            || self.state.panel.plus_installing()
            || self.state.update.is_installing()
        {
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
        if let Some(result) = self.state.merged.poll(&*self.prw, shown, repo.as_deref()) {
            self.said.answer(Press::Merged, result);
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
            MergedGo::Hand(key, step, ticked) => merged.tick(prw, &key, step, ticked),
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
            Some(UsageGo::View(view)) => {
                if view != crate::usage::ChartView::Day {
                    usage.day_start = None;
                }
                usage.view = view;
            }
            Some(UsageGo::Source(id)) => {
                usage.source = Some(id);
                usage.day_start = None;
            }
            Some(UsageGo::Day(start)) => {
                usage.day_start = Some(start);
                usage.view = crate::usage::ChartView::Day;
            }
            Some(UsageGo::HoverLine(line)) => usage.lit_line = line,
            Some(UsageGo::Models) | None => {}
        }
    }

    fn reviews_go(&mut self, go: Option<ReviewsGo>, ctx: &Context) {
        match go {
            Some(ReviewsGo::Refresh) => self.state.reviews.refresh(&*self.prw),
            Some(ReviewsGo::CheckNow) => self.act(Act::CheckNow),
            Some(ReviewsGo::Pick { key }) => {
                self.state.reviews.pick(&key);
            }
            Some(ReviewsGo::OpenDetail { key }) => {
                self.state.reviews.pick(&key);
                self.focus_pane(Pane::Detail);
            }
            Some(ReviewsGo::Checks { key }) => self.state.reviews.flip_checks(&key),
            Some(ReviewsGo::Card(action)) => self.send_card_action(action),
            Some(ReviewsGo::AskNow(ask)) => self.state.review_ask = Some(ask),
            Some(ReviewsGo::Copy(prompt)) => ctx.copy_text(prompt),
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
            }) => {
                let pr = repo.parse().map_or_else(
                    |_| prw_types::PrKey::empty(number),
                    |name| prw_types::PrKey::new(name, number),
                );
                self.state.did = Some(DidView::open(&*self.prw, &pr, *panel));
            }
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
                self.focus_pane(Pane::Detail);
            }
            Some(QueueGo::Open {
                key,
                opens: QueueOpens::Mine,
            }) => self.show_mine(key),
            Some(QueueGo::Card(action)) => self.send_card_action(action),
            Some(QueueGo::Copy(prompt)) => ctx.copy_text(prompt),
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
        self.state.chats.open(&*self.prw, using);
        self.focus_pane(Pane::Chat);
    }

    #[cfg(feature = "dev")]
    pub fn open_dev_chat(&mut self) {
        if let Some(at) = self.state.chats.dev_chat_at() {
            self.state.chats.pick(at);
            return self.focus_pane(Pane::Chat);
        }
        let checkout = crate::devpanes::DevPanes::tools_dir()
            .map(|tools| prw_dev::devchat::DevChat::checkout(&tools));
        self.open_chat(ChatUse::dev_chat(checkout.as_deref()));
    }

    #[cfg(feature = "dev")]
    pub fn open_dev_chat_with(&mut self, discuss: &prw_dev::discuss::Discuss) {
        self.open_dev_chat();
        if let Some(chat) = self.state.chats.current_mut() {
            chat.input
                .attach_context(discuss.chip_name(), &discuss.prefill());
            if let Some(home) = std::env::var_os("HOME") {
                if let Some(path) = discuss.picture_path(std::path::Path::new(&home)) {
                    if let Ok(bytes) = std::fs::read(&path) {
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("mockup.png");
                        chat.input.attach_file_once(name, &bytes);
                    }
                }
            }
            chat.focus = true;
        }
    }

    fn poll_chat(&mut self, now: f64) {
        let (chat, draft) = (self.on_screen(Pane::Chat), self.on_screen(Pane::Draft));
        match self.state.chats.poll(&*self.prw, now, chat, draft) {
            Some(ChatEvent::Needed(ask)) => self.state.tickets.asks.open_chat(ask),
            Some(ChatEvent::Seen) => self.state.tickets.chats.refresh(),
            None => {}
        }
        for ask in self.state.tickets.asks.take_opened() {
            self.open_chat(ChatUse::needed(&ask));
        }
        #[cfg(feature = "dev")]
        if let Some(tools) = crate::devpanes::DevPanes::tools_dir() {
            self.state.dev_panes.check_settle(
                &tools,
                &mut self.state.chats,
                &*self.prw,
                prw_types::clock::now(),
            );
        }
    }

    fn chat_go(&mut self, go: Option<ChatGo>, ctx: &Context) {
        let prw = &*self.prw;
        let tabs = &mut self.state.chats;
        match go {
            Some(ChatGo::Open(using)) => return self.open_chat(using),
            Some(ChatGo::Add) => return self.open_chat(ChatUse::clean()),
            #[cfg(feature = "dev")]
            Some(ChatGo::DevChat) => return self.open_dev_chat(),
            Some(ChatGo::Pick(at)) => return tabs.pick(at),
            Some(ChatGo::Hide(at)) => return tabs.hide(at),
            Some(ChatGo::Terminal(session)) => return self.watch(session),
            Some(ChatGo::Draft(go)) => return self.draft_go(go),
            _ => {}
        }
        let Some(chat) = tabs.current_mut() else {
            return;
        };
        if let Some(url) = chat.go(prw, &*self.desk, go) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
    }

    fn draft_go(&mut self, go: DraftGo) {
        let on_screen = self.frame.on_screen(Pane::Draft);
        let prw = &*self.prw;
        let Some(chat) = self.state.chats.current_mut() else {
            return;
        };
        let Some(id) = chat.id.clone() else {
            return;
        };
        let draft = &mut chat.draft;
        match go {
            DraftGo::Open => {
                if !on_screen {
                    draft.note_opened();
                }
                self.focus_pane(Pane::Draft);
            }
            DraftGo::Create { anyway } => draft.create(prw, &id, anyway),
            DraftGo::Update => draft.update(prw, &id),
            DraftGo::Discard => {
                draft.discard(prw, &id);
                self.close_pane(Pane::Draft);
            }
            DraftGo::Unlink(key) => draft.unlink(prw, &id, &key),
            DraftGo::Title(typed) => draft.retitle(prw, &id, &typed),
            DraftGo::Undo(n) => chat.undo(prw, n),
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
            Show::Chat(using) => {
                if let Some(key) = using.args["key"].as_str() {
                    self.state.tickets.chats.look(key);
                }
                self.state.tickets.chats.refresh();
                self.open_chat(using);
            }
            Show::Ask(using, row) => {
                if let Some(key) = using.args["key"].as_str() {
                    self.state.tickets.chats.look(key);
                }
                self.state.tickets.chats.refresh();
                self.open_chat(using);
                if let Some(chat) = self.state.chats.current_mut() {
                    chat.input.quote(&row);
                }
            }
            Show::Mine(key) => self.show_mine(key),
            Show::Detail => self.focus_pane(Pane::Detail),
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
            Some(ActivityGo::UndoLearned(rev_id)) => activity.undo_learned(&rev_id, prw),
            Some(ActivityGo::PromoteLearned { rev_id, accept }) => {
                activity.promote_learned(&rev_id, accept, prw);
            }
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
            None => {}
        }
    }

    fn errors_ask(&mut self, ask: Option<ErrorsAsk>) {
        match ask {
            Some(ErrorsAsk::SignIn(target)) => self.start_sign_in(target),
            Some(ask) => self.state.errors.ask(&*self.prw, ask),
            None => {}
        }
    }

    fn schedule_repaint(&mut self, ctx: &Context) {
        if self.state.pending.take_fresh() {
            ctx.request_repaint();
        }
        if self.state.panel.open
            || self.state.panel.plus_installing()
            || self.state.update.is_installing()
        {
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
            self.state.chats.next_wait(
                now,
                self.on_screen(Pane::Chat),
                self.on_screen(Pane::Draft),
            ),
            my_prs_wait,
        ];
        if let Some(soonest) = waits.into_iter().flatten().reduce(f64::min) {
            ctx.request_repaint_after(Duration::from_secs_f64(soonest));
        }
    }

    pub fn send_card_action(&mut self, action: CardAction) {
        if let CardAction::ReviewNow { key, .. } = &action {
            self.state.reviews.now.forget(key);
        }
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
        let mut repo_switched = false;
        for Ended { action, result } in self.state.pending.poll() {
            refresh = true;
            ticket_pressed |= matches!(action, CardAction::Ticket { .. });
            reviews_pressed |= matches!(
                action,
                CardAction::Approve { .. }
                    | CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
                    | CardAction::ReviewResume { .. }
            );
            queue_pressed |= matches!(
                action,
                CardAction::Press { .. }
                    | CardAction::Busy { .. }
                    | CardAction::HeldMine { .. }
                    | CardAction::ReviewResume { .. }
                    | CardAction::Queue { .. }
            );
            sessions_pressed |= matches!(action, CardAction::Session { .. });
            repo_switched |= matches!(
                action,
                CardAction::RepoAutoReview { .. } | CardAction::AutoReview { .. }
            ) && result.is_ok();
            review_now_pressed |= matches!(
                action,
                CardAction::ReviewNow { .. }
                    | CardAction::ReviewResume { .. }
                    | CardAction::PrAutoReview { .. }
            );
            if result.is_ok() {
                self.said.worked(&Press::Card(action.keys()));
            }
            match result {
                Ok(pending::Heard::Words(_)) => {}
                Ok(pending::Heard::Busy(question)) => match question.kept.clone() {
                    Some(how) => {
                        if let Some(press) = question.answer(&how, false) {
                            self.send_card_action(press);
                        }
                    }
                    None => self.state.busy = Some(BusyAsk::new(*question)),
                },
                Ok(pending::Heard::Raise(ask)) => self.state.queue.raising = Some(*ask),
                Ok(pending::Heard::Ask { title, sub, yes }) => {
                    if let CardAction::ReviewResume {
                        key, repo, number, ..
                    } = action
                    {
                        self.state.asking = Some(Ask::calm(
                            &title,
                            &sub,
                            &yes,
                            CardAction::ReviewResume {
                                key,
                                repo,
                                number,
                                force: true,
                            },
                        ));
                    }
                }
                Err(why) => match &action {
                    CardAction::ReviewNow { key, .. } => {
                        for (control, target) in action.keys() {
                            self.state.pending.clear_reasons(&control, &[target]);
                        }
                        self.state.reviews.now.refuse(key, why);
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
                    | CardAction::ReviewResume { .. }
                    | CardAction::Ticket { .. }
                    | CardAction::Mine { .. }
                    | CardAction::RepoAutoReview { .. }
                    | CardAction::AutoReview { .. }
                    | CardAction::PrAutoReview { .. } => {
                        self.said.failed(Press::Card(action.keys()), why);
                    }
                },
            }
        }
        if repo_switched {
            self.state.settings.tools.repos.refresh(&*self.prw);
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

    fn nth_tab(&mut self, n: u8) {
        let Some(at) = usize::from(n).checked_sub(1) else {
            return;
        };
        let dev_tools = self.frame.dev_tools_on();
        let views = MainView::shown(self.state.jira_signed_in, dev_tools);
        if let Some(&view) = views.get(at) {
            self.set_view(view);
            self.frame.modal = None;
            return;
        }
        let mut rest = at - views.len();
        for slot in Slot::ALL {
            for &tool in &self.frame.slot(slot).tools {
                if dev_tools || !tool.is_dev() {
                    if rest == 0 {
                        self.focus_pane(tool.pane());
                        return;
                    }
                    rest -= 1;
                }
            }
        }
    }

    fn next_tab(&mut self) {
        let dev_tools = self.frame.dev_tools_on();
        if let Some(tool) = self.focused.and_then(Pane::tool) {
            if let Some(slot) = self.frame.slot_of(tool) {
                let tools: Vec<Tool> = self
                    .frame
                    .slot(slot)
                    .tools
                    .iter()
                    .copied()
                    .filter(|t| dev_tools || !t.is_dev())
                    .collect();
                if tools.len() > 1 {
                    let at = tools.iter().position(|t| *t == tool).unwrap_or(0);
                    let next = tools[(at + 1) % tools.len()];
                    self.focus_pane(next.pane());
                    return;
                }
            }
        }
        let views = MainView::shown(self.state.jira_signed_in, dev_tools);
        let at = views
            .iter()
            .position(|v| *v == self.frame.view)
            .unwrap_or(0);
        let next = views[(at + 1) % views.len()];
        self.set_view(next);
    }

    pub fn set_view(&mut self, view: MainView) {
        self.frame.set_view(view);
        if self.frame.view == view {
            self.focused = Some(view.pane());
        }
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

    pub fn menu_action(&mut self, action: MenuAction) -> Option<String> {
        match action {
            MenuAction::Settings => self.focus_pane(Pane::Settings),
            MenuAction::ResetLayout => self.reset_layout(),
            MenuAction::Show(pane) => self.focus_pane(pane),
            #[cfg(feature = "dev")]
            MenuAction::DevChat => self.open_dev_chat(),
            MenuAction::Welcome => self.show_welcome(),
            MenuAction::Documentation => {
                return Some(crate::helplinks::HelpLinks::DOCS_URL.to_string());
            }
            MenuAction::ReportBug => {
                return Some(crate::helplinks::HelpLinks::current_bug_report_url());
            }
        }
        None
    }

    pub fn focus_pane(&mut self, pane: Pane) {
        self.frame.focus_pane(pane);
        if self.frame.on_screen(pane) {
            self.focused = Some(pane);
        }
    }

    pub fn show_welcome(&mut self) {
        self.focus_pane(Pane::Welcome);
        self.state.welcome.read_by_hand(&*self.prw);
    }

    fn start_sign_in(&mut self, target: String) {
        self.open_setting(Section::Claude);
        self.state
            .settings
            .send(SettingsAsk::SignIn(target), &*self.prw);
    }

    fn go(&mut self, go: Option<Go>) {
        match go {
            Some(Go::Settings(section)) => self.open_setting(section),
            Some(Go::SaveToken { host, token }) => self
                .state
                .settings
                .send(SettingsAsk::SaveGithubToken { host, token }, &*self.prw),
            Some(Go::AddRepo) => {
                self.state.add_repo.get_or_insert_with(AddRepo::new);
            }
            Some(Go::PickProvider(cli)) => {
                self.state.settings.send(
                    SettingsAsk::Set {
                        key: "sessions.cli".into(),
                        value: cli,
                    },
                    &*self.prw,
                );
                self.state.welcome.read(&*self.prw);
            }
            None => {}
        }
    }

    pub fn close_pane(&mut self, pane: Pane) {
        let was_modal = self.frame.modal == Some(pane);
        self.frame.close_pane(pane);
        if self.focused == Some(pane) {
            self.focused = None;
        }
        if was_modal
            && self
                .state
                .add_repo
                .as_ref()
                .is_some_and(|dialog| !dialog.is_adding())
        {
            self.state.add_repo = None;
        }
    }

    fn close_windows(&mut self) {
        if let Some(pane) = self.frame.modal {
            self.close_pane(pane);
        }
        #[cfg(feature = "dev")]
        for window in self.frame.windows.clone() {
            self.close_pane(window.pane());
        }
    }

    pub fn frame_ui(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let mut asked = self.timed("draw_frame", |app| app.draw_frame(ui));
        let action = asked.action.take();
        let card_action = asked.card_action.take();
        self.timed("record_draw_lag", |app| app.record_draw_lag(ui.ctx()));
        self.timed("answer_panes", |app| app.answer_panes(asked, ui.ctx()));
        self.timed("follow_wants", Self::follow_wants);
        let answered = self.timed("show_dialogs", |app| app.show_dialogs(ui.ctx()));
        self.timed("show_add_repo", |app| app.show_add_repo(ui.ctx()));
        self.timed("show_search", |app| app.show_search(ui.ctx()));
        self.timed("list_action", |app| app.list_action(action));
        self.timed("card_action", |app| {
            app.send_one_card_action(card_action, answered);
        });
    }

    fn send_one_card_action(&mut self, asked: Option<CardAction>, answered: Option<CardAction>) {
        let switched = self.state.repo_switch.take();
        if let Some(card_action) = asked.or(answered).or(switched) {
            self.send_card_action(card_action);
        }
    }

    fn draw_frame(&mut self, ui: &mut Ui) -> Asked {
        self.state.settings.begin_frame();
        self.pane_rects.clear();
        let mut look = Look {
            state: &mut self.state,
            focused: &mut self.focused,
            pane_rects: &mut self.pane_rects,
            asked: Asked::default(),
            view: self.frame.view,
        };
        let seen = SlotPanels {
            frame: &self.frame,
            look: &mut look,
        }
        .draw(ui);
        let close_modal = self
            .frame
            .modal
            .filter(|&pane| ModalHost::show(ui.ctx(), pane, &mut look));
        #[cfg(feature = "dev")]
        WindowHosts::draw(ui.ctx(), &mut self.frame.windows, &mut look);
        self.frame.sizes = seen;
        let asked = look.asked;
        if let Some(pane) = close_modal {
            self.close_pane(pane);
        }
        asked
    }

    fn reviews_watched(&self, ctx: &Context) -> bool {
        !self.presence.is_hidden()
            && ctx.input(|i| {
                i.viewport().visible() != Some(false) && i.viewport().focused != Some(false)
            })
            && self.on_screen(Pane::Reviews)
    }

    fn look_away_from_reviews(&mut self, ctx: &Context) {
        if !self.reviews_watched(ctx) {
            self.state.draw_lag.look_away();
        }
    }

    fn record_draw_lag(&mut self, ctx: &Context) {
        if !self.reviews_watched(ctx) {
            return;
        }
        if let Some(reviews) = &self.state.reviews.answer {
            let prw = &*self.prw;
            self.state
                .draw_lag
                .record(reviews, prw_types::clock::now(), |key, state, gap| {
                    prw.draw_lag(key, state, gap);
                });
        }
    }

    fn answer_panes(&mut self, mut asked: Asked, ctx: &Context) {
        self.go(asked.go);
        self.errors_ask(asked.errors_ask);
        self.activity_go(asked.activity_go, ctx);
        self.logs_go(asked.logs_go);
        self.sessions_go(asked.sessions_go);
        self.reviews_go(asked.reviews_go, ctx);
        self.queue_go(asked.queue_go, ctx);
        self.usage_go(asked.usage_go);
        self.recent_go(asked.recent_go);
        self.chat_go(asked.chat_go, ctx);
        if let Some(tool) = asked.close_tool {
            self.toggle_tool(tool);
        }
        if let Some(read) = asked.tickets_read {
            self.state.tickets.read(&*self.prw, read);
        }
        self.state.settings.finish_frame(&mut asked.settings_asks);
        for ask in asked.settings_asks {
            self.settings_ask(ask);
        }
    }

    fn settings_ask(&mut self, ask: SettingsAsk) {
        match ask {
            SettingsAsk::Tool(ToolAsk::OpenAddRepo) => {
                self.state.add_repo.get_or_insert_with(AddRepo::new);
            }
            SettingsAsk::Tool(ToolAsk::OpenAddReference) => {
                let listed = self
                    .state
                    .settings
                    .tools
                    .repos
                    .feed
                    .answer
                    .iter()
                    .flat_map(|view| &view.refs.rows)
                    .map(|row| row.path.clone())
                    .collect();
                self.state
                    .add_repo
                    .get_or_insert_with(|| AddRepo::reference(listed));
            }
            ask => self.state.settings.send(ask, &*self.prw),
        }
    }

    fn follow_wants(&mut self) {
        if let Some(watch) = self.state.watch.take() {
            self.watch(watch);
        }
        if let Some(show) = self.state.show.take() {
            self.show_view(show);
        }
        if let Some((repo, number, panel)) = self.state.did_wanted.take() {
            let pr = repo.parse().map_or_else(
                |_| prw_types::PrKey::empty(number),
                |name| prw_types::PrKey::new(name, number),
            );
            self.state.did = Some(DidView::open(&*self.prw, &pr, panel));
        }
        self.follow_rebase();
        self.follow_claim();
        #[cfg(feature = "dev")]
        if let Some(discuss) = self.state.dev_panes.take_discuss() {
            self.open_dev_chat_with(&discuss);
        }
    }

    fn follow_claim(&mut self) {
        if let Some(target) = self.state.claim_wanted.take() {
            let keys = [target.key.clone()];
            self.state
                .pending
                .clear_reasons(&Control::Ticket("unclaim".into()), &keys);
            self.state
                .pending
                .clear_reasons(&Control::Word("ticket-unclaim".into()), &keys);
            self.state.claim.ask(&*self.prw, target);
        }
        if let Some(refused) = self.state.claim.poll(&mut self.state.asking) {
            self.state.pending.fail(
                &[
                    (Control::Ticket("unclaim".into()), refused.key.clone()),
                    (Control::Word("ticket-unclaim".into()), refused.key),
                ],
                &refused.why,
            );
            let result = if refused.why.is_empty() {
                Ok(String::new())
            } else {
                Err(refused.why)
            };
            self.said.answer(Press::Claim, result);
        }
    }

    fn follow_rebase(&mut self) {
        if let Some(keys) = self.state.rebase_wanted.take() {
            self.state.pending.clear_reasons(&Control::Rebase, &keys);
            self.state.rebase.ask(&*self.prw, keys);
        }
        if let Some(refused) = self.state.rebase.poll(&mut self.state.asking) {
            let mut said: Vec<String> = Vec::new();
            for (key, why) in refused {
                self.state.pending.fail(&[(Control::Rebase, key)], &why);
                if !why.is_empty() && !said.contains(&why) {
                    said.push(why);
                }
            }
            let result = if said.is_empty() {
                Ok(String::new())
            } else {
                Err(said.join("; "))
            };
            self.said.answer(Press::Rebase, result);
        }
    }

    fn show_dialogs(&mut self, ctx: &Context) -> Option<CardAction> {
        let answered = Ask::show(ctx, &mut self.state.asking);
        let waited = WaitForm::show(ctx, &mut self.state.wait_form);
        ScreenDialog::show(ctx, &mut self.state.sessions.screen, &*self.prw);
        StagesDialog::show(ctx, &mut self.state.stages, &*self.prw);
        self.follow_did();
        DidDialog::show(ctx, &mut self.state.did, &*self.prw);
        ExpandDialog::show(
            ctx,
            &mut self.state.expand,
            self.state.tickets.answer.as_ref(),
        );
        self.state.tickets.asks.flush(&*self.prw);
        let started = StartAsk::show(ctx, &mut self.state.starting);
        let busy = BusyAsk::show(ctx, &mut self.state.busy);
        for action in ReviewAsk::show(ctx, &mut self.state.review_ask) {
            self.send_card_action(action);
        }
        if let Some(go) = ShutdownAsk::show(ctx, &self.state.panel) {
            let now = ctx.input(|i| i.time);
            self.panel_go(go, ctx, now);
        }
        UpdateDialog::show(ctx, &mut self.state.update, &*self.prw);
        WhatsNewDialog::show(ctx, &mut self.state.whats_new);
        if let Some(action) = RaiseDialog::show(ctx, &mut self.state.queue.raising) {
            self.send_card_action(action);
        }
        MergedAsk::show(ctx, &mut self.state.merged, &*self.prw);
        #[cfg(feature = "dev")]
        self.state.dev_panes.show_dialogs(ctx);
        answered.or(waited).or(started).or(busy)
    }

    fn show_add_repo(&mut self, ctx: &Context) {
        match AddRepo::show(ctx, &mut self.state.add_repo, &*self.prw) {
            Some(Picked::Watched(_)) => {
                self.state.settings.tools.repos.refresh(&*self.prw);
                self.read_my_prs_fresh();
            }
            Some(Picked::Reference(folder)) => {
                self.settings_ask(SettingsAsk::Tool(ToolAsk::reference("refs.add", &folder)));
            }
            None => {}
        }
    }

    fn show_search(&mut self, ctx: &Context) {
        let sources = Sources::new(
            &self.state.settings.keys.table,
            if cfg!(feature = "plus") {
                self.state.my_prs.as_ref()
            } else {
                None
            },
            self.state.read_at,
            cfg!(feature = "plus") && self.state.jira_signed_in,
        );
        if let Some(found) = Search::show(ctx, &mut self.state.search, &sources, &*self.prw) {
            self.open_found(found);
        }
    }

    pub fn run_logic(&mut self, ctx: &Context) {
        self.timed("sync_app_menu", |app| app.sync_app_menu(ctx));
        self.timed("run_menu_actions", |app| app.run_menu_actions(ctx));
        self.timed("poll_swap", |app| app.poll_swap(ctx));
        self.timed("keep_running", |app| app.presence.keep_running(ctx));
        self.timed("look_away", |app| app.look_away_from_reviews(ctx));
    }

    fn list_action(&mut self, action: Option<ListAction>) {
        match action {
            Some(ListAction::Refresh) => self.read_my_prs(),
            Some(ListAction::CheckNow) => self.act(Act::CheckNow),
            Some(ListAction::Merged(go)) => self.merged_go(go),
            Some(ListAction::HistoryOpened) => self.state.history.read(&*self.prw, true),
            None => {}
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.timing.begin();
        self.run_logic(ctx);
        self.timing.pause();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.timing.resume();
        self.show(ui);
        self.timing.end();
    }

    fn on_exit(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.on_exit();
        }
        self.keep_layout();
    }
}
