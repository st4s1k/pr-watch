use crate::chat::Thread;
use crate::chatbox::{BoxGo, ChatBox};
use crate::chatmessage::{MessageGo, MessageView, NewDivider};
use crate::chatstate::{ChatState, ChatUse};
use crate::draftrow::{DraftGo, DraftRow};
use crate::sessions::Watch;
use eframe::egui::{Align, Button, Frame, Label, Layout, Margin, Panel, RichText, ScrollArea, Ui};
use prw_core::clock;
use prw_ui::theme;
use prw_ui::widgets;

const NEAR: f32 = 80.0;

#[derive(Clone, Debug, PartialEq)]
pub enum ChatGo {
    Open(ChatUse),
    Send,
    Again,
    Stop,
    End,
    Undo(i64),
    Card(i64, String),
    Terminal(Watch),
    Draft(DraftGo),
}

pub struct ChatPane<'a> {
    pub state: &'a mut ChatState,
}

impl ChatPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        if self.state.id.is_none() {
            return self.empty(ui);
        }
        let mut go = None;
        self.dropped(ui);
        Panel::bottom("chat_foot")
            .frame(
                Frame::new()
                    .fill(t.bg)
                    .inner_margin(Margin::symmetric(theme::PAD as i8, theme::TIGHT_GAP as i8)),
            )
            .show_separator_line(false)
            .show(ui, |ui| self.foot(ui, &mut go));
        self.thread(ui, &mut go);
        go
    }

    fn empty(&self, ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::WIDE_GAP);
        Frame::new()
            .inner_margin(Margin::symmetric(theme::PAD as i8, theme::NO_MARGIN))
            .show(ui, |ui| {
                if self.state.is_opening() {
                    ui.label(RichText::new("Opening the chat\u{2026}").color(t.muted));
                    return;
                }
                ui.label(RichText::new("No chat is open.").color(t.text));
                ui.label(
                    RichText::new("A ticket's Chat button on My tickets opens its chat here.")
                        .color(t.muted),
                );
                ui.add_space(theme::SMALL_GAP);
                if ui.button("New ticket").clicked() {
                    go = Some(ChatGo::Open(ChatUse::new_ticket()));
                }
                if !self.state.note.is_empty() {
                    ui.label(RichText::new(&self.state.note).color(t.red));
                }
            });
        go
    }

    fn dropped(&mut self, ui: &mut Ui) {
        let on = self
            .state
            .record()
            .is_some_and(|chat| chat.off().is_empty());
        let files = ui.ctx().input(|input| input.raw.dropped_files.clone());
        if !on {
            return;
        }
        for file in files {
            self.state.input.attach_path(file.path());
        }
    }

    pub fn controls(&self, ui: &mut Ui) -> Option<ChatGo> {
        let ends = self
            .state
            .record()
            .is_some_and(|chat| chat.state == "started" && !chat.borrowed);
        if !ends {
            return None;
        }
        let ending = self.state.is_ending();
        let words = if ending {
            "Ending\u{2026}"
        } else {
            "End chat session"
        };
        widgets::pending(ui, ending, |ui| ui.add_enabled(!ending, Button::new(words)))
            .clicked()
            .then_some(ChatGo::End)
    }

    fn foot(&mut self, ui: &mut Ui, go: &mut Option<ChatGo>) {
        if self.state.away && ui.button("\u{2193} new").clicked() {
            self.state.scroll_down = true;
        }
        if self.state.drafts() && self.state.draft.is_shown() {
            if let Some(draft) = (DraftRow {
                state: &self.state.draft,
            })
            .show(ui)
            {
                *go = Some(ChatGo::Draft(draft));
            }
        }
        let off = self.state.record().map_or("", |chat| chat.off());
        let busy = self.state.is_sending();
        let boxed = ChatBox {
            input: &mut self.state.input,
            off,
            busy,
        }
        .show(ui);
        if boxed == Some(BoxGo::Send) {
            *go = Some(ChatGo::Send);
        }
    }

    fn thread(&mut self, ui: &mut Ui, go: &mut Option<ChatGo>) {
        let Some(thread) = self.state.thread.clone() else {
            let words = self.state.failed.as_ref().map_or_else(
                || "Reading the chat\u{2026}".to_string(),
                |why| format!("The chat did not answer: {why}"),
            );
            let t = theme::tokens(ui.ctx());
            ui.add_space(theme::SMALL_GAP);
            Frame::new()
                .inner_margin(Margin::symmetric(theme::PAD as i8, theme::NO_MARGIN))
                .show(ui, |ui| {
                    ui.label(RichText::new(words).color(t.muted));
                });
            return;
        };
        let divider = self.state.divider();
        let down = std::mem::take(&mut self.state.scroll_down);
        let shown = ScrollArea::vertical()
            .id_salt("chat_thread")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                Frame::new()
                    .inner_margin(Margin::symmetric(theme::PAD as i8, theme::NO_GAP as i8))
                    .show(ui, |ui| {
                        self.messages(ui, &thread, divider, go);
                        self.tail(ui, &thread, go);
                        ui.add_space(theme::SMALL_GAP);
                        if down {
                            ui.scroll_to_cursor(Some(Align::BOTTOM));
                        }
                    });
            });
        let at_end = shown.state.clamped_offset().y + shown.inner_rect.height()
            >= shown.content_size.y - NEAR;
        self.state.scrolled(at_end);
    }

    fn messages(
        &mut self,
        ui: &mut Ui,
        thread: &Thread,
        divider: Option<i64>,
        go: &mut Option<ChatGo>,
    ) {
        for message in &thread.messages {
            if message.kind == "draft"
                && (Thread::is_empty_draft(message) || !self.state.draft.is_ready())
            {
                continue;
            }
            let fresh = divider == Some(message.n);
            if fresh {
                NewDivider::show(ui);
            }
            let view = MessageView {
                message,
                last: thread
                    .messages
                    .last()
                    .is_some_and(|last| last.n == message.n),
                run: message.run && !fresh,
            };
            match view.show(ui) {
                Some(MessageGo::Undo(n)) => *go = Some(ChatGo::Undo(n)),
                Some(MessageGo::Again) => *go = Some(ChatGo::Again),
                Some(MessageGo::Card(label)) => *go = Some(ChatGo::Card(message.n, label)),
                Some(MessageGo::Quote(words)) => {
                    self.state.input.quote(&words);
                    ui.memory_mut(|memory| memory.request_focus(ChatBox::id()));
                }
                None => {}
            }
        }
    }

    fn tail(&self, ui: &mut Ui, thread: &Thread, go: &mut Option<ChatGo>) {
        let t = theme::tokens(ui.ctx());
        let ended = thread.chat.is_ended();
        if thread.busy && !ended {
            ui.add_space(theme::SMALL_GAP);
            if self.working_row(ui, thread) {
                *go = Some(ChatGo::Stop);
            }
        }
        if thread.no_answer {
            Self::system(ui, "No answer after 10 minutes.");
            if let Some(session) = &thread.terminal {
                ui.vertical_centered(|ui| {
                    if widgets::link(ui, "Open terminal", false).clicked() {
                        *go = Some(ChatGo::Terminal(session.clone()));
                    }
                });
            }
        }
        if !self.state.note.is_empty() {
            ui.vertical_centered(|ui| ui.label(RichText::new(&self.state.note).color(t.red)));
        }
        if ended {
            Self::system(ui, "This chat has ended.");
        }
    }

    fn working_row(&self, ui: &mut Ui, thread: &Thread) -> bool {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            prw_ui::spin::Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            let began = clock::parse(&thread.now_since).filter(|_| !thread.working.is_empty());
            let words = match began {
                Some(began) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(1));
                    format!(
                        "{} \u{b7} {}",
                        thread.working,
                        clock::held(clock::now() - began)
                    )
                }
                None => thread.working.clone(),
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let stopped = !thread.chat.borrowed && self.stop(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(words).color(t.muted)).truncate());
                });
                stopped
            })
            .inner
        })
        .inner
    }

    fn stop(&self, ui: &mut Ui) -> bool {
        let stopping = self.state.is_stopping();
        let words = if stopping { "Stopping\u{2026}" } else { "Stop" };
        widgets::pending(ui, stopping, |ui| {
            ui.add_enabled_ui(!stopping, |ui| widgets::stop_link(ui, words))
                .inner
        })
        .clicked()
    }

    fn system(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::SMALL_GAP);
        ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
    }
}
