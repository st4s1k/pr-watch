use crate::chatinput::{AddText, ChatInput, Row, LONG};
use crate::chatmodel::{ChatModel, ChatModelPicker};
use crate::desk::Desk;
use crate::sendkey::SendKey;
use eframe::egui::{
    vec2, Align, Context, Event, Frame, Id, Image, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, TextEdit, TextStyle, Ui,
};
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoxGo {
    Send,
    Pick,
    Picture(usize),
    Model(String, String),
}

pub struct ChatBox<'a> {
    pub id: Id,
    pub input: &'a mut ChatInput,
    pub off: &'a str,
    pub busy: bool,
    pub model: Option<&'a ChatModel>,
    pub working: bool,
    pub picking: bool,
}

impl ChatBox<'_> {
    pub fn id(serial: u64) -> Id {
        Id::unique(("chat_box_field", serial))
    }

    pub fn hint(off: &str) -> &str {
        if off.is_empty() {
            "Message"
        } else {
            off
        }
    }

    pub fn show(&mut self, ui: &mut Ui) -> Option<BoxGo> {
        let t = theme::tokens(ui.ctx());
        let shown = Frame::new()
            .fill(t.well)
            .inner_margin(Margin::same(theme::COMPOSER_PAD))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if self.input.adding.is_some() {
                    self.adding(ui);
                }
                let mut go = self.rows(ui);
                let id = self.id;
                let focused = ui.memory(|memory| memory.has_focus(id));
                if focused {
                    let send = SendKey::take(ui, id);
                    let (pasted, pictures) = ui.input_mut(|input| {
                        let (mut pasted, mut pictures) = (None, Vec::new());
                        input.events.retain(|event| match event {
                            Event::Paste(words) if words.chars().count() > LONG => {
                                pasted = Some(words.clone());
                                false
                            }
                            Event::PasteImage(picture) => {
                                pictures.push(std::sync::Arc::clone(picture));
                                false
                            }
                            _ => true,
                        });
                        (pasted, pictures)
                    });
                    if let Some(words) = pasted {
                        self.input.is_pasted_away(&words);
                    }
                    for picture in pictures {
                        self.input.attach_picture(&picture);
                    }
                    if send && self.input.ready(!self.off.is_empty(), self.busy) {
                        go = Some(BoxGo::Send);
                    }
                }
                let hint = Self::hint(self.off);
                let max_height = ui.text_style_height(&TextStyle::Body) * theme::COMPOSER_MAX_ROWS;
                ScrollArea::vertical()
                    .id_salt((id, "scroll"))
                    .auto_shrink([false, true])
                    .max_height(max_height)
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut self.input.text)
                                .id(id)
                                .hint_text(hint)
                                .desired_rows(theme::COMPOSER_ROWS)
                                .desired_width(f32::INFINITY)
                                .frame(Frame::NONE)
                                .char_limit(20_000)
                                .interactive(self.off.is_empty()),
                        )
                        .accessible_name("Message");
                    });
                if !self.input.why.is_empty() {
                    ui.label(RichText::new(&self.input.why).color(t.red));
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                    if self.attach(ui) {
                        go = Some(BoxGo::Pick);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ready = self.input.ready(!self.off.is_empty(), self.busy);
                        let sent = widgets::icon_button_ready(
                            ui,
                            Icon::Send,
                            "Send",
                            "Send (Return)",
                            theme::COMPOSER_BUTTON,
                            ready,
                        );
                        if sent.clicked() {
                            go = Some(BoxGo::Send);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            if let Some(picked) = self.pick_model(ui) {
                                go = Some(picked);
                            }
                        });
                    });
                });
                go
            });
        let rect = shown.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.top() + theme::KIT_STROKE / 2.0,
            Stroke::new(theme::KIT_STROKE, t.edge),
        );
        shown.inner
    }

    fn pick_model(&self, ui: &mut Ui) -> Option<BoxGo> {
        let picker = ChatModelPicker {
            model: self.model?,
            busy: self.working,
            waits: self.picking,
        };
        picker
            .show(ui)
            .map(|(model, effort)| BoxGo::Model(model, effort))
    }

    fn attach(&mut self, ui: &mut Ui) -> bool {
        let on = self.off.is_empty();
        let plus = ui
            .add_enabled_ui(on, |ui| {
                widgets::icon_button_sized(
                    ui,
                    Icon::Plus,
                    "Attach",
                    "Attach",
                    theme::COMPOSER_BUTTON,
                    self.input.menu,
                )
            })
            .inner;
        if plus.clicked() {
            self.input.menu = !self.input.menu;
        }
        if !self.input.menu {
            return false;
        }
        let (mut closed, mut pick) = (false, false);
        Frame::menu(ui.style()).show(ui, |ui| {
            if controls::menu_item(ui, "Picture or file\u{2026}")
                .on_hover_text("a screenshot, a log file")
                .clicked()
            {
                pick = true;
                closed = true;
            }
            if controls::menu_item(ui, "Text\u{2026}")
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
        pick
    }

    fn rows(&mut self, ui: &mut Ui) -> Option<BoxGo> {
        let t = theme::tokens(ui.ctx());
        let (mut remove, mut keep, mut open) = (None, None, None);
        for (at, row) in self.input.rows.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                if Self::thumb(ui, row) {
                    open = Some(BoxGo::Picture(at));
                }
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
                    .inner_margin(Margin::same(theme::TIGHT_MARGIN))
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
            self.input.remove(at);
        }
        open
    }

    fn thumb(ui: &mut Ui, row: &Row) -> bool {
        let Some(source) = row.thumb() else {
            ui.allocate_exact_size(vec2(theme::THUMB, 0.0), Sense::hover());
            return false;
        };
        let (slot, _) = ui.allocate_exact_size(vec2(theme::THUMB, theme::THUMB), Sense::hover());
        let name = row.title();
        ui.put(
            slot,
            Image::new(source)
                .max_size(slot.size())
                .sense(Sense::click())
                .alt_text(format!("Open {name}")),
        )
        .clicked()
    }

    pub fn copied(ctx: &Context, id: Id, input: &mut ChatInput, desk: &dyn Desk) {
        let focused = ctx.memory(|memory| memory.has_focus(id));
        let pasting = ctx.input(|frame| {
            frame
                .events
                .iter()
                .any(|event| matches!(event, Event::Paste(_)))
        });
        if !focused || !pasting {
            return;
        }
        let paths = desk.copied_files();
        if paths.is_empty() {
            return;
        }
        ctx.input_mut(|frame| {
            frame
                .events
                .retain(|event| !matches!(event, Event::Paste(_)));
        });
        for path in paths {
            input.queue_path(&path, false);
        }
    }

    fn adding(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (mut attach, mut cancel) = (false, false);
        let Some(add) = self.input.adding.as_mut() else {
            return;
        };
        Frame::new()
            .fill(t.raised)
            .inner_margin(Margin::same(theme::SMALL_MARGIN))
            .show(ui, |ui| {
                SplitRow::single(SplitRow::icon_button_w()).show(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new("Add a text")
                                .font(theme::semibold(theme::BODY))
                                .color(t.text),
                        );
                    },
                    |ui| {
                        if widgets::icon_button(ui, Icon::Cross, "Cancel", false).clicked() {
                            cancel = true;
                        }
                    },
                );
                ui.horizontal(|ui| {
                    let label = ui.label(RichText::new("Name").color(t.muted));
                    ui.add(
                        TextEdit::singleline(&mut add.name)
                            .hint_text("optional")
                            .desired_width(f32::INFINITY),
                    )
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
                let right_w = SplitRow::sum_w(
                    ui,
                    &[
                        SplitRow::link_w(ui, "Cancel", false),
                        SplitRow::main_button_w(ui, "Attach"),
                    ],
                );
                SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(format!("{count} \u{b7} the session reads it whole"))
                                .color(t.muted),
                        );
                    },
                    |ui| {
                        if widgets::link(ui, "Cancel", false).clicked() {
                            cancel = true;
                        }
                        let filled = !add.text.trim().is_empty();
                        attach = ui
                            .add_enabled_ui(filled, |ui| widgets::main_button(ui, "Attach"))
                            .inner
                            .clicked();
                    },
                );
            });
        if attach {
            self.input.attach_text();
        } else if cancel {
            self.input.adding = None;
        }
    }
}
