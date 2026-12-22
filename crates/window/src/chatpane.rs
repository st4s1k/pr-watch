use crate::chatstate::ChatUse;
use crate::chattabs::ChatTabs;
use crate::chattabview::ChatTabView;
use crate::draftrow::DraftGo;
use crate::sessions::Watch;
use eframe::egui::{Frame, RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::surface::Held;
use prw_ui::tabs::{TabGo, TabStrip};
use prw_ui::theme;
use prw_ui::widgets;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum ChatGo {
    Open(ChatUse),
    Pick(usize),
    Hide(usize),
    Add,
    AskClear,
    Clear,
    Send,
    Say(String),
    Again,
    Stop,
    Undo(i64),
    Card(i64, String),
    Widget(i64, String),
    WidgetWrite(i64, String, Held),
    CloseWidget(i64),
    Round(String, serde_json::Value),
    Terminal(Watch),
    Draft(DraftGo),
    Files,
    Model(String, String),
    File(PathBuf),
    #[cfg(feature = "dev")]
    DevChat,
}

pub struct ChatPane<'a> {
    pub tabs: &'a mut ChatTabs,
    pub draft_on: bool,
}

impl ChatPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        crate::profile_fn!();
        let marks = self.tabs.marks();
        #[cfg(feature = "dev")]
        let dot = self
            .tabs
            .dev_chat_at()
            .map(|at| (at, theme::tokens(ui.ctx()).violet));
        #[cfg(not(feature = "dev"))]
        let dot = None;
        let opening = self.tabs.is_opening();
        let strip = if marks.len() < 2 {
            None
        } else {
            Frame::new()
                .inner_margin(theme::PANE_TIGHT_PAD)
                .show(ui, |ui| {
                    TabStrip {
                        tabs: &marks,
                        picked: self.tabs.picked,
                        dot,
                    }
                    .show_enabled(ui, !opening)
                })
                .inner
        };
        let shown = match self.tabs.current_mut() {
            Some(state) => ChatTabView {
                state,
                draft_on: self.draft_on,
            }
            .ui(ui),
            None => Self::empty(ui),
        };
        strip
            .map(|go| match go {
                TabGo::Pick(at) => ChatGo::Pick(at),
                TabGo::Hide(at) => ChatGo::Hide(at),
                TabGo::Add => ChatGo::Add,
            })
            .or(shown)
    }

    fn empty(ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::WIDE_GAP);
        Frame::new()
            .inner_margin(theme::PANE_TEXT_PAD)
            .show(ui, |ui| {
                ui.label(RichText::new("No chat is open.").color(t.muted));
                ui.label(RichText::new("A card's Chat button opens its chat here.").color(t.muted));
                ui.add_space(theme::SMALL_GAP);
                ui.horizontal(|ui| {
                    if widgets::main_button(ui, "New chat").clicked() {
                        go = Some(ChatGo::Add);
                    }
                    #[cfg(feature = "dev")]
                    if widgets::link(ui, "Dev chat", false).clicked() {
                        go = Some(ChatGo::DevChat);
                    }
                });
            });
        go
    }

    pub fn controls(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        let alone = self.tabs.marks().len() == 1;
        let opening = self.tabs.is_opening();
        let state = self.tabs.current_mut()?;
        let add = alone
            && ui
                .add_enabled_ui(!opening, |ui| {
                    widgets::icon_button(ui, Icon::Plus, "New chat", false)
                })
                .inner
                .clicked();
        add.then_some(ChatGo::Add).or(ChatTabView {
            state,
            draft_on: self.draft_on,
        }
        .controls(ui))
    }
}
