// One ticket of the My tickets pane, painted by hand as a My PRs row is: a first line with the key, the title and, at the
// right, the status, points and priority; under it the owner line, the step, a new comment and what a future ticket waits
// for, each only when `prw` gave it. The colours come from the tone `prw` names, through the tables below.
use crate::rowactions::RowAction;
use crate::tickets::{JiraLine, Note, OwnerLine, TicketRow};
use eframe::egui::{
    self, text::LayoutJob, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role,
    Sense, Stroke, TextFormat, TextWrapMode, Ui, UiBuilder, WidgetInfo,
};
use prw_ui::theme::{self, Palette};
use prw_ui::{controls, widgets};
use std::sync::Arc;

type Ink = fn(&Palette) -> Color32;

/// A status by its kind. A kind that is not here (to do, or none) is calm.
const STATUS: [(&str, Ink); 4] = [
    ("prog", |t| t.blue),
    ("rev", |t| t.violet),
    ("block", |t| t.red),
    ("done", |t| t.green),
];

/// A priority by Jira's own word. Low and lowest are calm.
const PRIORITY: [(&str, Ink); 3] = [
    ("highest", |t| t.red),
    ("high", |t| t.amber),
    ("medium", |t| t.text),
];

/// An owner line by its tone: it waits for you, it is at work, it needs a fix. Any other tone is calm.
const OWNER: [(&str, Ink); 3] = [
    ("you", |t| t.amber),
    ("run", |t| t.blue),
    ("fix", |t| t.red),
];

/// The colour a table gives `kind`, none when the kind is not in it.
fn ink(table: &[(&str, Ink)], kind: &str, t: &Palette) -> Option<Color32> {
    table
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, ink)| ink(t))
}

/// The ink of a status of this kind (`TicketRow::tone`): the one table the row and Expand share. A calm kind is muted.
pub fn status_ink(kind: &str, t: &Palette) -> Color32 {
    ink(&STATUS, kind, t).unwrap_or(t.muted)
}

/// How a row stands in the list.
#[derive(Clone, Copy, Default)]
pub struct RowLook {
    /// A subtask: one caret in from its story.
    pub indent: bool,
    /// A story that shows its subtasks.
    pub open: bool,
    pub picked: bool,
    /// The list is the one before a read that failed: its words go quiet.
    pub stale: bool,
}

/// A row, ready to paint, with the buttons `prw` gave it.
pub struct RowView<'a> {
    pub row: &'a TicketRow,
    pub look: RowLook,
    pub actions: &'a [RowAction<'a>],
}

/// What painting a row gave.
pub struct Painted {
    /// The row's click, which is not a click on the key's link or on a button.
    pub response: Response,
    /// The button pressed, by its place in `actions`.
    pub pressed: Option<usize>,
}

impl RowView<'_> {
    /// Paints the row. Its buttons stand at the right of the first line, unless it is open with a card under it: the
    /// card shows them at its foot.
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let under = self.under(t);
        let high = theme::ROW * (1 + under.len()) as f32;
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
        let pressed = self.first_line(ui, rect, left, first);
        let mut cy = first;
        for line in under {
            cy += theme::ROW;
            line.paint(ui, rect, left, cy, &row.key);
        }
        Painted { response, pressed }
    }

    /// The key as a link to its page, the title, and at the right the status, the points and the priority.
    fn first_line(&self, ui: &mut Ui, rect: Rect, left: f32, cy: f32) -> Option<usize> {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let calm = self.look.stale;
        let mut right = rect.right() - theme::PAD;
        let status = ink(&STATUS, &row.tone, t).unwrap_or(t.muted);
        let priority = ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted);
        for (words, colour) in [
            (&row.priority, priority),
            (&row.points, t.muted),
            (&row.status, status),
        ] {
            if words.is_empty() {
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
        ui.painter()
            .galley(Pos2::new(x, cy - title.size().y / 2.0), title, colour);
        pressed
    }

    /// The row's buttons in a strip that ends at `right` and grows to the left, the first of them leftmost, each in a
    /// child of its own so a click on one is not a click on the row. They stand only while the row has no open card.
    /// Gives the button pressed and where the title must end: before the strip, with a gap.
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
            if action.show(&mut child).clicked() {
                pressed = Some(n);
            }
        }
        (pressed, child.min_rect().left() - theme::WIDE_GAP)
    }

    /// A Done title is quiet, someone else's is grey, and so is every title of a list that is out of date.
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

    /// The lines under the first, in the order they stand: the owner line, the step, the comment, what it waits for. A
    /// started ticket that is open leaves the step out: the bar under it says it.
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

/// One line under a row's first: its words, and the dot before them when it has one.
struct Under<'a> {
    dot: Option<Color32>,
    words: LayoutJob,
    /// The page the whole line opens, when it is a link.
    link: Option<&'a str>,
}

impl<'a> Under<'a> {
    /// A dot in the tone, the label in the tone's colour, then the words: calm ones are muted.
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

    /// The step's words in grey, then when it was last reminded in amber.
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

    /// A new comment by someone else: an amber dot and amber words.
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

    /// A Jira call that failed, or what a story's move waits for: muted words, a link when `prw` gave a page (main's red
    /// run). Its dot is none: the owner line carries the tone.
    fn jira(line: &'a JiraLine, t: &Palette) -> Under<'a> {
        let mut under = Under::later(&line.text, t);
        under.link = Some(line.href.as_str()).filter(|href| !href.is_empty());
        under
    }

    /// Paints the line at height `cy` of `rect`, its words cut with … at the row's right edge. `key` is the row's, so a
    /// link has an id of its own.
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
        let unset = theme::tokens(ui.ctx()).text; // every section of the words has its own colour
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
