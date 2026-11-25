// How a table's cells show their words: a row's place, its title (the pause mark before it, a grey note after it, an
// error's triage line under it), a pill, what explains it, when, a sha; faded from the row where builds pause. An open row (a
// click opened it in place) has its title whole and wrapped in its own Title cell, the other cells on its first line; the
// line under the title and what the read has about it go under that, across the table from the Title column's left edge
// (tables.rs draws them in the last cell).
use crate::icons::Icon;
use crate::parts::{cut, pill};
use crate::reader::parts::PartMark;
use crate::rowmenu::{RowMenu, STOPS};
use crate::tables::{jump_to, Cell, PauseMark, Row};
use crate::theme::{
    regular, Tone, ACCENT, AMBER, BODY, GAP, GREEN, MARK_BOX, PRWATCH, SMALL, TEXT, TEXT2, TEXT3,
};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Color32, CursorIcon, FontId, Label, Layout, Rect, RichText,
    Sense, Ui, UiBuilder, WidgetInfo,
};
use egui_commonmark::CommonMarkViewer;

/// A table row is as high as a control, so a row's button fills it and its words sit in the middle
pub const ROW_HIGH: f32 = prw_ui::tables::TableParts::ROW_HIGH;
pub const TWO_HIGH: f32 = prw_ui::tables::TableParts::TWO_HIGH; // a row with a line under its title: two lines of text and a point of air

/// The cells of one row, faded when the row is past where builds pause
pub struct Cells<'a> {
    row: &'a Row,
    faded: bool,
}

impl<'a> Cells<'a> {
    pub fn new(row: &'a Row, faded: bool) -> Self {
        Self { row, faded }
    }

    /// A pill's tone by its words: a large size, a warning or a parked item amber; an error or a fix that came back red;
    /// clean and fixed green
    fn pill_tone(words: &str) -> Tone {
        match words {
            "L" | "XL" | "warning" | "parked" => Tone::Warn,
            "error" | "critical" | "came back" => Tone::Bad,
            "clean" => Tone::Good,
            w if w.starts_with("fixed") => Tone::Good,
            _ => Tone::Plain,
        }
    }

    fn fade(colour: Color32, faded: bool) -> Color32 {
        if faded {
            colour.gamma_multiply(0.55)
        } else {
            colour
        }
    }

    /// The pause mark before a title, then the release mark (the teal tag) on the first row the next release leaves out
    fn marks(&self, ui: &mut Ui) {
        let r = self.row;
        if r.pause != PauseMark::None {
            let (hover, colour) = match r.pause {
                PauseMark::Builds => (r.hold.clone(), TEXT2),
                _ => (STOPS.to_string(), AMBER),
            };
            let mark = ui
                .add(Icon::Pause.image(14.0, colour))
                .on_hover_text(&hover);
            mark.widget_info(|| WidgetInfo::labeled(Role::Image, true, &hover));
            RowMenu::own_tip(&mark);
        }
        if r.release {
            let hover = "Not in the next release";
            let mark = ui
                .add(Icon::Release.image(14.0, PRWATCH))
                .on_hover_text(hover);
            mark.widget_info(|| WidgetInfo::labeled(Role::Image, true, hover));
            RowMenu::own_tip(&mark);
        }
    }

    /// A cell's words cut to the cell; when they are cut, their full text is the one hover text there (not the row's tip too)
    fn cut_here(ui: &mut Ui, words: &str, font: FontId, colour: Color32) {
        let (res, was_cut) = cut(ui, words, font, colour);
        if was_cut {
            RowMenu::own_tip(&res);
        }
    }

    /// A row's grey note after its title (the maintainer, 2026-11-02: "after <item>" by the title)
    fn note(&self, ui: &mut Ui) {
        let r = self.row;
        let ink = if r.warn { Tone::Warn.colour() } else { TEXT3 };
        let words = RichText::new(&r.note)
            .font(regular(SMALL))
            .color(Self::fade(ink, self.faded));
        if r.after.is_empty() {
            ui.label(words);
        } else if ui
            .add(Label::new(words).sense(Sense::click()))
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            jump_to(ui.ctx(), &r.after); // "after <item>" is a link to the row it names (tables.rs scrolls to it)
        }
    }

    /// A title's colour: plain text; a part still to come is quieter
    fn title_ink(&self) -> Color32 {
        match self.row.mark {
            Some(PartMark::ToCome) => TEXT2,
            _ => TEXT,
        }
    }

    const SPINNER: f32 = 13.0; // the turning arc, centred in the mark's box

    /// The colour of a part's number and its When words: the part in hand reads in the accent, the rest in the faint grey
    fn time_ink(&self) -> Color32 {
        match self.row.mark {
            Some(PartMark::Hand) => ACCENT,
            _ => TEXT3,
        }
    }

    /// A part's mark in a box of its own, a gap, then its number right-aligned: a green check when built, a turning arc when
    /// in hand, a grey dashed circle to come
    fn part_mark(&self, ui: &mut Ui, number: &str) {
        let faded = self.faded;
        let (box_, _) = ui.allocate_exact_size(vec2(MARK_BOX, MARK_BOX), Sense::hover());
        match self.row.mark {
            Some(PartMark::Done) => {
                drop(ui.put(box_, Icon::Check.image(MARK_BOX, Self::fade(GREEN, faded))))
            }
            Some(PartMark::Hand) => crate::spin::Spin::paint(
                ui,
                Rect::from_center_size(box_.center(), vec2(Self::SPINNER, Self::SPINNER)),
                Tone::Accent.colour(),
            ),
            _ => drop(ui.put(
                box_,
                Icon::Pending.image(MARK_BOX, Self::fade(TEXT3, faded)),
            )),
        }
        ui.add_space(GAP.x - ui.spacing().item_spacing.x);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(number).color(Self::fade(self.time_ink(), faded)));
        });
    }

    /// The title cut to the room less the note's, then the note
    fn titled(&self, ui: &mut Ui, words: &str) {
        let r = self.row;
        let ink = Self::fade(self.title_ink(), self.faded);
        if r.note.is_empty() {
            return Self::cut_here(ui, words, regular(BODY), ink);
        }
        let gap = 6.0;
        let room = ui.available_width() - gap - Widths::text(ui.ctx(), &r.note, regular(SMALL));
        let line = Layout::left_to_right(Align::Center);
        ui.allocate_ui_with_layout(vec2(room.max(20.0), ui.available_height()), line, |ui| {
            Self::cut_here(ui, words, regular(BODY), ink);
        });
        ui.add_space(gap - ui.spacing().item_spacing.x);
        self.note(ui);
    }

    /// An open row's Title cell: its marks, its whole title wrapped, its grey note after it, centred in a closed row's height
    /// at the first line. Gives the height it takes (the row grows to it)
    pub fn open_title(&self, ui: &mut Ui, words: &str) -> f32 {
        let line = ui.ctx().fonts_mut(|f| f.row_height(&regular(BODY)));
        let pad = ((ROW_HIGH - line) / 2.0).max(0.0);
        ui.add_space(pad);
        ui.horizontal_wrapped(|ui| {
            self.marks(ui);
            let job = crate::parts::code_job(
                words,
                regular(BODY),
                Self::fade(self.title_ink(), self.faded),
                ui,
            );
            ui.add(Label::new(job).wrap());
            if !self.row.note.is_empty() {
                self.note(ui);
            }
        });
        ui.add_space(pad);
        ui.min_rect().height()
    }

    /// Draws one cell
    pub fn show(&self, ui: &mut Ui, kind: Cell, words: &str) {
        let (r, faded) = (self.row, self.faded);
        match kind {
            Cell::Number => {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(words).color(Self::fade(TEXT3, faded)));
                });
            }
            Cell::Mark => self.part_mark(ui, words),
            Cell::Commit if !r.url.is_empty() && !words.is_empty() => {
                crate::controls::web_link(ui, words, &r.url)
            }
            Cell::Commit => {
                ui.add(
                    Label::new(
                        RichText::new(words)
                            .monospace()
                            .color(Self::fade(TEXT3, faded)),
                    )
                    .truncate(),
                );
            }
            Cell::Title => {
                self.marks(ui);
                if r.under.is_empty() {
                    return self.titled(ui, words);
                }
                // the title over its line, the two centred in the row as one block
                let (top, low) = (regular(BODY), regular(SMALL));
                let high = ui
                    .ctx()
                    .fonts_mut(|f| f.row_height(&top) + f.row_height(&low))
                    + 2.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), high),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        Self::cut_here(ui, words, top, Self::fade(TEXT, faded));
                        Self::cut_here(ui, &r.under, low, Self::fade(TEXT3, faded));
                    },
                );
            }
            Cell::Pill if !words.is_empty() => {
                pill(ui, words, Self::pill_tone(words), false);
            }
            Cell::Pill => {}
            Cell::Size => {
                if !words.is_empty() {
                    pill(ui, words, Self::pill_tone(words), false);
                }
                if r.vip {
                    pill(ui, "VIP", Tone::Vip, false);
                }
            }
            Cell::Quiet => {
                Self::cut_here(ui, words, regular(BODY), Self::fade(TEXT2, faded));
            }
            Cell::Time => {
                ui.add(
                    Label::new(RichText::new(words).color(Self::fade(self.time_ink(), faded)))
                        .truncate(),
                );
            }
            Cell::Name => {
                Self::cut_here(ui, words, FontId::monospace(12.0), Self::fade(TEXT3, faded));
            }
            Cell::Hash => {
                ui.add(
                    Label::new(
                        RichText::new(words)
                            .monospace()
                            .color(Self::fade(TEXT3, faded)),
                    )
                    .truncate(),
                );
            }
        }
    }

    /// An open row's cells, on its first line (`high`, the height a closed row has) as a closed row has them
    pub fn first_line(ui: &mut Ui, high: f32, add: impl FnOnce(&mut Ui)) {
        let line = Rect::from_min_size(ui.max_rect().min, vec2(ui.max_rect().width(), high));
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(line)
                .layout(Layout::left_to_right(Align::Center)),
            add,
        );
    }

    /// The item's lines stay lines ("Why:", "Expected:", each on its own), as Markdown would join them; code stays as it is
    fn line_breaks(md: &str) -> String {
        let mut code = false;
        let mut out = String::with_capacity(md.len());
        for line in md.lines() {
            code ^= line.trim_start().starts_with("```");
            out.push_str(line);
            out.push_str(if code || line.trim().is_empty() {
                "\n"
            } else {
                "  \n"
            });
        }
        out
    }

    /// An open row's text, in `area` (under the title, from the Title column's left edge to the table's right edge): the line
    /// under the title, what the read has, the link, the Parts list, then the item's Markdown. Gives the height it takes: egui_extras wants a
    /// row's height before it is drawn, so the table keeps it for the next frame
    pub fn open_text(&self, ui: &mut Ui, area: Rect, b: &mut Board) -> f32 {
        let (r, faded) = (self.row, self.faded);
        let pad = ((ROW_HIGH - ui.spacing().interact_size.y) / 2.0).max(0.0);
        let all = ui.scope_builder(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                // wider than the cell, so far as the table goes, and no higher than the row
                ui.set_clip_rect(Rect::from_x_y_ranges(
                    area.x_range(),
                    ui.clip_rect().y_range(),
                ));
                ui.spacing_mut().item_spacing.y = 4.0;
                if !r.under.is_empty() {
                    ui.add(
                        Label::new(
                            RichText::new(&r.under)
                                .font(regular(SMALL))
                                .color(Self::fade(TEXT3, faded)),
                        )
                        .wrap(),
                    );
                }
                for line in &r.more {
                    ui.add(Label::new(RichText::new(line).color(Self::fade(TEXT2, faded))).wrap());
                }
                if let Some((words, url)) = &r.link {
                    crate::controls::web_link(ui, words, url);
                }
                if let Some(p) = &r.parts {
                    crate::partslist::in_row(ui, b, p);
                }
                if !r.md.is_empty() {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap); // the table's cell truncates
                    CommonMarkViewer::new().show(ui, &mut b.marks, &Self::line_breaks(&r.md));
                }
                ui.add_space(pad);
            },
        );
        all.response.rect.height()
    }
}
