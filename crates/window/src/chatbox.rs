use crate::chatinput::{ChatInput, Row, LONG};
use crate::chatmodel::{ChatModel, ChatModelPicker};
use crate::desk::Desk;
use crate::sendkey::SendKey;
use eframe::egui::{
    vec2, Align, Context, Event, Frame, Id, Image, Label, Layout, Margin, Popup, RichText,
    ScrollArea, Sense, Stroke, TextEdit, TextStyle, Ui,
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

enum RowPress {
    Picture,
    Remove,
}

pub struct ChatBox<'a> {
    pub id: Id,
    pub input: &'a mut ChatInput,
    pub off: &'a str,
    pub busy: bool,
    pub model: Option<&'a ChatModel>,
    pub working: bool,
    pub picking: bool,
    pub pane_height: f32,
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
                ui.spacing_mut().item_spacing = theme::GAP;
                let mut go = self.attached(ui);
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

    fn added_text_id(&self) -> Id {
        self.id.with("added_text")
    }

    fn attach(&mut self, ui: &mut Ui) -> bool {
        let on = self.off.is_empty();
        let menu = self.id.with("attach");
        let plus = ui
            .add_enabled_ui(on, |ui| {
                widgets::icon_button_sized(
                    ui,
                    Icon::Plus,
                    "Attach",
                    "Attach",
                    theme::COMPOSER_BUTTON,
                    Popup::is_id_open(ui.ctx(), menu),
                )
            })
            .inner;
        let mut pick = false;
        Popup::menu(&plus).id(menu).show(|ui| {
            if widgets::tooltip(
                controls::menu_item(ui, "Picture or file\u{2026}"),
                "Attach a screenshot, a log or another file",
            )
            .clicked()
            {
                pick = true;
            }
            if widgets::tooltip(
                controls::menu_item(ui, "Text\u{2026}"),
                "Attach a text you paste: a thread, notes or a log",
            )
            .clicked()
            {
                self.input.adding.get_or_insert_default();
                let text_id = self.added_text_id();
                ui.memory_mut(|memory| memory.request_focus(text_id));
            }
        });
        pick
    }

    fn attached(&mut self, ui: &mut Ui) -> Option<BoxGo> {
        if self.input.adding.is_some() {
            self.adding(ui);
        }
        let go = self.rows(ui);
        if self.input.adding.is_some() || !self.input.rows.is_empty() {
            ui.add_space(theme::SMALL_GAP);
        }
        go
    }

    fn expanded_text_slots(&self) -> usize {
        let rows = self
            .input
            .rows
            .iter()
            .filter(|row| matches!(row, Row::Text { shown: true, .. }))
            .count();
        rows + usize::from(self.input.adding.is_some())
    }

    fn attached_max_height(&self, row_height: f32, shares: usize) -> f32 {
        let count = f32::from(u16::try_from(shares.max(1)).unwrap_or(u16::MAX));
        let rows_cap = row_height * theme::ATTACHED_TEXT_MAX_ROWS;
        let composer_rows = f32::from(u16::try_from(theme::COMPOSER_ROWS).unwrap_or(1));
        let composer_chrome = row_height * composer_rows + theme::ROW * 2.5;
        let spare = (self.pane_height - composer_chrome).max(0.0);
        let share_cap = spare * theme::ATTACHED_TEXT_MAX_SHARE / count;
        rows_cap
            .min(share_cap)
            .max(row_height * theme::ATTACHED_TEXT_MIN_ROWS)
    }

    fn rows(&mut self, ui: &mut Ui) -> Option<BoxGo> {
        let t = theme::tokens(ui.ctx());
        let max_height = self.attached_max_height(
            ui.text_style_height(&TextStyle::Monospace),
            self.expanded_text_slots(),
        );
        let (mut remove, mut keep, mut open) = (None, None, None);
        for (at, row) in self.input.rows.iter_mut().enumerate() {
            match Self::row_line(ui, row) {
                Some(RowPress::Picture) => open = Some(BoxGo::Picture(at)),
                Some(RowPress::Remove) => remove = Some(at),
                None => {}
            }
            if let Row::Text { pasted, shown, .. } = row {
                ui.horizontal(|ui| {
                    ui.add_space(theme::THUMB + theme::SMALL_GAP);
                    if *pasted && widgets::link(ui, "Keep it in the message", false).clicked() {
                        keep = Some(at);
                    }
                    let word = if *shown { "Hide" } else { "Show" };
                    if widgets::link(ui, word, false).clicked() {
                        *shown = !*shown;
                    }
                });
            }
            if let Row::Text {
                text, shown: true, ..
            } = row
            {
                Frame::new()
                    .fill(t.raised)
                    .inner_margin(Margin::same(theme::TIGHT_MARGIN))
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt((self.id, "row_text", at))
                            .auto_shrink([false, true])
                            .max_height(max_height)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(text.as_str())
                                        .monospace()
                                        .size(theme::CODE_SIZE),
                                );
                            });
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

    fn row_line(ui: &mut Ui, row: &Row) -> Option<RowPress> {
        let t = theme::tokens(ui.ctx());
        let height = if row.thumb().is_some() {
            theme::THUMB
        } else {
            theme::ROW
        };
        let (picture, remove) = SplitRow::single(SplitRow::icon_button_w())
            .min_height(height)
            .show(
                ui,
                |ui| {
                    let pressed = Self::thumb(ui, row);
                    let note = row.note();
                    let note_w =
                        SplitRow::label_w(ui, note.as_str()).ceil() + ui.spacing().item_spacing.x;
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - note_w).max(0.0));
                        ui.add(Label::new(RichText::new(row.title()).color(t.text)).truncate());
                    });
                    ui.label(RichText::new(note).color(t.muted));
                    pressed
                },
                |ui| widgets::icon_button(ui, Icon::Cross, &row.remove_name(), false).clicked(),
            );
        if remove {
            Some(RowPress::Remove)
        } else {
            picture.then_some(RowPress::Picture)
        }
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
        if ui.input(|i| i.key_pressed(eframe::egui::Key::Escape)) {
            cancel = true;
        }
        let text_id = self.added_text_id();
        let max_height = self.attached_max_height(
            ui.text_style_height(&TextStyle::Body),
            self.expanded_text_slots(),
        );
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
                        prw_ui::controls::field(&mut add.name)
                            .hint_text("optional")
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                });
                ScrollArea::vertical()
                    .id_salt((text_id, "scroll"))
                    .auto_shrink([false, true])
                    .max_height(max_height)
                    .show(ui, |ui| {
                        let said = ui.add(
                            TextEdit::multiline(&mut add.text)
                                .id(text_id)
                                .hint_text("Paste or write the text")
                                .desired_rows(4)
                                .desired_width(f32::INFINITY),
                        );
                        said.accessible_name("The text");
                    });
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
