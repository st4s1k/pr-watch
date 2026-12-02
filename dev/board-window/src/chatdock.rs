use crate::chatprw::{ChatPrw, TITLE};
use crate::cmds::devhome::DevHome;
use crate::devchat::DevChat;
use crate::settle::{FLAG, STALE_SECS};
use crate::theme::{semibold, BODY, TEXT};
use eframe::egui::{self, Align, Layout, RichText, Ui};
use prw_window::chatpane::ChatPane;
use prw_window::chatstate::{ChatState, ChatUse};
use prw_window::chattabs::ChatTabs;
use prw_window::chattabview::ChatTabView;
use prw_window::desk::NoDesk;
use prw_window::prw::Prw;
use std::path::Path;
use std::time::{Duration, SystemTime};

const HEAD: f32 = 22.0;
const WIDTH: f32 = 380.0;

#[derive(Default)]
pub struct ChatDock {
    pub open: bool,
    pub tabs: Option<ChatTabs>,
    pub prw: Option<Box<dyn Prw>>,
    pub busy_at: Option<SystemTime>,
    restart: bool,
}

impl ChatDock {
    pub fn show(&mut self, ui: &mut Ui, tools: &Path) {
        if !self.open {
            return;
        }
        egui::Panel::right("dev chat")
            .resizable(true)
            .default_size(WIDTH)
            .show(ui, |ui| self.ui(ui, tools));
    }

    pub fn ui(&mut self, ui: &mut Ui, tools: &Path) {
        let ctx = ui.ctx().clone();
        let prw = self
            .prw
            .get_or_insert_with(|| Box::new(ChatPrw::new(tools, ctx.clone())));
        let tabs = self.tabs.get_or_insert_with(|| {
            let mut tabs = ChatTabs::default();
            tabs.open(
                &**prw,
                ChatUse {
                    args: ChatPrw::args(&ChatPrw::checkout(tools)),
                    title: TITLE.into(),
                },
            );
            tabs
        });
        let now = ui.input(|input| input.time);
        tabs.poll(&**prw, now, true, false);
        tabs.forget(&ctx);
        if let Some(wait) = tabs.next_wait(now, true, false) {
            ctx.request_repaint_after(Duration::from_secs_f64(wait.max(0.0)));
        }
        let mut go = None;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), HEAD),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(TITLE).font(semibold(BODY)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    go = ChatPane { tabs: &mut *tabs }.controls(ui);
                });
            },
        );
        if let Some(state) = tabs.current_mut() {
            go = ChatTabView { state: &mut *state }.ui(ui).or(go);
            if let Some(url) = state.go(&**prw, &NoDesk, go) {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            }
        }
        self.settle_check(tools, SystemTime::now());
    }

    pub fn settle_check(&mut self, tools: &Path, now: SystemTime) {
        let (Some(tabs), Some(prw)) = (self.tabs.as_mut(), self.prw.as_deref()) else {
            return;
        };
        let Some(state) = tabs.current_mut() else {
            return;
        };
        if self.restart && !state.is_clearing() {
            self.restart = false;
            state.start_again(prw);
            return;
        }
        if Self::busy(state) {
            self.busy_at.get_or_insert(now);
            return;
        }
        let Some(busy_at) = self.busy_at.take() else {
            return;
        };
        if Self::fresh_flag(tools, busy_at, now) {
            state.clear(prw);
            self.restart = true;
        }
    }

    fn busy(state: &ChatState) -> bool {
        state.thread.as_ref().is_some_and(|thread| thread.busy)
    }

    fn fresh_flag(tools: &Path, busy_at: SystemTime, now: SystemTime) -> bool {
        let flag = DevHome::of(tools).join(FLAG);
        let Ok(made) = std::fs::metadata(&flag).and_then(|meta| meta.modified()) else {
            return false;
        };
        let young = now
            .duration_since(made)
            .map_or(true, |age| age.as_secs() <= STALE_SECS);
        let mine = std::fs::read_to_string(&flag).is_ok_and(|owner| DevChat::is_name(owner.trim()));
        mine && made >= busy_at && young && std::fs::remove_file(&flag).is_ok()
    }
}
