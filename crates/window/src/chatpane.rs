// The Chat pane: the page's chat dock as one pane of the window, one chat at a time. The head has the chat's title and End chat
// session; the thread under it follows new messages while you are at its end, else a "↓ new" offers to take you there, and
// "New" divides what came since you last looked; above the box the use's own slot, which for the chat that drafts a ticket is its
// draft's row; at the bottom the box. Everything happens in the thread: a status is a line in it, never a bar beside it. A
// chat that is not open offers New ticket. It draws what `prw` gave and returns what was pressed.
use crate::chat::Thread;
use crate::chatbox::{BoxGo, ChatBox};
use crate::chatmessage::{MessageGo, MessageView, NewDivider};
use crate::chatstate::{ChatState, ChatUse};
use crate::draftrow::{DraftGo, DraftRow};
use crate::sessions::Watch;
use eframe::egui::{Align, Frame, Layout, Margin, Panel, RichText, ScrollArea, Ui};
use prw_core::clock;
use prw_ui::theme;
use prw_ui::widgets;

/// How far from the end still counts as at the end.
const NEAR: f32 = 80.0;

/// What the Chat pane asks of the window in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatGo {
    /// New ticket: the chat that drafts a Jira ticket opens.
    Open(ChatUse),
    Send,
    /// Send again, or Start the session and send.
    Again,
    Stop,
    /// End chat session.
    End,
    Undo(i64),
    /// A button of a card of the chat, by its message and label.
    Card(i64, String),
    /// Open terminal on a chat that did not answer: the Sessions pane shows its session's screen.
    Terminal(Watch),
    Draft(DraftGo),
}

/// The pane over the window's chat state.
pub struct ChatPane<'a> {
    pub state: &'a mut ChatState,
}

impl ChatPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        if self.state.id.is_none() {
            return self.empty(ui);
        }
        let mut go = None;
        let ended = self.state.record().is_some_and(|chat| chat.is_ended());
        self.dropped(ui);
        self.head(ui, &mut go);
        if !ended {
            Panel::bottom("chat_foot")
                .frame(
                    Frame::new()
                        .fill(t.bg)
                        .inner_margin(Margin::symmetric(theme::PAD as i8, theme::TIGHT_GAP as i8)),
                )
                .show_separator_line(false)
                .show(ui, |ui| self.foot(ui, &mut go));
        }
        self.thread(ui, &mut go);
        go
    }

    /// A chat that is not open: the way to open one.
    fn empty(&self, ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::WIDE_GAP);
        ui.horizontal(|ui| {
            ui.add_space(theme::PAD);
            ui.vertical(|ui| {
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
        });
        go
    }

    /// Files dropped on the window go into the box as rows, while the box is on.
    fn dropped(&mut self, ui: &mut Ui) {
        let on = self
            .state
            .record()
            .is_some_and(|chat| chat.off().is_empty() && !chat.is_ended());
        let files = ui.ctx().input(|input| input.raw.dropped_files.clone());
        if !on {
            return;
        }
        for file in files {
            self.state.input.attach_path(file.path());
        }
    }

    /// The title, and End chat session while the chat runs and its session is its own.
    fn head(&self, ui: &mut Ui, go: &mut Option<ChatGo>) {
        let t = theme::tokens(ui.ctx());
        let chat = self.state.record();
        Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::PAD as i8, theme::TIGHT_GAP as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(theme::HEAD_ROW - 2.0 * theme::TIGHT_GAP);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.state.title())
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ends = chat.is_some_and(|chat| !chat.is_ended() && !chat.borrowed);
                        if ends && ui.button("End chat session").clicked() {
                            *go = Some(ChatGo::End);
                        }
                    });
                });
            });
    }

    /// Above the box: "↓ new", the use's slot (the draft's row), then the box.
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

    /// The thread, the working line and the app's lines at its end.
    fn thread(&mut self, ui: &mut Ui, go: &mut Option<ChatGo>) {
        let Some(thread) = self.state.thread.clone() else {
            let words = self.state.failed.as_ref().map_or_else(
                || "Reading the chat\u{2026}".to_string(),
                |why| format!("The chat did not answer: {why}"),
            );
            let t = theme::tokens(ui.ctx());
            ui.add_space(theme::SMALL_GAP);
            ui.horizontal(|ui| {
                ui.add_space(theme::PAD);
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

    /// The end of the thread: the working line, a silent session, what `prw` refused and a chat that has ended.
    fn tail(&self, ui: &mut Ui, thread: &Thread, go: &mut Option<ChatGo>) {
        let t = theme::tokens(ui.ctx());
        let ended = thread.chat.is_ended();
        if thread.busy && !ended {
            ui.add_space(theme::SMALL_GAP);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                prw_ui::spin::Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                let mut words = thread.working.clone();
                if let Some(began) = clock::parse(&thread.now_since).filter(|_| !words.is_empty()) {
                    words.push_str(&format!(" \u{b7} {}", clock::held(clock::now() - began)));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(1));
                }
                ui.label(RichText::new(words).color(t.muted));
                if !thread.chat.borrowed && widgets::stop_link(ui, "Stop").clicked() {
                    *go = Some(ChatGo::Stop);
                }
            });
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

    fn system(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::SMALL_GAP);
        ui.vertical_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
    }
}
