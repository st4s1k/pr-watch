use crate::bars::Bars;
use crate::chatbox::ChatBox;
use crate::chatstate::ChatUse;
use crate::claimask::ClaimAskState;
use crate::clickedpr::{ClickedPr, PrPlace, UnlistedPr};
use crate::desk::{Desk, NoDesk};
use crate::dialogs::Dialogs;
use crate::did::DidView;
use crate::draft::NamedDraft;
use crate::draftstate::Discarded;
use crate::folds::Folds;
use crate::framelayout::FrameLayout;
use crate::frames::Frames;
use crate::heard::Heard;
use crate::keys::{Act, DoubleShift, Keys};
use crate::layout::Layout;
use crate::list::ListAction;
use crate::mainview::MainView;
use crate::menuaction::MenuAction;
use crate::merged::Which;
use crate::myprsread::MyPrsRead;
use crate::pane::Pane;
use crate::panelstate::{Outside, PanelGo};
use crate::pending::Listed;
use crate::presence::{Knock, Presence};
#[cfg(feature = "dev")]
use crate::profile::Profiler;
use crate::prw::{CardAction, Prw};
use crate::rebaseask::RebaseState;
use crate::refusal::Refusal;
use crate::said::Said;
use crate::search::{Found, Scope};
use crate::settings::Section;
use crate::shell::{PanelEffect, Shell, ShellHost, TrayEvents};
use crate::state::State;
use crate::tool::Tool;
use crate::tooldrag::ToolDrag;
use crate::tray::Tray;
use crate::traymenu::Choice;
use crate::welcome::Shown;
use crate::whatsnew::WhatsNewState;
use eframe::egui::{self, Context, Rect, Ui};
use prw_types::computer::Computer;
use prw_types::leave::Leave;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

const POLL_EVERY: Duration = Duration::from_millis(100);
const LOOK_AGAIN: Duration = Duration::from_secs(1);

pub struct App {
    pub frame: FrameLayout,
    pub tool_drag: ToolDrag,
    pub state: State,
    pub said: Said,
    focused: Option<Pane>,
    pane_rects: HashMap<Pane, Rect>,
    double_shift: DoubleShift,
    layout: Layout,
    pub(crate) prw: Box<dyn Prw>,
    pub(crate) my_prs: MyPrsRead,
    pub(crate) desk: Box<dyn Desk>,
    presence: Presence,
    shell: ShellHost,
    refusal: Option<Refusal>,
    timing: Frames,
    #[cfg(feature = "dev")]
    pub profiler: Profiler,
}

impl App {
    pub fn new(layout: PathBuf, prw: Box<dyn Prw>) -> Self {
        #[cfg(feature = "dev")]
        let profile = layout.with_extension("puffin");
        let (layout, frame, folds) = Layout::open(prw.layout_store(layout));
        let changes = prw.changes();
        #[cfg(feature = "dev")]
        let profiler = Profiler::new(prw.profile_store(profile));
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
            my_prs: MyPrsRead::new(changes),
            desk: Box::new(NoDesk),
            presence: Presence::default(),
            shell: ShellHost::default(),
            refusal: None,
            timing: Frames::default(),
            #[cfg(feature = "dev")]
            profiler,
        };
        app.read_my_prs();
        app.state.welcome.read(&*app.prw);
        app.state.settings.keys.read(&*app.prw);
        app.state.settings.appearance.read(&*app.prw);
        app
    }

    #[must_use]
    pub fn with_tray(mut self, tray: Tray) -> Self {
        self.shell.set_tray(tray);
        self
    }

    #[must_use]
    pub fn with_frame_clock(mut self, clock: impl Fn() -> Duration + 'static) -> Self {
        self.timing = Frames::with_clock(clock);
        self
    }

    #[must_use]
    pub fn with_desk(mut self, desk: Box<dyn Desk>) -> Self {
        self.desk = desk;
        self
    }

    #[must_use]
    pub fn with_shell(mut self, shell: Shell) -> Self {
        let uninstall = &mut self.state.settings.tools.uninstall;
        uninstall.in_app = true;
        uninstall.app = shell.app_after_uninstall();
        self.shell.set_shell(shell);
        self
    }

    #[must_use]
    pub fn with_refusal(mut self, refusal: Refusal) -> Self {
        self.refusal = Some(refusal);
        self.presence.close_ends_the_app();
        self
    }

    #[must_use]
    pub fn start_hidden(mut self) -> Self {
        self.presence.start_hidden();
        self
    }

    pub fn heard_to(&self) -> Option<std::sync::mpsc::SyncSender<Heard>> {
        self.shell.heard_to()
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
        self.timed("presence", |app| app.presence.frame(ui.ctx()));
        if let Some(refusal) = &self.refusal {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
            if refusal.show(ui.ctx()) {
                self.presence.quit(ui.ctx());
            }
            return;
        }
        self.timed("poll_shell", |app| app.poll_shell(ui.ctx()));
        #[cfg(feature = "dev")]
        self.timed("dev_panes", |app| {
            let seen = app.seen(ui.ctx());
            app.state.dev_panes.tick(ui.ctx(), seen);
        });
        if self.presence.is_hidden() {
            self.state.settings.begin_frame();
            let mut asks = Vec::new();
            self.state.settings.finish_frame(&mut asks);
            for ask in asks {
                self.state.settings_ask(ask, &*self.prw);
            }
            self.timed("close_windows", Self::close_windows);
        }
        if !self.seen(ui.ctx()) {
            let now = ui.ctx().input(|i| i.time);
            self.poll_panel(ui.ctx(), now);
            ShellHost::schedule_panel(
                ui.ctx(),
                &self.state.panel,
                &self.state.update,
                now,
                POLL_EVERY,
            );
            return;
        }
        self.timed("appearance", |app| {
            app.state
                .settings
                .appearance
                .refresh_system_motion(ui.ctx());
            app.state.settings.appearance.apply(ui.ctx());
        });
        let now = ui.ctx().input(|i| i.time);
        self.poll_panes(ui.ctx(), now);
        self.handle_keys(ui.ctx());
        self.tool_drag.begin_frame();
        let mut bars = Bars { app: self };
        bars.top(ui);
        bars.notices(ui);
        bars.status(ui);
        bars.left_icons(ui);
        bars.right_icons(ui);
        self.timing.step("bars");
        self.timed("drop_tool", |app| {
            app.frame.drop_tool(&mut app.tool_drag, ui);
        });
        self.frame_ui(ui);
        self.timed("schedule_repaint", |app| app.schedule_repaint(ui.ctx()));
        if !ui.input(|i| i.pointer.any_down()) {
            self.timed("keep_layout", Self::keep_layout);
        }
        #[cfg(feature = "dev")]
        self.profiler.show(ui.ctx());
    }

    fn poll_panes(&mut self, ctx: &Context, now: f64) {
        self.timed("poll_changes", |app| {
            app.my_prs
                .poll_changes(&*app.prw, &mut app.state, &app.frame);
        });
        self.timed("poll_check", |app| {
            app.my_prs
                .poll_check(&*app.prw, &mut app.state, &app.frame, &mut app.said);
        });
        self.timed("poll_actions", |app| {
            app.state.pending.poll_cards(&mut app.said).apply(app);
        });
        self.timed("poll_read", |app| {
            if app
                .my_prs
                .poll_read(&*app.prw, &mut app.state, &app.frame, now)
            {
                app.close_pane(Pane::Tickets);
            }
        });
        self.timed("poll_tickets", |app| {
            #[cfg(not(feature = "plus"))]
            let _ = app;
            #[cfg(feature = "plus")]
            if app.state.tickets.poll_pane(
                &*app.prw,
                now,
                app.state.jira_signed_in,
                app.on_screen(Pane::Tickets),
            ) {
                app.state.pending.listed(Listed::Tickets);
            }
        });
        self.timed("poll_errors", |app| {
            let shown = app.on_screen(Pane::Errors);
            if let Some(r) = app.state.errors.poll_pane(&*app.prw, now, shown) {
                app.said.answer(crate::said::Press::Errors, r);
            }
        });
        self.timed("poll_activity", |app| {
            app.state
                .activity
                .poll_pane(&*app.prw, app.on_screen(Pane::Activity));
        });
        self.timed("poll_logs", |app| {
            app.state
                .logs
                .poll(&*app.prw, now, app.on_screen(Pane::Logs));
        });
        self.timed("poll_sessions", |app| {
            if app
                .state
                .sessions
                .poll(&*app.prw, now, app.on_screen(Pane::Sessions))
            {
                app.state.pending.listed(Listed::Sessions);
            }
        });
        self.poll_more_panes(ctx, now);
    }

    fn poll_more_panes(&mut self, ctx: &Context, now: f64) {
        self.timed("poll_reviews", |app| {
            if app
                .state
                .reviews
                .poll(&*app.prw, now, app.on_screen(Pane::Reviews))
            {
                app.state.pending.listed(Listed::Reviews);
            }
        });
        self.timed("follow_click", Self::follow_click);
        self.timed("poll_queue", |app| {
            if app
                .state
                .queue
                .poll_pane(&*app.prw, app.on_screen(Pane::Queue))
            {
                app.state.pending.listed(Listed::Queue);
            }
        });
        self.timed("poll_usage", |app| {
            app.state
                .usage
                .poll_pane(&*app.prw, now, app.on_screen(Pane::Usage));
        });
        self.timed("poll_merged", |app| {
            let shown = app.on_screen(Pane::List) || app.on_screen(Pane::Reviews);
            let repo = app.state.repo_filter.clone();
            if let Some(r) = app.state.merged.poll(&*app.prw, shown, repo.as_deref()) {
                app.said.answer(crate::said::Press::Merged, r);
            }
        });
        self.timed("poll_history", |app| app.state.history.poll(&*app.prw));
        self.timed("poll_recent", |app| {
            let repo = app.state.repo_filter.clone();
            app.state
                .recent
                .poll_pane(&*app.prw, app.on_screen(Pane::Recent), repo.as_deref());
        });
        self.timed("poll_terminal", Self::poll_terminal);
        self.timed("poll_chat", |app| {
            let (chat, draft) = (app.on_screen(Pane::Chat), app.on_screen(Pane::Draft));
            if app.state.poll_chat(ctx, &*app.prw, now, chat, draft) {
                app.focus_pane(Pane::Chat);
            }
        });
        self.timed("poll_update", |app| app.state.update.poll(&*app.prw));
        self.poll_panel(ctx, now);
        self.timed("poll_settings", |app| app.poll_settings(now));
        self.timed("poll_update_news", |app| app.poll_update_news(ctx));
    }

    fn poll_update_news(&mut self, ctx: &Context) {
        self.state.update_news.poll(&*self.prw, &mut self.said);
        if !self.state.update_news.is_waiting() {
            return;
        }
        let welcome = &self.state.welcome;
        let welcome_unread = welcome.awaits_first_answer() && welcome.failed().is_none();
        let clear = !welcome_unread
            && self.frame.modal.is_none()
            && !ctx.egui_wants_keyboard_input()
            && ctx.memory(|memory| memory.top_modal_layer().is_none());
        if let Some(news) = self.state.update_news.take_when(clear) {
            self.state.whats_new = Some(WhatsNewState::after_update(news));
        } else if clear {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(LOOK_AGAIN);
        }
    }

    fn handle_keys(&mut self, ctx: &Context) {
        let terminal_focused =
            self.on_screen(Pane::Terminal) && self.state.terminal.is_focused(ctx);
        let modal_open = self.frame.modal.is_some()
            || self.state.sessions.screen.is_some()
            || ctx.memory(|memory| memory.top_modal_layer().is_some());
        if !terminal_focused
            && !self.state.settings.keys.is_recording()
            && self.state.search.is_none()
            && !modal_open
        {
            #[cfg(feature = "dev")]
            self.profiler.press(ctx);
            if ctx.egui_wants_keyboard_input() {
                self.double_shift = DoubleShift::default();
            } else if Keys::double_shift(ctx, &mut self.double_shift) {
                self.open_search(Scope::All);
            }
            for act in Keys::pressed(ctx, &self.state.settings.keys.table) {
                self.act(act);
            }
        } else {
            self.double_shift = DoubleShift::default();
        }
        if let Some(chat) = self.state.chats.current_mut() {
            ChatBox::copied(ctx, chat.box_id(), &mut chat.input, &*self.desk);
        }
        self.state.chats.forget(ctx);
        self.timing.step("keys");
    }

    fn poll_terminal(&mut self) {
        if self.on_screen(Pane::Terminal) {
            if !self.state.terminal.was_open {
                self.state.terminal.was_open = true;
                self.state.terminal.refresh_folders(&*self.prw);
            }
            if self.state.terminal.tabs.is_empty()
                && !self.state.terminal.user_closed_all
                && self.state.terminal.error.is_none()
            {
                let cwd = self.preferred_terminal_cwd();
                self.state.terminal.open_default(&*self.prw, cwd);
            }
            self.state.terminal.poll(&*self.prw);
        } else {
            self.state.terminal.was_open = false;
            self.state.terminal.user_closed_all = false;
            self.state.terminal.error = None;
        }
    }

    pub fn preferred_terminal_cwd(&self) -> PathBuf {
        let selected = match self.frame.view {
            MainView::Reviews => self
                .state
                .reviews
                .picked_row()
                .map(|row| (row.repo.as_str(), Some(row.number))),
            MainView::MyPrs | MainView::MyTickets => self
                .state
                .selected
                .as_deref()
                .and_then(|key| self.state.my_prs.as_ref()?.band.card(key))
                .map(|card| (card.repo.as_str(), Some(card.number))),
            #[cfg(feature = "dev")]
            MainView::Lanes | MainView::UiKit => None,
        }
        .or(self.state.repo_filter.as_deref().map(|repo| (repo, None)));
        if let Some((repo, number)) = selected {
            if let Some(path) = self.state.terminal.folder_for(repo, number) {
                return path;
            }
        }
        if let Some(home) = self
            .state
            .terminal
            .folders
            .iter()
            .find(|folder| folder.label == "Home")
        {
            return home.path.clone();
        }
        if let Some(first) = self.state.terminal.folders.first() {
            return first.path.clone();
        }
        Computer::user_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn timed<T>(&mut self, step: &'static str, work: impl FnOnce(&mut Self) -> T) -> T {
        let done = work(self);
        self.timing.step(step);
        done
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::CheckNow => self.my_prs.check_now(&*self.prw, &mut self.said),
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
        self.state.search = Some(crate::search::Search::new(scope));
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

    pub(crate) fn show_mine(&mut self, key: String) {
        self.state.clicked = None;
        self.state.selected = Some(key);
        self.focus_with_detail(Pane::List);
    }

    pub(crate) fn show_review(&mut self, key: &str) {
        self.state.clicked = None;
        self.state.reviews.show(key);
        self.focus_with_detail(Pane::Reviews);
    }

    fn show_unlisted(&mut self, pr: UnlistedPr) {
        self.state.selected = None;
        self.state.reviews.unpick();
        self.focus_with_detail(Pane::List);
        self.state.clicked = Some(ClickedPr::unlisted(pr, self.frame.view));
    }

    fn focus_with_detail(&mut self, list: Pane) {
        self.focus_pane(list);
        self.focus_pane(Pane::Detail);
    }

    fn read_for_click(&mut self, key: String) {
        self.read_my_prs_fresh();
        self.state.reviews.refresh(&*self.prw);
        self.state.clicked = Some(ClickedPr::reading(key, self.frame.view));
    }

    pub(crate) fn open_pr(&mut self, key: String) {
        let listed = self
            .state
            .my_prs
            .as_ref()
            .is_some_and(|prs| prs.band.card(&key).is_some())
            || self.state.reviews.lists(&key)
            || self.state.merged.mine_spot(&key).is_some();
        if listed {
            self.show_placed(key);
        } else if self.state.my_prs.is_none() || self.state.reviews.is_unknown() {
            self.read_for_click(key);
        } else {
            self.show_placed(key);
        }
    }

    fn show_placed(&mut self, key: String) {
        match self.state.place_of(&key) {
            PrPlace::Mine => self.show_mine(key),
            PrPlace::Reviews => self.show_review(&key),
            PrPlace::Merged { older, pr } => {
                let heading = format!("{}-heading", Which::Mine.key());
                self.state.folds.keep(&Folds::merged(&heading), true);
                if older {
                    self.state
                        .folds
                        .keep(&Folds::merged(Which::Mine.key()), true);
                }
                self.show_unlisted(pr);
            }
            PrPlace::Unlisted(pr) => self.show_unlisted(pr),
        }
    }

    fn follow_click(&mut self) {
        let Some(clicked) = &self.state.clicked else {
            return;
        };
        if !clicked.is_on(self.frame.view) {
            self.state.clicked = None;
            return;
        }
        if self.my_prs.is_reading() || self.state.reviews.is_reading() {
            return;
        }
        let Some(key) = clicked.waiting_key().map(str::to_string) else {
            return;
        };
        self.show_placed(key);
    }

    pub fn open_setting(&mut self, section: Section) {
        self.focus_pane(Pane::Settings);
        self.state.open_setting(section);
    }

    pub fn is_checking(&self) -> bool {
        self.my_prs.is_checking()
    }

    pub fn read_my_prs(&mut self) {
        self.my_prs.read(&*self.prw, &mut self.state, &self.frame);
    }

    pub(crate) fn read_my_prs_fresh(&mut self) {
        self.my_prs
            .read_fresh(&*self.prw, &mut self.state, &self.frame);
    }

    pub fn on_screen(&self, pane: Pane) -> bool {
        self.frame.on_screen(pane)
    }

    pub fn pane_rect(&self, pane: Pane) -> Option<Rect> {
        self.pane_rects.get(&pane).copied()
    }

    fn poll_panel(&mut self, ctx: &Context, now: f64) {
        crate::profile_fn!();
        self.timed("panel_answer", |app| app.poll_panel_answer(ctx, now));
        self.timed("tray_icon", |app| {
            app.shell.show_tray_icon(ctx, &app.state.panel);
        });
        let TrayEvents { chosen, clicked } = self.timed("tray_menu", |app| app.sync_tray_menu(now));
        let outside = self.timed("panel_window", |app| {
            app.shell.poll_panel_window(
                ctx,
                now,
                &mut app.state.panel,
                app.my_prs.is_checking(),
                &*app.prw,
                clicked,
            )
        });
        self.timed("panel_go", |app| {
            for choice in chosen {
                app.menu_chose(choice, ctx, now);
            }
            if let Some(outside) = outside {
                app.panel_outside(outside, ctx, now);
            }
        });
    }

    fn poll_panel_answer(&mut self, ctx: &Context, now: f64) {
        if self.seen(ctx) || self.state.panel.open {
            self.prw.drawn();
        }
        self.state.panel.poll(&*self.prw, now);
        if let Some(bundle) = self.state.panel.take_switch_to() {
            self.shell
                .switch_app(&bundle, ctx, &mut self.state.panel, &mut self.presence);
        }
    }

    fn sync_tray_menu(&mut self, now: f64) -> TrayEvents {
        #[cfg(feature = "dev")]
        let dev_tray = self.state.dev_panes.tray();
        self.shell.sync_tray_menu(
            now,
            &self.state.panel,
            self.my_prs.is_checking(),
            #[cfg(feature = "dev")]
            dev_tray.as_ref(),
        )
    }

    fn sync_app_menu(&mut self, ctx: &Context) {
        crate::profile_fn!();
        let main_shown =
            !self.presence.is_hidden() && ctx.input(|i| i.viewport().minimized) != Some(true);
        self.shell
            .sync_app_menu(&self.frame, self.state.jira_signed_in, main_shown);
    }

    fn run_menu_actions(&mut self, ctx: &Context) {
        let actions = self.shell.menu_actions();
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

    pub fn panel_outside(&mut self, outside: Outside, ctx: &Context, now: f64) {
        match self
            .shell
            .panel_outside(outside, ctx, now, &mut self.state.panel, &mut self.presence)
        {
            Some(PanelEffect::CheckNow) => self.act(Act::CheckNow),
            Some(PanelEffect::Focus(pane)) => self.focus_pane(pane),
            Some(PanelEffect::Setting(section)) => self.open_setting(section),
            Some(PanelEffect::OpenUpdate) => self.state.update.open(),
            None => {}
        }
    }

    fn take_knocks(&mut self, ctx: &Context) {
        let knock = self.presence.knocked(ctx);
        if self.refusal.is_some() {
            if let Some(Knock::Uninstall(reply)) = knock {
                let outcome = self.shell.forget_login();
                if let Some(reply) = reply {
                    reply.send(outcome);
                }
                self.presence.quit(ctx);
            } else if knock.is_some() {
                self.presence.quit(ctx);
            }
            return;
        }
        self.knocked(knock, ctx);
    }

    fn knocked(&mut self, knock: Option<Knock>, ctx: &Context) {
        match knock {
            Some(Knock::CmdQ) => self.timed("quit", |app| {
                app.shell.set_quit_reason("cmd-q / macos");
                let now = ctx.input(|i| i.time);
                app.menu_chose(Choice::Quit, ctx, now);
            }),
            Some(Knock::Quit) => self.timed("quit", |app| {
                app.shell.set_quit_reason(Leave::Quit.reason());
                let now = ctx.input(|i| i.time);
                app.panel_outside(Outside::Quit, ctx, now);
            }),
            Some(Knock::Uninstall(reply)) => self.timed("quit", |app| {
                let outcome = app.shell.forget_login();
                if let Some(reply) = reply {
                    reply.send(outcome);
                }
                app.shell.set_quit_reason(Leave::Uninstall(None).reason());
                let now = ctx.input(|i| i.time);
                app.panel_outside(Outside::Quit, ctx, now);
            }),
            Some(Knock::Restart) => self.shell.restart(!self.presence.is_hidden()),
            Some(Knock::Reopen) | None => {}
        }
    }

    fn poll_shell(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let uninstall_ran = self.state.settings.tools.uninstall.take_ran();
        for key in self
            .shell
            .poll_shell(ctx, now, uninstall_ran, POLL_EVERY, &mut self.presence)
        {
            self.read_for_click(key);
        }
    }

    fn menu_chose(&mut self, choice: Choice, ctx: &Context, now: f64) {
        if let Some(outside) = self.shell.menu_chose(
            choice,
            ctx,
            &*self.prw,
            &mut self.state.panel,
            &mut self.presence,
            #[cfg(feature = "dev")]
            &mut self.state.dev_panes,
        ) {
            self.panel_outside(outside, ctx, now);
        }
    }

    pub fn open_chat(&mut self, using: ChatUse) {
        self.state.chats.open(&*self.prw, using);
        self.focus_pane(Pane::Chat);
    }

    #[cfg(feature = "dev")]
    pub fn open_dev_chat(&mut self) {
        self.state.chats.open_dev_chat(&*self.prw);
        self.focus_pane(Pane::Chat);
    }

    #[cfg(feature = "dev")]
    pub fn open_dev_chat_with(&mut self, discuss: &prw_dev::discuss::Discuss) {
        self.state.chats.open_dev_chat_with(&*self.prw, discuss);
        self.focus_pane(Pane::Chat);
    }

    fn schedule_repaint(&mut self, ctx: &Context) {
        if self.state.pending.take_fresh() {
            ctx.request_repaint();
        }
        let now = ctx.input(|i| i.time);
        ShellHost::schedule_panel(ctx, &self.state.panel, &self.state.update, now, POLL_EVERY);
        let my_prs_wait = self.my_prs.next_wait(self.state.read_at, now);
        if let Some(soonest) = self.state.next_wait(now, &self.frame, my_prs_wait) {
            ctx.request_repaint_after(Duration::from_secs_f64(soonest));
        }
    }

    pub fn send_card_action(&mut self, action: CardAction) {
        if matches!(action, CardAction::ChatClear) {
            if let Some(chat) = self.state.chats.current_mut() {
                chat.clear(&*self.prw);
            }
            return;
        }
        if let CardAction::DraftDiscard { chat, named } = &action {
            self.discard_draft(chat, named);
            return;
        }
        if let CardAction::ReviewNow { key, .. } = &action {
            self.state.reviews.now.forget(key);
        }
        self.state
            .pending
            .press(action, |action| action.send(&*self.prw));
    }

    fn discard_draft(&mut self, chat: &str, named: &NamedDraft) {
        let chats = &mut self.state.chats;
        let picked = chats.current().and_then(|tab| tab.id.as_deref()) == Some(chat);
        let Some(tab) = chats.by_id_mut(chat) else {
            return;
        };
        match tab.draft.discard(&*self.prw, chat, named) {
            Discarded::Sent if picked => self.close_pane(Pane::Draft),
            Discarded::Another(ask) => self.state.asking = Some(*ask),
            Discarded::Sent | Discarded::Nothing => {}
        }
    }

    fn poll_settings(&mut self, now: f64) {
        match self.state.welcome.poll() {
            Shown::Open => self.focus_pane(Pane::Welcome),
            Shown::Close => self.close_pane(Pane::Welcome),
            Shown::Keep => {}
        }
        if std::mem::take(&mut self.state.settings.github_tokens.saved) {
            self.state.welcome.read(&*self.prw);
        }
        let shown = self.on_screen(Pane::Settings);
        self.state.settings.opened(&*self.prw, shown);
        let mut refresh = false;
        if self.state.settings.poll(&*self.prw, now) {
            if let Some(accounts) = &self.state.settings.accounts {
                let signed_in = cfg!(feature = "plus") && accounts.jira.signed_in;
                if !signed_in {
                    self.close_pane(Pane::Tickets);
                }
                refresh |= self.state.set_jira_signed_in(signed_in);
            }
        }
        refresh |= std::mem::take(&mut self.state.settings.repos_changed);
        if refresh {
            self.read_my_prs_fresh();
        }
    }

    fn follow_wants(&mut self) {
        if let Some(watch) = self.state.watch.take() {
            self.state.sessions.open(&*self.prw, watch.id, watch.name);
            self.focus_pane(Pane::Sessions);
        }
        if let Some(show) = self.state.show.take() {
            show.follow(self);
        }
        if let Some((repo, number, panel)) = self.state.did_wanted.take() {
            self.state.did = Some(DidView::open_key(&*self.prw, &repo, number, panel));
        }
        let s = &mut self.state;
        RebaseState::follow(
            &mut s.rebase,
            &mut s.rebase_wanted,
            &mut s.pending,
            &mut s.asking,
            &*self.prw,
            &mut self.said,
        );
        ClaimAskState::follow(
            &mut s.claim,
            &mut s.claim_wanted,
            &mut s.pending,
            &mut s.asking,
            &*self.prw,
            &mut self.said,
        );
        #[cfg(feature = "dev")]
        if let Some(discuss) = self.state.dev_panes.take_discuss() {
            self.open_dev_chat_with(&discuss);
        }
    }

    fn nth_tab(&mut self, n: u8) {
        self.frame
            .nth_tab(&mut self.focused, n, self.state.jira_signed_in);
    }

    fn next_tab(&mut self) {
        self.frame
            .next_tab(&mut self.focused, self.state.jira_signed_in);
    }

    pub fn set_view(&mut self, view: MainView) {
        self.frame.set_view_focused(&mut self.focused, view);
    }

    pub fn toggle_tool(&mut self, tool: Tool) {
        self.frame.toggle_tool_focused(&mut self.focused, tool);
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
        if pane == Pane::Settings && !self.on_screen(Pane::Settings) {
            self.state.settings.narrow = crate::settings::NarrowView::List;
        }
        self.frame.focus_pane_focused(&mut self.focused, pane);
    }

    pub fn show_welcome(&mut self) {
        self.focus_pane(Pane::Welcome);
        self.state.welcome.read_by_hand(&*self.prw);
    }

    pub fn close_pane(&mut self, pane: Pane) {
        if self.frame.close_pane_focused(&mut self.focused, pane)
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
        let mut asked = self.timed("draw_frame", |app| {
            let (asked, close_modal) =
                app.frame
                    .draw_frame(ui, &mut app.state, &mut app.focused, &mut app.pane_rects);
            if let Some(pane) = close_modal {
                app.close_pane(pane);
            }
            asked
        });
        if let Some(step) = asked.slowest.take() {
            self.timing.pane(step);
        }
        let action = asked.action.take();
        let card_action = asked.card_action.take();
        self.timed("record_draw_lag", |app| {
            if app.reviews_watched(ui.ctx()) {
                app.state.record_draw_lag(&*app.prw);
            }
        });
        self.timed("answer_panes", |app| asked.answer(app, ui.ctx()));
        self.timed("follow_wants", App::follow_wants);
        let (answered, panel_go, dialog_resends) = self.timed("show_dialogs", |app| {
            Dialogs::show(&mut app.state, ui.ctx(), &*app.prw)
        });
        for action in dialog_resends {
            self.send_card_action(action);
        }
        if let Some(go) = panel_go {
            let now = ui.ctx().input(|i| i.time);
            self.panel_go(go, ui.ctx(), now);
        }
        self.timed("show_add_repo", |app| {
            if Dialogs::show_add_repo(&mut app.state, ui.ctx(), &*app.prw) {
                app.my_prs.read_fresh(&*app.prw, &mut app.state, &app.frame);
            }
        });
        self.timed("show_search", |app| {
            let tabs = crate::keys::TabNames::of(&app.frame, app.state.jira_signed_in);
            if let Some(found) = Dialogs::show_search(&mut app.state, tabs, ui.ctx(), &*app.prw) {
                app.open_found(found);
            }
        });
        self.timed("list_action", |app| match action {
            Some(ListAction::Refresh) => app.read_my_prs(),
            Some(ListAction::CheckNow) => app.act(Act::CheckNow),
            Some(ListAction::Merged(go)) => app.state.merged.go(go, &*app.prw),
            Some(ListAction::HistoryOpened) => app.state.history.read(&*app.prw, true),
            None => {}
        });
        self.timed("card_action", |app| {
            let switched = app.state.repo_switch.take();
            if let Some(card_action) = card_action.or(answered).or(switched) {
                app.send_card_action(card_action);
            }
        });
    }

    fn seen(&self, ctx: &Context) -> bool {
        !self.presence.is_hidden()
            && (ctx.input(|i| i.viewport().visible()) != Some(false) || self.frame.has_windows())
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

    pub fn run_logic(&mut self, ctx: &Context) {
        self.timed("sync_app_menu", |app| app.sync_app_menu(ctx));
        self.timed("run_menu_actions", |app| app.run_menu_actions(ctx));
        self.timed("knocks", |app| app.take_knocks(ctx));
        self.timed("poll_swap", |app| {
            let shown = !app.presence.is_hidden();
            if app.shell.poll_swap(ctx, shown, POLL_EVERY) {
                app.presence.quit(ctx);
            }
        });
        self.timed("keep_running", |app| app.presence.keep_running(ctx));
        self.timed("look_away", |app| app.look_away_from_reviews(ctx));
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
        self.prw.terminal_close_all();
        self.shell.on_exit();
        self.keep_layout();
    }
}
