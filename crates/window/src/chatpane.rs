use crate::chatstate::ChatUse;
use crate::chattabs::ChatTabs;
use crate::chattabview::ChatTabView;
use crate::draftrow::DraftGo;
use crate::sessions::Watch;
use eframe::egui::{Frame, RichText, Ui};
use prw_ui::surface::Held;
use prw_ui::tabs::{AddButton, TabGo, TabStrip};
use prw_ui::theme;

#[derive(Clone, Debug, PartialEq)]
pub enum ChatGo {
    Open(ChatUse),
    Pick(usize),
    Hide(usize),
    Add,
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
    Terminal(Watch),
    Draft(DraftGo),
    Files,
    #[cfg(feature = "dev")]
    DevChat,
}

#[cfg(feature = "dev")]
const KINDS: &[&str] = &["Dev chat"];
#[cfg(not(feature = "dev"))]
const KINDS: &[&str] = &[];

pub struct ChatPane<'a> {
    pub tabs: &'a mut ChatTabs,
}

impl ChatPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        crate::profile_fn!();
        let marks = self.tabs.marks();
        let strip = if marks.len() < 2 {
            None
        } else {
            Frame::new()
                .inner_margin(theme::PANE_TIGHT_PAD)
                .show(ui, |ui| {
                    TabStrip {
                        tabs: &marks,
                        picked: self.tabs.picked,
                        extra: KINDS,
                    }
                    .show(ui)
                })
                .inner
        };
        let shown = match self.tabs.current_mut() {
            Some(state) => ChatTabView { state }.ui(ui),
            None => Self::empty(ui),
        };
        strip.map(Self::asked).or(shown)
    }

    fn asked(go: TabGo) -> ChatGo {
        match go {
            TabGo::Pick(at) => ChatGo::Pick(at),
            TabGo::Hide(at) => ChatGo::Hide(at),
            TabGo::Add => ChatGo::Add,
            #[cfg(feature = "dev")]
            TabGo::Extra(_) => ChatGo::DevChat,
            #[cfg(not(feature = "dev"))]
            TabGo::Extra(_) => ChatGo::Add,
        }
    }

    fn empty(ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::WIDE_GAP);
        Frame::new()
            .inner_margin(theme::PANE_TEXT_PAD)
            .show(ui, |ui| {
                ui.label(RichText::new("No chat is open.").color(t.text));
                ui.label(RichText::new("A card's Chat button opens its chat here.").color(t.muted));
                ui.add_space(theme::SMALL_GAP);
                ui.horizontal(|ui| {
                    if ui.button("New chat").clicked() {
                        go = Some(ChatGo::Add);
                    }
                    #[cfg(feature = "dev")]
                    if ui.button("Dev chat").clicked() {
                        go = Some(ChatGo::DevChat);
                    }
                });
            });
        go
    }

    pub fn controls(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        let alone = self.tabs.marks().len() == 1;
        let state = self.tabs.current_mut()?;
        let add = if alone {
            AddButton { extra: KINDS }.show(ui).map(Self::asked)
        } else {
            None
        };
        add.or(ChatTabView { state }.controls(ui))
    }
}
