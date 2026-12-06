use crate::pending::Pending;
use crate::rowactions::RowAction;
use crate::ticketcolumns::Columns;
use crate::tickets::{JiraLine, Note, OwnerLine, TicketRow};
use eframe::egui::{
    self, text::LayoutJob, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role,
    Sense, Stroke, TextFormat, TextWrapMode, Ui, UiBuilder, WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::{controls, widgets};
use std::sync::Arc;

type Ink = fn(&Palette) -> Color32;

const STATUS: [(&str, Ink); 4] = [
    ("prog", |t| t.prwatch),
    ("rev", |t| t.violet),
    ("block", |t| t.red),
    ("done", |t| t.green),
];

const PRIORITY: [(&str, Ink); 3] = [
    ("highest", |t| t.red),
    ("high", |t| t.amber),
    ("medium", |t| t.text),
];

const YOU: &str = "you";
const PR_LINE: &str = "pr";

const OWNER: [(&str, Ink); 3] = [(YOU, |t| t.amber), ("run", |t| t.blue), ("fix", |t| t.red)];

fn ink(table: &[(&str, Ink)], kind: &str, t: &Palette) -> Option<Color32> {
    table
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, ink)| ink(t))
}

pub fn status_ink(kind: &str, t: &Palette) -> Color32 {
    ink(&STATUS, kind, t).unwrap_or(t.muted)
}

#[derive(Clone, Copy, Default)]
pub struct RowFlags {
    pub open: bool,
    pub picked: bool,
}

#[derive(Clone, Copy, Default)]
pub struct RowLook {
    pub columns: Columns,
    pub indent: bool,
    pub flags: RowFlags,
    pub stale: bool,
}

pub struct RowView<'a> {
    pub row: &'a TicketRow,
    pub look: RowLook,
    pub actions: &'a [RowAction<'a>],
    pub pending: &'a Pending,
}

pub struct Painted {
    pub response: Response,
    pub pressed: Option<usize>,
}

impl RowView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let indent = if self.look.indent {
            theme::TREE_STEP
        } else {
            0.0
        };
        let room = ui.available_width()
            - theme::PAD * 2.0
            - indent
            - theme::CARET
            - theme::TIGHT_GAP
            - theme::WIDE_GAP;
        let under: Vec<(Under<'_>, f32)> = self
            .under(t)
            .into_iter()
            .map(|line| {
                let rows = line.rows(ui, room);
                (line, rows)
            })
            .collect();
        let under_high = theme::ROW * under.iter().map(|(_, rows)| rows).sum::<f32>();
        let (high, first, under_top) = if self.look.indent {
            (
                theme::ROW + 2.0 * theme::ROW_PAD + under_high,
                theme::ROW_PAD + theme::ROW / 2.0,
                theme::ROW_PAD + theme::ROW,
            )
        } else {
            (
                theme::STORY_HEAD + under_high,
                theme::STORY_HEAD / 2.0,
                theme::STORY_HEAD,
            )
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, true, self.look.flags.open, row.title.as_str())
        });
        let hovered = response.hovered() || theme::forced_hover(ui.ctx());
        if self.look.flags.picked {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.selected);
            if !self.look.indent {
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    Stroke::new(theme::KIT_STROKE, t.hair),
                );
            }
        } else {
            if hovered {
                ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
            }
            if !self.look.indent {
                let band =
                    Rect::from_min_size(rect.min, egui::vec2(rect.width(), theme::STORY_HEAD));
                widgets::story_band(ui, band, hovered);
            }
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let caret = rect.left() + theme::PAD + indent;
        let left = caret + theme::CARET + theme::TIGHT_GAP;
        let first = rect.top() + first;
        if row.opens() {
            widgets::caret(
                ui,
                Pos2::new(caret + theme::CARET / 2.0, first),
                self.look.flags.open,
            );
        }
        let (pressed, cut) = self.first_line(ui, rect, left, first);
        let mut top = rect.top() + under_top;
        for (line, rows) in under {
            line.paint(ui, rect, left, top + theme::ROW / 2.0, &row.key);
            top += theme::ROW * rows;
        }
        let response = if cut {
            response.on_hover_text(row.title.as_str())
        } else {
            response
        };
        Painted { response, pressed }
    }

    fn first_line(&self, ui: &mut Ui, rect: Rect, left: f32, cy: f32) -> (Option<usize>, bool) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let calm = self.look.stale;
        let columns = self.look.columns;
        let mut right = rect.right() - theme::PAD;
        let mut column = |wide: f32| {
            if wide <= 0.0 {
                return None;
            }
            right -= wide;
            let spot = Rect::from_min_size(
                Pos2::new(right, cy - theme::ROW / 2.0),
                egui::vec2(wide, theme::ROW),
            );
            right -= theme::WIDE_GAP;
            Some(spot)
        };
        let priority = column(columns.priority);
        let points = column(columns.points);
        let status = column(columns.status);
        let tint = |colour: Color32| if calm { t.muted } else { colour };
        if let Some(spot) = priority.filter(|_| !row.quiet.priority && !row.priority.is_empty()) {
            let colour = tint(ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted));
            Self::word(ui, spot, row.priority_mark(), colour);
            self.tip(ui, spot, "priority", &row.priority);
        }
        if let Some(spot) = points.filter(|_| !row.points.is_empty()) {
            let badge = Rect::from_center_size(spot.center(), theme::KIT_BADGE_SIZE);
            widgets::badge(ui, badge, row.points_number(), Tone::Muted);
            self.tip(ui, spot, "points", &row.points_tip());
        }
        if let Some(spot) = status.filter(|_| !row.quiet.status && !row.status.is_empty()) {
            let colour = tint(ink(&STATUS, &row.tone, t).unwrap_or(t.muted));
            widgets::status_in(ui, spot, &row.status, colour, calm || row.tone == "done");
        }
        let (pressed, right) = self.buttons(ui, left, right, cy);
        let key = format!("{} ↗", row.key);
        let size = ui
            .painter()
            .layout_no_wrap(key.clone(), theme::regular(theme::BODY), t.blue)
            .size();
        let at = Rect::from_min_size(Pos2::new(left, cy - size.y / 2.0), size);
        if row.url.is_empty() {
            ui.painter().text(
                at.min,
                egui::Align2::LEFT_TOP,
                &key,
                theme::regular(theme::BODY),
                t.blue,
            );
        } else {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(at)
                    .id_salt(("ticket-link", &row.key)),
            );
            child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            controls::web_link(&mut child, &key, &row.url);
        }
        let x = left + size.x + theme::SMALL_GAP;
        let (font, colour) = self.title_look(t);
        let title = widgets::truncated(ui, &row.title, font, colour, (right - x).max(0.0));
        let cut = title.elided;
        ui.painter()
            .galley(Pos2::new(x, cy - title.size().y / 2.0), title, colour);
        (pressed, cut)
    }

    fn word(ui: &Ui, spot: Rect, words: &str, colour: Color32) {
        let galley =
            ui.painter()
                .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), colour);
        let at = Pos2::new(spot.left(), spot.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, colour);
    }

    fn tip(&self, ui: &Ui, spot: Rect, what: &str, words: &str) {
        let response = ui.interact(
            spot,
            ui.make_persistent_id(("ticket-tip", &self.row.key, what)),
            Sense::hover(),
        );
        widgets::tooltip(response, words);
    }

    fn buttons(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (Option<usize>, f32) {
        if self.actions.is_empty() || (self.look.flags.open && self.row.has_card()) {
            return (None, right);
        }
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(Pos2::new(left, cy - half), Pos2::new(right, cy + half));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("ticket-actions", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let mut pressed = None;
        for (n, action) in self.actions.iter().enumerate().rev() {
            if action.show(&mut child, self.pending) {
                pressed = Some(n);
            }
        }
        (pressed, child.min_rect().left() - theme::WIDE_GAP)
    }

    fn title_look(&self, t: &Palette) -> (FontId, Color32) {
        let row = self.row;
        if row.theirs {
            (theme::regular(theme::BODY), t.faint)
        } else if row.tone == "done" || self.look.stale {
            (theme::regular(theme::BODY), t.muted)
        } else {
            (theme::semibold(theme::BODY), t.text)
        }
    }

    fn under(&self, t: &Palette) -> Vec<Under<'_>> {
        let row = self.row;
        let mut lines = Vec::new();
        let listed = self.look.flags.open && !row.prs.is_empty();
        let owner = row
            .owner()
            .filter(|now| !now.text.is_empty() && (!listed || now.kind != PR_LINE));
        let stage = row.stage.as_ref().filter(|stage| !stage.text.is_empty());
        let asks_you = owner.as_ref().is_some_and(|now| now.tone == YOU);
        let joined = stage.filter(|stage| stage.yours && asks_you);
        if let Some(now) = owner {
            let mut under = Under::owner(&now, t);
            if let Some(stage) = joined {
                remind(&mut under.words, &stage.reminded, t);
            }
            lines.push(under);
        }
        let barred = self.look.flags.open && row.work.is_some();
        if let Some(stage) = stage.filter(|_| !barred && joined.is_none()) {
            lines.push(Under::step(stage, t));
        }
        if let Some(note) = row.comment.as_ref().filter(|note| !note.text.is_empty()) {
            lines.push(Under::comment(note, t));
        }
        if !row.later.is_empty() {
            lines.push(Under::later(&row.later, t));
        }
        if let Some(line) = row.jira.as_ref().filter(|line| line.failed || line.waits) {
            lines.push(Under::jira(line, t));
        }
        lines
    }
}

fn remind(words: &mut LayoutJob, reminded: &str, t: &Palette) {
    if reminded.is_empty() {
        return;
    }
    let plain = |colour| TextFormat::simple(theme::regular(theme::BODY), colour);
    words.append(" · ", 0.0, plain(t.faint));
    words.append(reminded, 0.0, plain(t.amber));
}

struct Under<'a> {
    dot: Option<Color32>,
    words: LayoutJob,
    link: Option<&'a str>,
    wraps: bool,
}

impl<'a> Under<'a> {
    fn owner(now: &OwnerLine, t: &Palette) -> Under<'a> {
        let tone = ink(&OWNER, &now.tone, t);
        let mut words = LayoutJob::default();
        if !now.label.is_empty() {
            let format = TextFormat::simple(theme::semibold(theme::BODY), tone.unwrap_or(t.muted));
            words.append(&format!("{} ", now.label), 0.0, format);
        }
        let colour = tone.map_or(t.muted, |_| t.text);
        words.append(
            &now.text,
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), colour),
        );
        Under {
            dot: Some(tone.unwrap_or(t.muted)),
            link: None,
            wraps: now.tone == YOU,
            words,
        }
    }

    fn step(stage: &Note, t: &Palette) -> Under<'a> {
        let mut words = LayoutJob::default();
        words.append(
            &stage.text,
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), t.muted),
        );
        remind(&mut words, &stage.reminded, t);
        Under {
            dot: None,
            words,
            link: None,
            wraps: false,
        }
    }

    fn comment(note: &Note, t: &Palette) -> Under<'a> {
        let mut words = LayoutJob::default();
        words.append(
            &note.text,
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), t.amber),
        );
        Under {
            dot: Some(t.amber),
            link: None,
            wraps: false,
            words,
        }
    }

    fn later(words: &str, t: &Palette) -> Under<'a> {
        let mut job = LayoutJob::default();
        job.append(
            words,
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), t.muted),
        );
        Under {
            dot: None,
            words: job,
            link: None,
            wraps: false,
        }
    }

    fn jira(line: &'a JiraLine, t: &Palette) -> Under<'a> {
        let mut under = Under::later(&line.text, t);
        under.link = Some(line.href.as_str()).filter(|href| !href.is_empty());
        under
    }

    fn paint(self, ui: &mut Ui, rect: Rect, left: f32, cy: f32, key: &str) {
        if let Some(colour) = self.dot {
            widgets::dot(ui, Pos2::new(left + theme::TIGHT_GAP * 2.0, cy), colour);
        }
        let x = left + theme::WIDE_GAP;
        let room = rect.right() - theme::PAD - x;
        if let Some(url) = self.link {
            let half = theme::ROW / 2.0;
            let at = Rect::from_min_max(
                Pos2::new(x, cy - half),
                Pos2::new(x + room.max(0.0), cy + half),
            );
            let mut child =
                ui.new_child(UiBuilder::new().max_rect(at).id_salt(("ticket-line", key)));
            child.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            controls::web_link(&mut child, &self.words.text, url);
            return;
        }
        let galley = self.galley(ui, room);
        let rows = galley.rows.len().max(1).to_f32().unwrap_or(1.0);
        let unset = theme::tokens(ui.ctx()).text;
        ui.painter().galley(
            Pos2::new(x, cy - galley.size().y / rows / 2.0),
            galley,
            unset,
        );
    }

    fn galley(&self, ui: &Ui, room: f32) -> Arc<Galley> {
        if !self.wraps {
            return Self::one_line(ui, self.words.clone(), room);
        }
        let mut words = self.words.clone();
        words.wrap.max_width = room.max(0.0);
        ui.painter().layout_job(words)
    }

    fn rows(&self, ui: &Ui, room: f32) -> f32 {
        if !self.wraps {
            return 1.0;
        }
        self.galley(ui, room)
            .rows
            .len()
            .max(1)
            .to_f32()
            .unwrap_or(1.0)
    }

    fn one_line(ui: &Ui, mut words: LayoutJob, room: f32) -> Arc<Galley> {
        words.wrap.max_width = room.max(0.0);
        words.wrap.max_rows = 1;
        words.wrap.break_anywhere = true;
        ui.painter().layout_job(words)
    }
}

pub struct PrRow<'a> {
    pub line: &'a OwnerLine,
    pub indent: bool,
    pub key: &'a str,
}

impl PrRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::ROW + 2.0 * theme::ROW_PAD),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.line.text.as_str()));
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let depth = if self.indent { 2.0 } else { 1.0 };
        let left =
            rect.left() + theme::PAD + depth * theme::TREE_STEP + theme::CARET + theme::TIGHT_GAP;
        Under::owner(self.line, t).paint(ui, rect, left, rect.center().y, self.key);
        rect
    }
}
