// One message of a chat's thread, by who wrote it and its kind. You and the session: a bubble (yours at the right, the session's
// at the left, no mark and no name: the chat's head says who), the words as Jira shows them and the time at its bottom right.
// The session's say and ask have "Read in <sources>" as the bubble's last line and, pointed at, Copy and Quote; a right click opens
// the same in a menu. An ask has the amber edge and, while it is the last message, "Waits for you" before the time. A changed
// line: old struck, new green, Undo where the session gave a token. The app's own lines (status) are centred, some with a button
// (Start the session and send). Any other kind is the use's: a bubble with its label, title and the buttons `prw` says it still
// shows. `prw` worked out which messages sit close together and which cards still wait.
use crate::chat::{Attached, Form, Message, Source};
use crate::chattext::ChatView;
use eframe::egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, OpenUrl, RichText, Sense, Stroke, Ui,
    UiBuilder, Vec2,
};
use prw_ui::controls;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

/// How wide a bubble may be, of the thread's width.
const BUBBLE_SHARE: f32 = 0.88;

/// What a press on a message asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageGo {
    /// Undo on the change of message `n`.
    Undo(i64),
    /// The words of a message quoted into the box.
    Quote(String),
    /// A button of a card, by its label.
    Card(String),
    /// Send again, or Start the session and send.
    Again,
}

/// One message drawn. `last` is the thread's last message, `cards_off` says the chat acts on its cards elsewhere.
pub struct MessageView<'a> {
    pub message: &'a Message,
    pub last: bool,
    /// The message follows the same sender's closely, and no "New" divider stands between them.
    pub run: bool,
}

impl MessageView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<MessageGo> {
        crate::profile_fn!();
        let gap = if self.run {
            theme::TIGHT_GAP
        } else {
            theme::SMALL_GAP
        };
        ui.add_space(gap);
        match self.message.form() {
            Form::Status => self.status(ui),
            Form::Changed => self.changed(ui),
            Form::Working => None,
            Form::Says | Form::Asks | Form::Card => self.bubble(ui),
        }
    }

    /// A line of the app, centred; its button starts the session again.
    fn status(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let action = match self.message.fields.action.as_str() {
            "send-again" => Some("Send again"),
            "" => None,
            _ => Some("Start the session and send"),
        };
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(&self.message.text).color(t.muted));
            if let Some(words) = action {
                if widgets::link(ui, words, false).clicked() {
                    go = Some(MessageGo::Again);
                }
            }
        });
        go
    }

    /// A change the session made: a dot, its words, the old struck and the new green, then Undo and the time.
    fn changed(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let (message, fields) = (self.message, &self.message.fields);
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            controls::dot(ui, t.green, true);
            ui.label(RichText::new(&message.text).color(t.muted));
            if let (Some(old), Some(new)) = (&fields.old, &fields.new) {
                ui.label(RichText::new(old).color(t.red).strikethrough());
                ui.label(RichText::new("\u{2192}").color(t.faint));
                ui.label(RichText::new(new).color(t.green));
            }
            if fields.undone {
                ui.label(RichText::new("Undone").color(t.faint));
            } else if message.can_undo() && widgets::link(ui, "Undo", false).clicked() {
                go = Some(MessageGo::Undo(message.n));
            }
            ui.label(RichText::new(message.clock()).color(t.faint));
        });
        go
    }

    /// The bubble's fill and edge: yours blue, the session's raised, an ask edged in amber.
    fn paint(&self, t: &Palette) -> (Color32, Stroke) {
        let edge = |colour: Color32| Stroke::new(theme::KIT_STROKE, colour);
        match self.message.form() {
            Form::Asks => (t.raised, edge(t.amber)),
            Form::Card => (t.bg, edge(t.edge)),
            Form::Says if self.message.is_yours() => (t.blue_wash, edge(t.blue_edge)),
            Form::Says | Form::Status | Form::Changed | Form::Working => (t.raised, Stroke::NONE),
        }
    }

    /// The words of the session or you, or a card of the chat's use.
    fn bubble(&self, ui: &mut Ui) -> Option<MessageGo> {
        let t = theme::tokens(ui.ctx());
        let message = self.message;
        let (fill, stroke) = self.paint(t);
        let wide = (ui.available_width() * BUBBLE_SHARE).max(theme::DIALOG_LIST);
        let layout = if message.is_yours() {
            Layout::right_to_left(Align::TOP)
        } else {
            Layout::left_to_right(Align::TOP)
        };
        let mut go = None;
        ui.with_layout(layout, |ui| {
            let shown = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
                Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(theme::CARD_CORNER))
                    .inner_margin(Margin::symmetric(
                        theme::SMALL_GAP as i8,
                        theme::TIGHT_GAP as i8 * 2,
                    ))
                    .show(ui, |ui| {
                        ui.set_max_width(wide);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| self.inside(ui, &mut go));
                    })
            });
            let menu_text = message.text.clone();
            let says = matches!(message.form(), Form::Says | Form::Asks);
            if says {
                shown.response.context_menu(|ui| {
                    if ui.button("Copy message").clicked() {
                        ui.ctx().copy_text(menu_text.clone());
                        ui.close();
                    }
                    if message.is_the_sessions() && ui.button("Quote message").clicked() {
                        go = Some(MessageGo::Quote(menu_text.clone()));
                        ui.close();
                    }
                });
            }
        });
        go
    }

    fn inside(&self, ui: &mut Ui, go: &mut Option<MessageGo>) {
        let t = theme::tokens(ui.ctx());
        let message = self.message;
        let form = message.form();
        if !message.fields.attachments.is_empty() {
            Self::attached(ui, &message.fields.attachments);
        }
        if form == Form::Card {
            let label = if message.fields.label.is_empty() {
                &message.kind
            } else {
                &message.fields.label
            };
            ui.label(RichText::new(label).color(t.muted).small());
            if !message.fields.title.is_empty() {
                ui.label(
                    RichText::new(&message.fields.title)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
            }
        }
        if !message.text.is_empty() {
            ChatView {
                text: &message.text,
            }
            .show(ui);
        }
        if form == Form::Card && !message.buttons.is_empty() {
            ui.horizontal(|ui| {
                for (at, label) in message.buttons.iter().enumerate() {
                    let pressed = if at == 0 {
                        widgets::main_button(ui, label).clicked()
                    } else {
                        ui.button(label).clicked()
                    };
                    if pressed {
                        *go = Some(MessageGo::Card(label.clone()));
                    }
                }
            });
        }
        if form == Form::Says && message.is_the_sessions() && !message.fields.sources.is_empty() {
            Self::sources(ui, &message.fields.sources);
        }
        self.foot(ui, go);
    }

    /// "Read in RetentionJob:88 and ABC-4816": a source with a link opens it.
    fn sources(ui: &mut Ui, sources: &[Source]) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(RichText::new("Read in").color(t.muted));
            for (at, source) in sources.iter().enumerate() {
                if at > 0 {
                    let word = if at == sources.len() - 1 { " and" } else { "," };
                    ui.label(RichText::new(word).color(t.muted));
                }
                let web = source.link.starts_with("http://") || source.link.starts_with("https://");
                if web {
                    if widgets::link(ui, &source.label, true).clicked() {
                        ui.ctx().open_url(OpenUrl::new_tab(&source.link));
                    }
                } else {
                    ui.label(RichText::new(&source.label).color(t.muted));
                }
            }
        });
    }

    fn attached(ui: &mut Ui, list: &[Attached]) {
        let t = theme::tokens(ui.ctx());
        for one in list {
            let mark = if one.is_text() { "Text" } else { "File" };
            ui.label(RichText::new(format!("{mark}: {}", one.name)).color(t.muted));
        }
    }

    /// The bubble's last line: Copy and Quote while the session's words are pointed at, "Waits for you" and the time at the right.
    fn foot(&self, ui: &mut Ui, go: &mut Option<MessageGo>) {
        let t = theme::tokens(ui.ctx());
        let message = self.message;
        let says = matches!(message.form(), Form::Says | Form::Asks) && message.is_the_sessions();
        let waits = message.form() == Form::Asks && self.last;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            if says && ui.rect_contains_pointer(ui.max_rect().expand(theme::SMALL_GAP)) {
                if widgets::link(ui, "Copy", false).clicked() {
                    ui.ctx().copy_text(message.text.clone());
                }
                if widgets::link(ui, "Quote", false).clicked() {
                    *go = Some(MessageGo::Quote(message.text.clone()));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(message.clock()).color(t.faint).small());
                if waits {
                    ui.label(
                        RichText::new("Waits for you")
                            .color(t.amber)
                            .small()
                            .italics(),
                    );
                }
            });
        });
    }
}

/// The "New" divider before the first message that came since you looked.
pub struct NewDivider;

impl NewDivider {
    pub fn show(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::SMALL_GAP);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::ROW), Sense::hover());
        response.widget_info(|| {
            eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Label, true, "New")
        });
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            Stroke::new(1.0, t.blue_edge),
        );
        let galley =
            ui.painter()
                .layout_no_wrap("New".into(), theme::semibold(theme::SMALL), t.blue);
        let label = eframe::egui::Rect::from_center_size(
            rect.center(),
            galley.size() + Vec2::new(theme::WIDE_GAP, 0.0),
        );
        ui.painter().rect_filled(label, 0.0, t.bg);
        ui.painter()
            .galley(label.center() - galley.size() / 2.0, galley, t.blue);
    }
}
