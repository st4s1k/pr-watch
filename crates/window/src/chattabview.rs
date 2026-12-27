use crate::chat::{AttachedUi, Message, Thread};
use crate::chatactivity::{ActivityView, TraceGo};
use crate::chatbox::{BoxGo, ChatBox};
use crate::chatchips::Chips;
use crate::chatmessage::{MessageGo, MessageView, NewDivider};
use crate::chatpane::ChatGo;
use crate::chatround::RoundState;
use crate::chatstate::ChatState;
use crate::draftrow::DraftRow;
use crate::longlist::LongList;
use crate::picturedialog::PictureDialog;
use crate::rowactions::RowAction;
use eframe::egui::{Align, Frame, IdSalt, Label, Layout, Margin, Panel, RichText, Ui};
use prw_types::clock;
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::surface::Node;
use prw_ui::theme;
use prw_ui::widgets;

const NEAR: f32 = 80.0;
const OVER_BOX_PAD: Margin = Margin {
    left: theme::PANE_PAD,
    right: theme::PANE_PAD,
    top: theme::NO_MARGIN,
    bottom: theme::SMALL_MARGIN,
};

pub const CLEAR_TITLE: &str = "Clear this chat?";
pub const CLEAR_SUB: &str = "Its thread leaves this tab and cannot be brought back.";
pub const CLEAR_YES: &str = "Clear";

pub struct ChatTabView<'a> {
    pub state: &'a mut ChatState,
    pub draft_on: bool,
}

impl ChatTabView<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<ChatGo> {
        if self.state.id.is_none() {
            return self.opening(ui);
        }
        let mut go = None;
        self.dropped(ui);
        let pane_height = ui.available_height();
        Panel::bottom("chat_foot")
            .frame(Frame::new())
            .show_separator_line(false)
            .show(ui, |ui| self.foot(ui, pane_height, &mut go));
        self.thread(ui, &mut go);
        PictureDialog::show(ui.ctx(), &mut self.state.picture);
        go
    }

    fn opening(&self, ui: &mut Ui) -> Option<ChatGo> {
        let t = theme::tokens(ui.ctx());
        let mut retry = false;
        ui.add_space(theme::WIDE_GAP);
        Frame::new()
            .inner_margin(theme::PANE_TEXT_PAD)
            .show(ui, |ui| {
                if self.state.note.is_empty() {
                    ui.label(RichText::new("Opening the chat\u{2026}").color(t.muted));
                } else {
                    ui.label(RichText::new(&self.state.note).color(t.red));
                    ui.add_space(theme::ROW_GAP);
                    if controls::plain_button(
                        ui,
                        Icon::Refresh.image(theme::ICON),
                        "Retry",
                        Kind::Plain,
                    )
                    .clicked()
                    {
                        retry = true;
                    }
                }
            });
        retry.then_some(ChatGo::Retry)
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
            self.state.input.queue_path(file.path(), false);
        }
    }

    pub fn controls(&self, ui: &mut Ui) -> Option<ChatGo> {
        let clearing = self.state.is_clearing();
        widgets::pending(ui, clearing, |ui| {
            if clearing {
                return ui
                    .add_enabled_ui(false, |ui| widgets::link(ui, "Clearing\u{2026}", false))
                    .inner;
            }
            ui.add_enabled_ui(self.state.id.is_some(), |ui| {
                widgets::icon_button(ui, Icon::CleanUp, "Clear this chat", false)
            })
            .inner
        })
        .clicked()
        .then_some(ChatGo::AskClear)
    }

    fn over_box<R>(ui: &mut Ui, part: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(OVER_BOX_PAD)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = theme::GAP;
                part(ui)
            })
            .inner
    }

    fn foot(&mut self, ui: &mut Ui, pane_height: f32, go: &mut Option<ChatGo>) {
        let foot_top = ui.cursor().top();
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        if self.state.away {
            let to_end = Self::over_box(ui, |ui| widgets::link(ui, "\u{2193} new", false));
            if to_end.clicked() {
                self.state.scroll.down = true;
            }
        }
        if self.state.drafts() && self.state.draft.is_shown() {
            let row = DraftRow {
                state: &self.state.draft,
                presses: !self.draft_on,
            };
            if let Some(draft) = Self::over_box(ui, |ui| row.show(ui)) {
                *go = Some(ChatGo::Draft(draft));
            }
        }
        let off = self.state.record().map_or("", |chat| chat.off());
        let busy = self.state.is_sending();
        let thread = self.state.thread.clone();
        let ended = thread.as_deref().is_some_and(|t| t.chat.is_ended());
        if thread.is_some() && !ended && off.is_empty() {
            let using = self.state.using.as_ref();
            if let Some(said) = Self::over_box(ui, |ui| Chips::show(ui, using)) {
                *go = Some(ChatGo::Say(said));
            }
        }
        let picking = self.state.is_picking();
        let box_id = self.state.box_id();
        let used_above = (ui.cursor().top() - foot_top).max(0.0);
        let box_room = (pane_height - used_above).max(0.0);
        let boxed = ChatBox {
            id: box_id,
            picking,
            input: &mut self.state.input,
            off,
            busy,
            model: thread.as_deref().map(|thread| &thread.model),
            working: thread.as_deref().is_some_and(|thread| thread.busy),
            pane_height: box_room,
        }
        .show(ui);
        if std::mem::take(&mut self.state.focus) {
            ui.memory_mut(|memory| memory.request_focus(box_id));
        }
        match boxed {
            Some(BoxGo::Send) => *go = Some(ChatGo::Send),
            Some(BoxGo::Pick) => *go = Some(ChatGo::Files),
            Some(BoxGo::Picture(at)) => {
                self.state.picture = self.state.input.rows.get(at).and_then(|row| {
                    row.thumb().map(|source| PictureDialog {
                        name: row.title(),
                        source,
                    })
                });
            }
            Some(BoxGo::Model(model, effort)) => *go = Some(ChatGo::Model(model, effort)),
            None => {}
        }
    }

    fn thread(&mut self, ui: &mut Ui, go: &mut Option<ChatGo>) {
        let Some(thread) = self.state.thread.clone() else {
            let t = theme::tokens(ui.ctx());
            ui.add_space(theme::SMALL_GAP);
            Frame::new()
                .inner_margin(theme::PANE_TEXT_PAD)
                .show(ui, |ui| match &self.state.failed {
                    Some(why) => {
                        ui.label(
                            RichText::new(format!("The chat did not answer: {why}")).color(t.red),
                        );
                        ui.add_space(theme::ROW_GAP);
                        if controls::plain_button(
                            ui,
                            Icon::Refresh.image(theme::ICON),
                            "Retry",
                            Kind::Plain,
                        )
                        .clicked()
                        {
                            *go = Some(ChatGo::Retry);
                        }
                    }
                    None => {
                        ui.label(RichText::new("Reading the chat\u{2026}").color(t.muted));
                    }
                });
            return;
        };
        let divider = self.state.divider();
        let down = std::mem::take(&mut self.state.scroll.down);
        let shown = LongList::area()
            .id_salt(("chat_thread", &self.state.id))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                Frame::new()
                    .inner_margin(theme::PANE_TEXT_PAD)
                    .show(ui, |ui| {
                        self.messages(ui, &thread, divider, go);
                        self.chips(ui, &thread, go);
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
        let ready = self.state.draft.is_ready();
        let shown: Vec<&Message> = thread
            .messages
            .iter()
            .filter(|message| {
                !message.is_chips()
                    && (message.kind != "draft" || (ready && !Thread::is_empty_draft(message)))
            })
            .collect();
        if shown.is_empty() && self.state.sending.is_none() {
            Self::system(ui, "No messages yet.");
        }
        let last = thread.messages.last().map(|last| last.n);
        LongList::new(("chat", &self.state.id), "Chat", "message")
            .sticks(true)
            .show(
                ui,
                shown.len(),
                |at| IdSalt::new(shown[at].n),
                |ui, at| self.message(ui, shown[at], last, divider, go),
            );
        if let Some(sending) = &self.state.sending {
            let view = MessageView {
                message: &sending.message,
                last: true,
                run: false,
                widget: None,
                trace_open: false,
                round: RoundState::Ready,
            };
            let _ = view.show(ui);
        }
    }

    fn chips(&self, ui: &mut Ui, thread: &Thread, go: &mut Option<ChatGo>) {
        if thread
            .messages
            .iter()
            .any(|message| !message.is_chips() && (message.is_yours() || message.is_the_sessions()))
        {
            return;
        }
        let Some(message) = thread
            .messages
            .iter()
            .rfind(|message| message.is_chips() && !message.fields.closed)
        else {
            return;
        };
        let Some(shown) = self.state.surfaces.get(&message.n) else {
            return;
        };
        let node = shown.node();
        let Node::Row { children, .. } = &node else {
            return;
        };
        let buttons: Vec<(&String, String)> = children
            .iter()
            .filter_map(|child| {
                if let Node::Button { id, face, .. } = child {
                    let label = face.words();
                    (!label.is_empty() && !Chips::has_label(self.state.using.as_ref(), &label))
                        .then_some((id, label))
                } else {
                    None
                }
            })
            .collect();
        if buttons.is_empty() {
            return;
        }
        ui.add_space(theme::SMALL_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            for (id, label) in buttons {
                if RowAction::chip(ui, &label).clicked() {
                    *go = Some(ChatGo::Widget(message.n, id.clone()));
                }
            }
        });
    }

    fn message(
        &mut self,
        ui: &mut Ui,
        message: &Message,
        last: Option<i64>,
        divider: Option<i64>,
        go: &mut Option<ChatGo>,
    ) {
        let fresh = divider == Some(message.n);
        if fresh {
            NewDivider::show(ui);
        }
        let closing = self.state.closing.contains(&message.n);
        let round = if self.state.is_acting() {
            RoundState::Acting
        } else {
            RoundState::Ready
        };
        let view = MessageView {
            widget: self.state.surfaces.get(&message.n).filter(|_| !closing),
            message,
            last: last == Some(message.n),
            run: message.run && !fresh,
            trace_open: self.state.open_traces.contains(&message.n),
            round,
        };
        match view.show(ui) {
            Some(MessageGo::Undo(n)) => *go = Some(ChatGo::Undo(n)),
            Some(MessageGo::Again) => *go = Some(ChatGo::Again),
            Some(MessageGo::Card(label)) => *go = Some(ChatGo::Card(message.n, label)),
            Some(MessageGo::Widget(id)) => *go = Some(ChatGo::Widget(message.n, id)),
            Some(MessageGo::WidgetWrite(id, held)) => {
                *go = Some(ChatGo::WidgetWrite(message.n, id, held));
            }
            Some(MessageGo::CloseWidget) => *go = Some(ChatGo::CloseWidget(message.n)),
            Some(MessageGo::Picture(at)) => {
                self.state.picture = message.fields.attachments.get(at).and_then(|one| {
                    one.thumb().map(|source| PictureDialog {
                        name: one.name.clone(),
                        source,
                    })
                });
            }
            Some(MessageGo::Round(marks)) => {
                *go = Some(ChatGo::Round(message.fields.key.clone(), marks));
            }
            Some(MessageGo::Reply) => {
                let box_id = self.state.box_id();
                ui.memory_mut(|memory| memory.request_focus(box_id));
            }
            Some(MessageGo::Quote(words)) => {
                self.state.input.quote(&words);
                let box_id = self.state.box_id();
                ui.memory_mut(|memory| memory.request_focus(box_id));
            }
            Some(MessageGo::ToggleTrace) => self.state.toggle_trace(message.n),
            Some(MessageGo::File(file)) => *go = Some(ChatGo::File(file)),
            None => {}
        }
    }

    fn tail(&mut self, ui: &mut Ui, thread: &Thread, go: &mut Option<ChatGo>) {
        let t = theme::tokens(ui.ctx());
        let ended = thread.chat.is_ended();
        if thread.busy && !ended {
            ui.add_space(theme::SMALL_GAP);
            match self.working_row(ui, thread) {
                Some(TraceGo::Stop) => *go = Some(ChatGo::Stop),
                Some(TraceGo::File(file)) => *go = Some(ChatGo::File(file)),
                Some(TraceGo::Fold) | None => {}
            }
        }
        if thread.no_answer {
            let words = if thread.terminal.is_some() {
                "No answer after 10 minutes. The terminal shows what the session does."
            } else {
                "No answer after 10 minutes."
            };
            Self::system(ui, words);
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

    fn working_row(&mut self, ui: &mut Ui, thread: &Thread) -> Option<TraceGo> {
        if let Some(activity) = thread.activity.as_ref() {
            let secs = activity.live_secs(clock::now());
            if !activity.summary(secs).is_empty() {
                let stopping = self.state.is_stopping();
                return ActivityView { activity }.working_row(
                    ui,
                    &mut self.state.live_trace_open,
                    &thread.working,
                    &thread.now_since,
                    !thread.chat.borrowed,
                    |ui| Self::stop_button(ui, stopping),
                );
            }
        }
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
                let stopped =
                    !thread.chat.borrowed && Self::stop_button(ui, self.state.is_stopping());
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(words).color(t.muted)).truncate());
                });
                stopped.then_some(TraceGo::Stop)
            })
            .inner
        })
        .inner
    }

    fn stop_button(ui: &mut Ui, stopping: bool) -> bool {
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
