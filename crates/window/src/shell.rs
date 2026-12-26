use crate::appmenu::AppMenu;
use crate::around::Around;
#[cfg(feature = "dev")]
use crate::devpanes::DevPanes;
use crate::framelayout::FrameLayout;
use crate::heard::Heard;
use crate::loginitem::{Login, LoginFailed, LoginGo};
use crate::menuaction::MenuAction;
use crate::menuicon::Ink;
use crate::pane::Pane;
use crate::panelstate::{Outside, PanelGo, PanelState};
use crate::panelwindow::PanelWindow;
use crate::presence::Presence;
use crate::prw::Prw;
use crate::quit::Quit;
use crate::settings::Section;
use crate::tray::{Click, Tray};
use crate::traymenu::{Choice, TrayMenu};
use crate::updateline::UpdateState;
use eframe::egui::{self, Context};
use prw_answers::uninstall::AppFate;
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum Told {
    Heard(Heard),
    Exit,
}

pub struct Shell {
    around: Box<dyn Around>,
    login: Login,
    quit: Quit,
    swapped: Receiver<()>,
    heard: Receiver<Heard>,
    heard_to: SyncSender<Heard>,
    starting: Option<Receiver<Result<(), LoginFailed>>>,
    failed: Option<LoginFailed>,
    uninstalled: Option<AppFate>,
}

impl Shell {
    pub fn new(around: Box<dyn Around>, login: Login, swapped: Receiver<()>) -> Self {
        let (heard_to, heard) = sync_channel(64);
        Shell {
            around,
            login,
            quit: Quit::default(),
            swapped,
            heard,
            heard_to,
            starting: None,
            failed: None,
            uninstalled: None,
        }
    }

    pub fn setup_notices_through(&self, ctx: &eframe::egui::Context, allow: bool) {
        self.around
            .setup_notices(self.heard_to(), ctx.clone(), allow);
    }

    pub fn heard_to(&self) -> SyncSender<Heard> {
        self.heard_to.clone()
    }

    pub fn start(&mut self) {
        self.starting = Some(self.login.once_by_default_bg());
    }

    pub fn login_is_on(&mut self, now: f64) -> Option<bool> {
        self.login.seen_on(now)
    }

    pub fn toggle_login(&mut self) {
        if let Err(failed) = self.login.toggle() {
            self.keep(&failed);
            self.failed = Some(failed);
        }
    }

    fn keep(&self, failed: &LoginFailed) {
        let (message, detail) = failed.error();
        self.around.report(&message, &detail);
    }

    pub fn failed(&self) -> Option<&LoginFailed> {
        self.failed.as_ref()
    }

    pub fn answered(&mut self, go: LoginGo) {
        if go == LoginGo::OpenSettings {
            self.login.item.open_settings();
        }
        self.failed = None;
    }

    pub fn quit(&mut self, now: f64, reason: &str) {
        self.quit.begin(&*self.around, now, reason);
    }

    pub fn leave_alone(&mut self) {
        self.quit.leave_alone();
    }

    pub fn is_stopping(&self) -> bool {
        self.quit.is_stopping()
    }

    pub fn app_after_uninstall(&self) -> AppFate {
        self.around.app_after_uninstall()
    }

    pub fn uninstalled(&mut self, app: AppFate) {
        if app == AppFate::Goes {
            if let Some(Err(why)) = self.login.forget() {
                self.keep(&LoginFailed {
                    way: "off",
                    detail: why.to_string(),
                });
            }
        }
        self.around.uninstalled();
        self.uninstalled = Some(app);
        self.quit.leave_alone();
    }

    pub fn forget_login(&mut self) -> Option<Result<(), String>> {
        self.login
            .forget()
            .map(|res| res.map_err(|why| why.to_string()))
    }

    pub fn is_uninstalled(&self) -> bool {
        self.uninstalled.is_some()
    }

    pub fn swapped(&mut self, shown: bool) -> bool {
        if self.swapped.try_recv().is_ok() {
            self.quit.leave(&*self.around, shown, "update swap");
        }
        self.quit.left()
    }

    pub fn restart(&mut self, shown: bool) {
        self.quit.restart(&*self.around, shown);
    }

    pub fn switch_to(&mut self, bundle: &std::path::Path, shown: bool, reason: &str) {
        self.quit.leave_to(&*self.around, bundle, shown, reason);
    }

    pub fn is_leaving(&self) -> bool {
        self.quit.is_leaving()
    }

    pub fn poll(&mut self, now: f64) -> Vec<Told> {
        if let Some(rx) = &self.starting {
            match rx.try_recv() {
                Ok(Err(failed)) => {
                    self.keep(&failed);
                    self.starting = None;
                }
                Ok(Ok(())) | Err(TryRecvError::Disconnected) => self.starting = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let mut told: Vec<Told> = self.heard.try_iter().map(Told::Heard).collect();
        if self.quit.is_stopping() && self.quit.finished(now) {
            told.push(Told::Exit);
        }
        told
    }

    pub fn on_exit(&mut self) {
        self.quit.on_exit(&*self.around);
        if self.uninstalled == Some(AppFate::Goes) {
            if let Err(why) = self.around.trash_app() {
                self.around.report(
                    &format!(
                        "Drag PR Watch to the Trash. Everything else of it is removed; the app could not move itself ({why})."
                    ),
                    "",
                );
            }
        }
    }
}

pub struct ShellPoll {
    pub close_ends_app: bool,
    pub told: Vec<Told>,
}

#[derive(Default)]
pub struct TrayEvents {
    pub chosen: Vec<Choice>,
    pub clicked: Option<Click>,
}

pub enum PanelEffect {
    CheckNow,
    Focus(Pane),
    Setting(Section),
    OpenUpdate,
}

#[derive(Default)]
pub struct ShellHost {
    tray: Option<Tray>,
    shell: Option<Shell>,
    quit_reason: Option<&'static str>,
    panel_window: PanelWindow,
}

impl ShellHost {
    pub fn set_tray(&mut self, tray: Tray) {
        self.tray = Some(tray);
    }

    pub fn set_shell(&mut self, shell: Shell) {
        self.shell = Some(shell);
    }

    pub fn set_panel_window(&mut self, panel_window: PanelWindow) {
        self.panel_window = panel_window;
    }

    pub fn heard_to(&self) -> Option<SyncSender<Heard>> {
        self.shell.as_ref().map(Shell::heard_to)
    }

    pub fn set_quit_reason(&mut self, reason: &'static str) {
        self.quit_reason = Some(reason);
    }

    pub fn ensure_quit_reason(&mut self, reason: &'static str) {
        self.quit_reason.get_or_insert(reason);
    }

    pub fn take_quit_reason(&mut self) -> &'static str {
        self.quit_reason.take().unwrap_or("tray menu")
    }

    pub fn leave_alone(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.leave_alone();
        }
    }

    pub fn toggle_login(&mut self) -> bool {
        let Some(shell) = &mut self.shell else {
            return false;
        };
        shell.toggle_login();
        shell.failed().is_some()
    }

    pub fn forget_login(&mut self) -> Option<Result<(), String>> {
        self.shell.as_mut().and_then(Shell::forget_login)
    }

    pub fn quit(&mut self, now: f64, reason: &str) -> bool {
        let Some(shell) = &mut self.shell else {
            return false;
        };
        if shell.is_uninstalled() {
            return false;
        }
        shell.quit(now, reason);
        if let Some(tray) = &mut self.tray {
            tray.remove();
        }
        true
    }

    pub fn restart(&mut self, shown: bool) {
        if let Some(shell) = &mut self.shell {
            shell.restart(shown);
        }
    }

    pub fn switch_to(&mut self, bundle: &Path, shown: bool, reason: &str) -> bool {
        let Some(shell) = &mut self.shell else {
            return false;
        };
        shell.switch_to(bundle, shown, reason);
        if let Some(tray) = &mut self.tray {
            tray.remove();
        }
        true
    }

    pub fn poll_swap(&mut self, ctx: &Context, shown: bool, poll_every: Duration) -> bool {
        let Some(shell) = &mut self.shell else {
            return false;
        };
        if shell.swapped(shown) {
            return true;
        }
        if shell.is_leaving() {
            ctx.request_repaint_after(poll_every);
        }
        false
    }

    pub fn poll(
        &mut self,
        ctx: &Context,
        now: f64,
        uninstall_ran: Option<AppFate>,
        poll_every: Duration,
    ) -> ShellPoll {
        let Some(shell) = &mut self.shell else {
            return ShellPoll {
                close_ends_app: false,
                told: Vec::new(),
            };
        };
        let mut close_ends_app = false;
        if let Some(app) = uninstall_ran {
            shell.uninstalled(app);
            close_ends_app = true;
        }
        let told = shell.poll(now);
        if shell.is_stopping() {
            ctx.request_repaint_after(poll_every);
        }
        if let Some(go) = shell.failed().and_then(|failed| failed.show(ctx)) {
            shell.answered(go);
        }
        ShellPoll {
            close_ends_app,
            told,
        }
    }

    pub fn show_tray_icon(&mut self, ctx: &Context, panel: &PanelState) {
        let Some(tray) = &mut self.tray else {
            return;
        };
        let ink = if ctx.system_theme() == Some(egui::Theme::Dark) {
            Ink::Light
        } else {
            Ink::Dark
        };
        tray.show(ctx, panel.shown(ink));
    }

    pub fn sync_tray_menu(
        &mut self,
        now: f64,
        panel: &PanelState,
        checking: bool,
        #[cfg(feature = "dev")] dev_tray: Option<&prw_dev::tray::menu::Shown>,
    ) -> TrayEvents {
        let Some(tray) = &mut self.tray else {
            return TrayEvents::default();
        };
        let menu = TrayMenu {
            answer: panel.answer.as_ref(),
            lost: panel.lost.as_deref(),
            checking,
            login_on: self.shell.as_mut().and_then(|shell| shell.login_is_on(now)),
        };
        #[cfg(feature = "dev")]
        let entries = menu.entries_with_dev(dev_tray);
        #[cfg(not(feature = "dev"))]
        let entries = menu.entries();
        tray.set_menu(entries);
        TrayEvents {
            chosen: tray.chosen(),
            clicked: tray.clicked(),
        }
    }

    pub fn sync_app_menu(&mut self, frame: &FrameLayout, jira_signed_in: bool, main_shown: bool) {
        let menu = AppMenu::build(frame, jira_signed_in, main_shown);
        if let Some(tray) = &mut self.tray {
            tray.set_app_menu(menu);
        }
    }

    pub fn menu_actions(&self) -> Vec<MenuAction> {
        self.tray
            .as_ref()
            .map(Tray::menu_actions)
            .unwrap_or_default()
    }

    pub fn on_exit(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.on_exit();
        }
    }

    pub fn close_panel(&mut self, panel: &mut PanelState) {
        panel.close();
        self.panel_window.closed();
        if let Some(tray) = &mut self.tray {
            tray.set_highlighted(false);
        }
    }

    pub fn poll_panel_window(
        &mut self,
        ctx: &Context,
        panel: &mut PanelState,
        checking: bool,
        prw: &dyn Prw,
        clicked: Option<Click>,
    ) -> Option<Outside> {
        #[cfg(target_os = "macos")]
        self.panel_window
            .set_status_window(self.tray.as_ref().and_then(Tray::window_number));
        let was_open = panel.open;
        let said = self.panel_window.said();
        if said.close && panel.open {
            self.close_panel(panel);
        }
        let outside = said.go.and_then(|go| panel.go(go, prw));
        if let Some(click) = clicked {
            if was_open {
                if panel.open {
                    self.close_panel(panel);
                }
            } else {
                self.panel_window.place(click, ctx);
                panel.open();
            }
        }
        if let Some(tray) = &mut self.tray {
            tray.set_highlighted(panel.open);
        }
        self.panel_window.show(ctx, panel, checking);
        outside
    }

    pub fn panel_outside(
        &mut self,
        outside: Outside,
        ctx: &Context,
        now: f64,
        panel: &mut PanelState,
        presence: &mut Presence,
    ) -> Option<PanelEffect> {
        match outside {
            Outside::CheckNow => Some(PanelEffect::CheckNow),
            Outside::Url(url) => {
                ctx.open_url(egui::OpenUrl::new_tab(url));
                None
            }
            Outside::Pane(pane) => {
                presence.show(ctx);
                self.close_panel(panel);
                Some(PanelEffect::Focus(pane))
            }
            Outside::Settings(section) => {
                presence.show(ctx);
                self.close_panel(panel);
                Some(PanelEffect::Setting(section))
            }
            Outside::Update => {
                presence.show(ctx);
                self.close_panel(panel);
                Some(PanelEffect::OpenUpdate)
            }
            Outside::Quit => {
                let reason = self.take_quit_reason();
                if self.quit(now, reason) {
                    self.finish_leaving(ctx, panel, presence);
                } else {
                    presence.quit(ctx);
                }
                None
            }
        }
    }

    pub fn switch_app(
        &mut self,
        bundle: &Path,
        ctx: &Context,
        panel: &mut PanelState,
        presence: &mut Presence,
    ) {
        let shown = !presence.is_hidden();
        if self.switch_to(bundle, shown, "switch to PR Watch Plus") {
            self.finish_leaving(ctx, panel, presence);
        }
    }

    fn finish_leaving(&mut self, ctx: &Context, panel: &mut PanelState, presence: &mut Presence) {
        self.close_panel(panel);
        presence.hide(ctx);
        ctx.request_repaint();
    }

    pub fn schedule_panel(
        ctx: &Context,
        panel: &PanelState,
        update: &UpdateState,
        now: f64,
        poll_every: Duration,
    ) {
        if panel.open || panel.plus_installing() || update.is_installing() {
            ctx.request_repaint_after(poll_every);
        } else if let Some(wait) = panel.next_wait(now) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
        }
    }

    pub fn menu_chose(
        &mut self,
        choice: Choice,
        ctx: &Context,
        prw: &dyn Prw,
        panel: &mut PanelState,
        presence: &mut Presence,
        #[cfg(feature = "dev")] dev_panes: &mut DevPanes,
    ) -> Option<Outside> {
        match choice {
            Choice::OpenWindow => presence.show(ctx),
            Choice::CheckNow => return Some(Outside::CheckNow),
            Choice::PowerOn => return panel.go(PanelGo::Power, prw),
            Choice::Settings | Choice::Uninstall => return Some(Outside::Pane(Pane::Settings)),
            Choice::Update => return Some(Outside::Update),
            Choice::ToggleLogin => {
                if self.toggle_login() {
                    presence.show(ctx);
                }
            }
            Choice::Quit => {
                self.ensure_quit_reason("tray menu");
                let out = panel.go(PanelGo::Quit, prw);
                if panel.asking.is_some() {
                    presence.show(ctx);
                }
                return out;
            }
            #[cfg(feature = "dev")]
            Choice::DevPauseAll => {
                dev_panes.tray_choose(ctx, prw_dev::tray::menu::Press::PauseAll);
            }
            #[cfg(feature = "dev")]
            Choice::DevResumeAll => {
                dev_panes.tray_choose(ctx, prw_dev::tray::menu::Press::ResumeAll);
            }
            #[cfg(feature = "dev")]
            Choice::DevStopNow => {
                dev_panes.tray_choose(ctx, prw_dev::tray::menu::Press::StopNow);
                presence.show(ctx);
            }
            #[cfg(feature = "dev")]
            Choice::DevStopAfter => {
                dev_panes.tray_choose(ctx, prw_dev::tray::menu::Press::StopAfter);
            }
            #[cfg(feature = "dev")]
            Choice::DevStartAll => {
                dev_panes.tray_choose(ctx, prw_dev::tray::menu::Press::StartAll);
            }
        }
        None
    }

    pub fn poll_shell(
        &mut self,
        ctx: &Context,
        now: f64,
        uninstall_ran: Option<AppFate>,
        poll_every: Duration,
        presence: &mut Presence,
    ) -> Vec<String> {
        let polled = self.poll(ctx, now, uninstall_ran, poll_every);
        if polled.close_ends_app {
            presence.close_ends_the_app();
        }
        let mut cards = Vec::new();
        for told in polled.told {
            match told {
                Told::Exit => presence.quit(ctx),
                Told::Heard(Heard::Card(key)) => {
                    cards.push(key);
                    presence.show(ctx);
                }
                Told::Heard(Heard::Link(url)) => ctx.open_url(egui::OpenUrl::new_tab(url)),
                Told::Heard(Heard::Show) => presence.show(ctx),
            }
        }
        cards
    }
}
