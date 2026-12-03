use crate::pending::Pending;
use crate::rowactions::RowAction;
use crate::tickets::{JiraLine, Note, OwnerLine, TicketRow};
use eframe::egui::{
    self, text::LayoutJob, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role,
    Sense, Stroke, TextFormat, TextWrapMode, Ui, UiBuilder, WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette};
use prw_ui::{controls, widgets};
use std::sync::Arc;

type Ink = fn(&Palette) -> Color32;

const STATUS: [(&str, Ink); 4] = [
    ("prog", |t| t.blue),
    ("rev", |t| t.violet),
    ("block", |t| t.red),
    ("done", |t| t.green),
];

const PRIORITY: [(&str, Ink); 3] = [
    ("highest", |t| t.red),
    ("high", |t| t.amber),
    ("medium", |t| t.text),
];

const OWNER: [(&str, Ink); 3] = [
    ("you", |t| t.amber),
    ("run", |t| t.blue),
    ("fix", |t| t.red),
];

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
pub struct RowLook {
    pub indent: bool,
    pub open: bool,
    pub picked: bool,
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
        let under = self.under(t);
        let high = theme::ROW * (1 + under.len()).to_f32().unwrap_or_default();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, true, self.look.open, row.title.as_str())
        });
        if self.look.picked {
            ui.painter().rect_filled(rect, 0.0, t.selected);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let indent = if self.look.indent { theme::CARET } else { 0.0 };
        let caret = rect.left() + theme::PAD + indent;
        let left = caret + theme::CARET + theme::TIGHT_GAP;
        let first = rect.top() + theme::ROW / 2.0;
        if row.opens() {
            widgets::caret(
                ui,
                Pos2::new(caret + theme::CARET / 2.0, first),
                self.look.open,
            );
        }
        let (pressed, cut) = self.first_line(ui, rect, left, first);
        let mut cy = first;
        for line in under {
            cy += theme::ROW;
            line.paint(ui, rect, left, cy, &row.key);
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
        let mut right = rect.right() - theme::PAD;
        let status = ink(&STATUS, &row.tone, t).unwrap_or(t.muted);
        let priority = ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted);
        for (words, colour, quiet) in [
            (&row.priority, priority, row.quiet.priority),
            (&row.points, t.muted, false),
            (&row.status, status, row.quiet.status),
        ] {
            if quiet || words.is_empty() {
                continue;
            }
            let colour = if calm { t.muted } else { colour };
            let galley =
                ui.painter()
                    .layout_no_wrap(words.clone(), theme::regular(theme::BODY), colour);
            right -= galley.size().x;
            ui.painter()
                .galley(Pos2::new(right, cy - galley.size().y / 2.0), galley, colour);
            right -= theme::WIDE_GAP;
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

    fn buttons(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (Option<usize>, f32) {
        if self.actions.is_empty() || (self.look.open && self.row.has_card()) {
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
        if let Some(now) = row.owner().filter(|now| !now.text.is_empty()) {
            lines.push(Under::owner(&now, t));
        }
        let barred = self.look.open && row.work.is_some();
        if let Some(stage) = row
            .stage
            .as_ref()
            .filter(|stage| !stage.text.is_empty() && !barred)
        {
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

struct Under<'a> {
    dot: Option<Color32>,
    words: LayoutJob,
    link: Option<&'a str>,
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
            words,
        }
    }

    fn step(stage: &Note, t: &Palette) -> Under<'a> {
        let mut words = LayoutJob::default();
        let plain = |colour| TextFormat::simple(theme::regular(theme::BODY), colour);
        words.append(&stage.text, 0.0, plain(t.muted));
        if !stage.reminded.is_empty() {
            words.append(" · ", 0.0, plain(t.faint));
            words.append(&stage.reminded, 0.0, plain(t.amber));
        }
        Under {
            dot: None,
            words,
            link: None,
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
        let galley = Self::one_line(ui, self.words, room);
        let unset = theme::tokens(ui.ctx()).text;
        ui.painter()
            .galley(Pos2::new(x, cy - galley.size().y / 2.0), galley, unset);
    }

    fn one_line(ui: &Ui, mut words: LayoutJob, room: f32) -> Arc<Galley> {
        words.wrap.max_width = room.max(0.0);
        words.wrap.max_rows = 1;
        words.wrap.break_anywhere = true;
        ui.painter().layout_job(words)
    }
}
