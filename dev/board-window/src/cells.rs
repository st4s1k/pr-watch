use crate::markdown::Markdown;
use crate::parts::{cut, pill};
use crate::prioritypill::PriorityPill;
use crate::reader::parts::PartMark;
use crate::rowmenu::{RowMenu, STOPS};
use crate::tables::{jump_to, Cell, PauseMark, Row};
use prw_ui::codespan;
use prw_ui::icons::Icon;
use prw_ui::parts::pill_width;
use prw_ui::theme::{self, regular, Palette, Tone, BODY, GAP, MARK_BOX, SMALL};

use crate::widths::Widths;
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Color32, CursorIcon, FontId, Label, Layout, Rect, RichText,
    Sense, TextWrapMode, Ui, WidgetInfo,
};

pub const ROW_HIGH: f32 = prw_ui::tables::TableParts::ROW_HIGH;
pub const TWO_HIGH: f32 = prw_ui::tables::TableParts::TWO_HIGH;
pub const NOTE_MOST: f32 = 140.0;
pub const TITLE_LEAST: f32 = 180.0;

pub struct Cells<'a> {
    row: &'a Row,
    faded: bool,
}

impl<'a> Cells<'a> {
    pub fn new(row: &'a Row, faded: bool) -> Self {
        Self { row, faded }
    }

    fn pill_tone(words: &str) -> Tone {
        match words {
            "L" | "XL" | "warning" | "parked" => Tone::Amber,
            "error" | "critical" | "came back" => Tone::Red,
            "flow" | "watching" => Tone::Blue,
            "clean" => Tone::Green,
            w if w.starts_with("fixed") => Tone::Green,
            _ => Tone::Muted,
        }
    }

    pub(crate) fn center_pad(ui: &Ui, width: f32) -> f32 {
        let left = ui.cursor().min.x;
        ((left + ((ui.available_width() - width) / 2.0).max(0.0)).round() - left).max(0.0)
    }

    fn size_pills(&self, ui: &mut Ui, words: &str, tagged: bool) {
        let ctx = ui.ctx().clone();
        let gap = ui.spacing().item_spacing.x;
        let size = (!words.is_empty()).then(|| pill_width(&ctx, words));
        let tag = tagged.then(|| pill_width(&ctx, self.row.priority.label()));
        let between = if size.is_some() && tag.is_some() {
            gap
        } else {
            0.0
        };
        let total = size.unwrap_or(0.0) + between + tag.unwrap_or(0.0);
        ui.add_space(Self::center_pad(ui, total));
        if size.is_some() {
            pill(ui, words, Self::pill_tone(words), false);
        }
        if tagged {
            let next_x = ui.cursor().min.x;
            let snap = (next_x.ceil() - next_x).max(0.0);
            if snap > 0.0 {
                ui.add_space(snap);
            }
            PriorityPill(self.row.priority).show(ui);
        }
    }

    fn fade(colour: Color32, faded: bool) -> Color32 {
        if faded {
            colour.gamma_multiply(0.55)
        } else {
            colour
        }
    }

    fn marks(&self, ui: &mut Ui, t: &Palette) {
        let r = self.row;
        if r.pause != PauseMark::None {
            let (hover, colour) = match r.pause {
                PauseMark::Builds => (r.hold.clone(), t.muted),
                _ if r.hold.is_empty() => (STOPS.to_string(), t.amber),
                _ => (format!("{STOPS} · {}", r.hold), t.amber),
            };
            let mark = ui
                .add(Icon::Pause.image(14.0).tint(colour))
                .on_hover_text(&hover);
            mark.widget_info(|| WidgetInfo::labeled(Role::Image, true, &hover));
            RowMenu::own_tip(&mark);
        }
        if r.flags.release {
            let hover = "Not in the next release";
            let mark = ui
                .add(Icon::Release.image(14.0).tint(t.prwatch))
                .on_hover_text(hover);
            mark.widget_info(|| WidgetInfo::labeled(Role::Image, true, hover));
            RowMenu::own_tip(&mark);
        }
    }

    fn cut_here(ui: &mut Ui, words: &str, font: FontId, colour: Color32) {
        let (res, was_cut) = cut(ui, words, font, colour);
        if was_cut {
            RowMenu::own_tip(&res);
        }
    }

    pub fn title_and_note(room: f32, gap: f32, note: f32) -> (f32, f32) {
        let note = note.min(NOTE_MOST);
        let title = (room - gap - note).max(TITLE_LEAST.min(room));
        let note = (room - gap - title).max(0.0);
        (title, note)
    }

    fn note_ink(&self, t: &Palette) -> Color32 {
        let ink = if self.row.warn {
            Tone::Amber.colour(t)
        } else {
            t.faint
        };
        Self::fade(ink, self.faded)
    }

    fn note(&self, ui: &mut Ui, t: &Palette) {
        let r = self.row;
        let words = RichText::new(&r.note)
            .font(regular(SMALL))
            .color(self.note_ink(t));
        if r.after.is_empty() {
            ui.label(words);
        } else if ui
            .add(Label::new(words).sense(Sense::click()))
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            jump_to(ui.ctx(), &r.after);
        }
    }

    fn title_ink(&self, t: &Palette) -> Color32 {
        match self.row.mark {
            Some(PartMark::ToCome) => t.muted,
            _ => t.text,
        }
    }

    const SPINNER: f32 = 13.0;

    fn time_ink(&self, t: &Palette) -> Color32 {
        match self.row.mark {
            Some(PartMark::Hand | PartMark::Check) => t.blue,
            _ => t.faint,
        }
    }

    fn part_mark(&self, ui: &mut Ui, t: &Palette, number: &str, pad_right: bool) {
        let faded = self.faded;
        let (box_, _) = ui.allocate_exact_size(vec2(MARK_BOX, MARK_BOX), Sense::hover());
        match self.row.mark {
            Some(PartMark::Done) => {
                drop(ui.put(
                    box_,
                    Icon::Check.image(MARK_BOX).tint(Self::fade(t.green, faded)),
                ));
            }
            Some(PartMark::Hand | PartMark::Check) => crate::spin::Spin::paint(
                ui,
                Rect::from_center_size(box_.center(), vec2(Self::SPINNER, Self::SPINNER)),
                Tone::Blue.colour(t),
            ),
            _ => drop(
                ui.put(
                    box_,
                    Icon::Pending
                        .image(MARK_BOX)
                        .tint(Self::fade(t.faint, faded)),
                ),
            ),
        }
        ui.add_space(GAP.x - ui.spacing().item_spacing.x);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pad_right {
                ui.add_space(theme::SECTION_GAP);
            }
            ui.label(RichText::new(number).color(Self::fade(self.time_ink(t), faded)));
        });
    }

    fn titled(&self, ui: &mut Ui, t: &Palette, words: &str) {
        let r = self.row;
        let ink = Self::fade(self.title_ink(t), self.faded);
        if r.note.is_empty() {
            return Self::cut_here(ui, words, regular(BODY), ink);
        }
        let gap = 6.0;
        let line = Layout::left_to_right(Align::Center);
        let full = Widths::text(ui.ctx(), &r.note, regular(SMALL));
        if r.after.is_empty() {
            let (title, note) = Self::title_and_note(ui.available_width(), gap, full);
            ui.allocate_ui_with_layout(vec2(title, ui.available_height()), line, |ui| {
                Self::cut_here(ui, words, regular(BODY), ink);
            });
            if note > 0.0 {
                ui.add_space(gap - ui.spacing().item_spacing.x);
                ui.allocate_ui_with_layout(vec2(note, ui.available_height()), line, |ui| {
                    let words = RichText::new(&r.note)
                        .font(regular(SMALL))
                        .color(self.note_ink(t));
                    let res = ui.add(Label::new(words).truncate());
                    if full > note {
                        RowMenu::own_tip(&res);
                    }
                });
            }
            return;
        }
        let room = ui.available_width() - gap - full;
        ui.allocate_ui_with_layout(vec2(room.max(20.0), ui.available_height()), line, |ui| {
            Self::cut_here(ui, words, regular(BODY), ink);
        });
        ui.add_space(gap - ui.spacing().item_spacing.x);
        self.note(ui, t);
    }

    fn drawer_title(&self, ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            let job = crate::parts::code_job(
                words,
                regular(BODY),
                Self::fade(self.title_ink(t), self.faded),
                ui,
            );
            codespan::label(ui, job, TextWrapMode::Wrap, false);
            if !self.row.note.is_empty() {
                self.note(ui, t);
            }
        });
    }

    fn is_quiet(&self, col: usize, words: &str) -> bool {
        words == "unknown" || self.row.cell_quiet.get(col).copied().unwrap_or(false)
    }

    fn cell_hover(&self, col: usize, res: &egui::Response) {
        if let Some(hover) = self.row.cell_hovers.get(col).and_then(Option::as_deref) {
            if !hover.is_empty() {
                let res = res.clone().on_hover_text(hover);
                RowMenu::own_tip(&res);
            }
        }
    }

    fn title_line_with_hover(
        &self,
        ui: &mut Ui,
        col: usize,
        t: &Palette,
        words: &str,
        font: FontId,
        ink: Color32,
    ) {
        let mut job = egui::text::LayoutJob::default();
        job.append(words, 0.0, egui::TextFormat::simple(font, ink));
        if !self.row.note.is_empty() {
            job.append(
                &format!(" {}", self.row.note),
                0.0,
                egui::TextFormat::simple(regular(SMALL), self.note_ink(t)),
            );
        }
        let full_w = ui.fonts_mut(|f| f.layout_job(job.clone()).size().x);
        let truncated = full_w > ui.available_width() + 0.5;
        let res = ui.add(Label::new(job).truncate().show_tooltip_when_elided(false));
        if self
            .row
            .cell_hovers
            .get(col)
            .and_then(Option::as_deref)
            .is_some_and(|h| !h.is_empty())
        {
            self.cell_hover(col, &res);
        } else if truncated {
            let tip = if self.row.note.is_empty() {
                words.to_string()
            } else {
                format!("{words} {}", self.row.note)
            };
            let res = res.on_hover_text(tip);
            RowMenu::own_tip(&res);
        }
    }

    pub fn show(&self, ui: &mut Ui, col: usize, kind: Cell, words: &str, pad_right: bool) {
        let t = theme::tokens(ui.ctx());
        let (r, faded) = (self.row, self.faded);
        match kind {
            Cell::Number => {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pad_right {
                        ui.add_space(theme::SECTION_GAP);
                    }
                    ui.label(RichText::new(words).color(Self::fade(t.faint, faded)));
                });
            }
            Cell::Mark => self.part_mark(ui, t, words, pad_right),
            Cell::Commit if !r.url.is_empty() && !words.is_empty() => {
                crate::controls::web_link(ui, words, &r.url);
            }
            Cell::Commit | Cell::Hash => {
                ui.add(
                    Label::new(
                        RichText::new(words)
                            .monospace()
                            .color(Self::fade(t.faint, faded)),
                    )
                    .truncate(),
                );
            }
            Cell::Title => {
                self.marks(ui, t);
                if r.under.is_empty() {
                    if r.cell_hovers
                        .get(col)
                        .and_then(Option::as_deref)
                        .is_some_and(|h| !h.is_empty())
                    {
                        return self.title_line_with_hover(
                            ui,
                            col,
                            t,
                            words,
                            regular(BODY),
                            Self::fade(self.title_ink(t), faded),
                        );
                    }
                    return self.titled(ui, t, words);
                }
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
                        self.title_line_with_hover(
                            ui,
                            col,
                            t,
                            words,
                            top,
                            Self::fade(t.text, faded),
                        );
                        Self::cut_here(ui, &r.under, low, Self::fade(t.faint, faded));
                    },
                );
            }
            Cell::Pill if !words.is_empty() => {
                let width = pill_width(ui.ctx(), words);
                ui.add_space(Self::center_pad(ui, width));
                pill(ui, words, Self::pill_tone(words), false);
            }
            Cell::Pill => {}
            Cell::Size => self.size_pills(ui, words, r.priority.goes_first()),
            Cell::Letter => self.size_pills(ui, words, false),
            Cell::Priority => {
                let width = pill_width(ui.ctx(), r.priority.label());
                ui.add_space(Self::center_pad(ui, width));
                PriorityPill(r.priority).show(ui);
            }
            Cell::Fixed => {
                let ink = if self.is_quiet(col, words) {
                    t.faint
                } else {
                    t.muted
                };
                let width = Widths::text(ui.ctx(), words, regular(BODY));
                ui.add_space(Self::center_pad(ui, width));
                let res = ui
                    .add(Label::new(RichText::new(words).color(Self::fade(ink, faded))).truncate());
                self.cell_hover(col, &res);
            }
            Cell::Cost => {
                let ink = if self.is_quiet(col, words) {
                    t.faint
                } else {
                    t.muted
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pad_right {
                        ui.add_space(theme::SECTION_GAP);
                    }
                    let res = ui.add(
                        Label::new(RichText::new(words).color(Self::fade(ink, faded))).truncate(),
                    );
                    self.cell_hover(col, &res);
                });
            }
            Cell::Quiet => {
                Self::cut_here(ui, words, regular(BODY), Self::fade(t.muted, faded));
            }
            Cell::Time => {
                Self::cut_here(
                    ui,
                    words,
                    regular(BODY),
                    Self::fade(self.time_ink(t), faded),
                );
            }
            Cell::Name => {
                Self::cut_here(
                    ui,
                    words,
                    FontId::monospace(12.0),
                    Self::fade(t.faint, faded),
                );
            }
        }
    }

    pub fn open_drawer(&self, ui: &mut Ui, title: &str, b: &mut Board) {
        let t = theme::tokens(ui.ctx());
        let (r, faded) = (self.row, self.faded);
        if !title.is_empty() {
            self.drawer_title(ui, title);
        }
        if !r.under.is_empty() {
            ui.add(
                Label::new(
                    RichText::new(&r.under)
                        .font(regular(SMALL))
                        .color(Self::fade(t.faint, faded)),
                )
                .wrap(),
            );
        }
        for line in &r.more {
            ui.add(Label::new(RichText::new(line).color(Self::fade(t.muted, faded))).wrap());
        }
        if let Some((words, url)) = &r.link {
            crate::controls::web_link(ui, words, url);
        }
        if let Some(p) = &r.parts {
            crate::partslist::in_row(ui, b, p);
        }
        if !r.md.is_empty() {
            Markdown::show(ui, &mut b.marks, &r.md);
        }
    }
}
