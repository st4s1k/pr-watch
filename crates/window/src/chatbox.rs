// The reply box of a chat: your words, what you attach, Send. Ctrl+Return (⌘Return on a Mac) adds the message; Return adds a
// line. The plus opens a menu: Picture or file… (a file dropped on the chat is read whole, up to 8 MB) and Text… (its own field
// and an optional name, so a long text stays out of the message). A paste over 500 characters becomes a text row at once; its
// "Keep it in the message" puts it back as you typed. Each attachment is a row above the words: show (a text) and ×.
use crate::chatinput::{AddText, ChatInput, Row, LONG};
use eframe::egui::{
    Align, Event, Frame, Id, Key, Layout, Margin, Modifiers, RichText, TextEdit, Ui,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

/// What the box asks: nothing, or a send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxGo {
    Send,
}

/// The box over the chat's input. `off` is why the box is off ("" while it is on), `busy` that a send runs.
pub struct ChatBox<'a> {
    pub input: &'a mut ChatInput,
    pub off: &'a str,
    pub busy: bool,
}

impl ChatBox<'_> {
    /// The field's id, so that a Quote can give it the focus.
    pub fn id() -> Id {
        Id::unique("chat_box_field")
    }

    pub fn show(&mut self, ui: &mut Ui) -> Option<BoxGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::TIGHT_GAP);
        if self.input.adding.is_some() {
            self.adding(ui);
        }
        self.rows(ui);
        let id = Self::id();
        let focused = ui.memory(|memory| memory.has_focus(id));
        if focused {
            let (send, pasted) = ui.input_mut(|input| {
                let send = input.consume_key(Modifiers::COMMAND, Key::Enter);
                let mut pasted = None;
                input.events.retain(|event| match event {
                    Event::Paste(words) if words.chars().count() > LONG => {
                        pasted = Some(words.clone());
                        false
                    }
                    _ => true,
                });
                (send, pasted)
            });
            if let Some(words) = pasted {
                self.input.is_pasted_away(&words);
            }
            if send && self.input.ready(!self.off.is_empty(), self.busy) {
                go = Some(BoxGo::Send);
            }
        }
        let hint = if self.off.is_empty() {
            "Message"
        } else {
            self.off
        };
        ui.add(
            TextEdit::multiline(&mut self.input.text)
                .id(id)
                .hint_text(hint)
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .char_limit(20_000)
                .interactive(self.off.is_empty()),
        )
        .accessible_name("Message");
        if !self.input.why.is_empty() {
            ui.label(RichText::new(&self.input.why).color(t.red));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            self.attach(ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready = self.input.ready(!self.off.is_empty(), self.busy);
                let sent = ui
                    .add_enabled_ui(ready, |ui| widgets::main_button(ui, "Send"))
                    .inner;
                let key = if cfg!(target_os = "macos") {
                    "\u{2318}Return"
                } else {
                    "Ctrl+Return"
                };
                if sent.on_hover_text(format!("Send ({key})")).clicked() {
                    go = Some(BoxGo::Send);
                }
            });
        });
        go
    }

    /// The plus and its menu.
    fn attach(&mut self, ui: &mut Ui) {
        let on = self.off.is_empty();
        let plus = ui
            .add_enabled_ui(on, |ui| {
                widgets::icon_button(ui, Icon::Plus, "Attach", self.input.menu)
            })
            .inner;
        if plus.clicked() {
            self.input.menu = !self.input.menu;
        }
        if !self.input.menu {
            return;
        }
        let mut closed = false;
        Frame::menu(ui.style()).show(ui, |ui| {
            if ui
                .button("Picture or file\u{2026}")
                .on_hover_text("a screenshot, a log file")
                .clicked()
            {
                self.input.why = "Drop the picture or file on the chat to attach it.".into();
                closed = true;
            }
            if ui
                .button("Text\u{2026}")
                .on_hover_text("pasted text: a thread, notes, a log")
                .clicked()
            {
                self.input.adding = Some(AddText::default());
                closed = true;
            }
        });
        if closed {
            self.input.menu = false;
        }
    }

    /// The rows above the words: a text or a file, with what each can do.
    fn rows(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let mut remove = None;
        let mut keep = None;
        for (at, row) in self.input.rows.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                ui.label(RichText::new(row.title()).color(t.text));
                ui.label(RichText::new(row.note()).color(t.muted));
                if let Row::Text { pasted, shown, .. } = row {
                    if *pasted && widgets::link(ui, "Keep it in the message", false).clicked() {
                        keep = Some(at);
                    }
                    let word = if *shown { "hide" } else { "show" };
                    if widgets::link(ui, word, false).clicked() {
                        *shown = !*shown;
                    }
                }
                if widgets::icon_button(ui, Icon::Cross, &row.remove_name(), false).clicked() {
                    remove = Some(at);
                }
            });
            if let Row::Text {
                text, shown: true, ..
            } = row
            {
                Frame::new()
                    .fill(t.raised)
                    .inner_margin(Margin::same(theme::TIGHT_GAP as i8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(text.as_str())
                                .monospace()
                                .size(theme::CODE_SIZE),
                        );
                    });
            }
        }
        if let Some(at) = keep {
            self.input.keep_in(at);
        } else if let Some(at) = remove {
            self.input.rows.remove(at);
        }
    }

    /// The "Add a text" panel.
    fn adding(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (mut attach, mut cancel) = (false, false);
        let Some(add) = self.input.adding.as_mut() else {
            return;
        };
        Frame::new()
            .fill(t.raised)
            .inner_margin(Margin::same(theme::SMALL_GAP as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Add a text")
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_button(ui, Icon::Cross, "Cancel", false).clicked() {
                            cancel = true;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    let label = ui.label(RichText::new("Name").color(t.muted));
                    ui.add(TextEdit::singleline(&mut add.name).hint_text("optional"))
                        .labelled_by(label.id);
                });
                let said = ui.add(
                    TextEdit::multiline(&mut add.text)
                        .hint_text("Paste or write the text")
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                said.accessible_name("The text");
                let count = Row::count(&add.text);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{count} \u{b7} the session reads it whole"))
                            .color(t.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let filled = !add.text.trim().is_empty();
                        let pressed = ui
                            .add_enabled_ui(filled, |ui| widgets::main_button(ui, "Attach"))
                            .inner
                            .clicked();
                        attach = pressed;
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if attach {
            self.input.attach_text();
        } else if cancel {
            self.input.adding = None;
        }
    }
}
