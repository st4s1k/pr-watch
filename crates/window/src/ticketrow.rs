use crate::blockedline::{BlockedLine, BlockedLineUi};
use crate::pending::Pending;
use crate::rowactions::{detail_button, RowAction};
use crate::ticketbranch::Kid;
use crate::ticketcolumns::Columns;
use crate::tickets::{JiraLine, Note, OwnerLine, TicketRow};
use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Color32, FontId, Galley, Layout, Pos2, Rect, Response,
    Role, Sense, TextFormat, TextWrapMode, Ui, UiBuilder, WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_ui::density::Density;
use prw_ui::parts::text_width;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Palette};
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
    pub foot_shown: bool,
}

#[derive(Clone, Copy, Default)]
pub struct RowLook {
    pub columns: Columns,
    pub depth: u8,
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
    pub detail: bool,
    pub sub_kids: Vec<Kid>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeadShape {
    OneLine,
    ButtonsBelow,
    FactsBelow,
    BesideUnder,
}

impl HeadShape {
    fn high(self) -> f32 {
        match self {
            HeadShape::OneLine | HeadShape::BesideUnder => theme::TICKET_ROW,
            HeadShape::ButtonsBelow | HeadShape::FactsBelow => theme::TICKET_ROW + theme::ROW,
        }
    }
}

struct Head {
    pressed: Option<usize>,
    detail: bool,
    cut: bool,
    buttons_left: f32,
}

impl RowView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let indent = f32::from(self.look.depth) * theme::TREE_STEP;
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
                let high = line.high(ui, room);
                (line, high)
            })
            .collect();
        let shape = self.head_shape(ui, under.first().map(|(line, _)| line), room);
        let head_high = shape.high();
        let high = head_high + under.iter().map(|(_, high)| high).sum::<f32>();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, true, self.look.flags.open, row.title.as_str())
        });
        let hovered = response.hovered() || theme::forced_hover(ui.ctx());
        if self.look.flags.picked {
            ui.painter()
                .add(prw_ui::widgets::picked_shape(t, rect, theme::NO_GAP));
        } else if hovered {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
        }
        let caret = rect.left() + theme::PAD + indent;
        let left = caret + theme::CARET + theme::TIGHT_GAP;
        let first = rect.top() + theme::TICKET_ROW / 2.0;
        if row.opens() {
            widgets::caret(
                ui,
                Pos2::new(caret + theme::CARET / 2.0, first),
                self.look.flags.open,
            );
        }
        let head = match shape {
            HeadShape::OneLine => self.wide_head(ui, rect, left, first, first),
            HeadShape::ButtonsBelow => {
                self.wide_head(ui, rect, left, first, Self::second_line(rect))
            }
            HeadShape::FactsBelow | HeadShape::BesideUnder => {
                self.narrow_head(ui, rect, left, first)
            }
        };
        let mut top = rect.top() + head_high;
        let mut sub_kids = Vec::with_capacity(under.len());
        let edge = rect.right() - theme::PAD;
        let mut right = if shape == HeadShape::BesideUnder {
            head.buttons_left
        } else {
            edge
        };
        for (line, high) in under {
            let cy = top + theme::SUB_ROW / 2.0;
            sub_kids.push(Kid::sub_line(rect, self.look.depth + 1, cy));
            line.paint(ui, left, right, cy, &row.key);
            right = edge;
            top += high;
        }
        let response = if head.cut {
            response.on_hover_text(row.title.as_str())
        } else {
            response
        };
        Painted {
            response,
            pressed: head.pressed,
            detail: head.detail,
            sub_kids,
        }
    }

    fn second_line(rect: Rect) -> f32 {
        rect.top() + theme::TICKET_ROW + theme::ROW / 2.0
    }

    fn head_shape(&self, ui: &Ui, under: Option<&Under<'_>>, room: f32) -> HeadShape {
        if !Density::of(ui.available_width()).is_wide() {
            return if self.icons_fit_beside(ui, under, room) {
                HeadShape::BesideUnder
            } else {
                HeadShape::FactsBelow
            };
        }
        let title = self.title_width(ui).min(theme::TICKET_TITLE_MIN);
        let needed = self.key_width(ui)
            + theme::SMALL_GAP
            + title
            + theme::WIDE_GAP
            + self.buttons_width(ui)
            + self.look.columns.wide();
        if needed <= room + theme::WIDE_GAP {
            HeadShape::OneLine
        } else {
            HeadShape::ButtonsBelow
        }
    }

    fn shows_status(&self) -> bool {
        !self.row.quiet.status && !self.row.status.is_empty()
    }

    fn shows_priority(&self) -> bool {
        !self.row.quiet.priority && !self.row.priority.is_empty()
    }

    fn shows_points(&self) -> bool {
        !self.row.points.is_empty()
    }

    fn icons_fit_beside(&self, ui: &Ui, line: Option<&Under<'_>>, room: f32) -> bool {
        if self.shows_status() || self.shows_points() || self.shows_priority() {
            return false;
        }
        let Some(line) = line.filter(|_| self.head_actions().all(|(_, action)| action.is_chat()))
        else {
            return false;
        };
        line.high(ui, room - self.buttons_width(ui) - theme::WIDE_GAP) <= theme::SUB_ROW
    }

    fn buttons_width(&self, ui: &Ui) -> f32 {
        self.head_actions()
            .map(|(_, action)| Self::gap_after(action) + action.width(ui))
            .sum::<f32>()
            + theme::ICON_BUTTON.x
    }

    fn gap_after(action: &RowAction<'_>) -> f32 {
        if action.is_chat() {
            theme::ICON_BAR_GAP
        } else {
            theme::WIDE_GAP
        }
    }

    fn head_actions(&self) -> impl DoubleEndedIterator<Item = (usize, &RowAction<'_>)> {
        self.actions
            .iter()
            .enumerate()
            .filter(|(_, action)| !self.look.flags.foot_shown || action.is_chat())
    }

    fn wide_head(&self, ui: &mut Ui, rect: Rect, left: f32, cy: f32, buttons_cy: f32) -> Head {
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
        if let Some(spot) = priority.filter(|_| self.shows_priority()) {
            let colour = tint(ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted));
            Self::word(ui, spot, row.priority_mark(), colour);
            self.tip(ui, spot, "priority", &row.priority);
        }
        if let Some(spot) = points.filter(|_| self.shows_points()) {
            self.points(ui, spot);
        }
        if let Some(spot) = status.filter(|_| self.shows_status()) {
            let colour = tint(ink(&STATUS, &row.tone, t).unwrap_or(t.muted));
            widgets::status_in(ui, spot, &row.status, colour, calm || row.tone == "done");
        }
        let (pressed, detail, buttons_left) = self.buttons(ui, left, right, buttons_cy);
        let title_right = if buttons_cy > cy { right } else { buttons_left };
        let cut = self.key_and_title(ui, left, title_right, cy);
        Head {
            pressed,
            detail,
            cut,
            buttons_left,
        }
    }

    fn narrow_head(&self, ui: &mut Ui, rect: Rect, left: f32, cy: f32) -> Head {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let calm = self.look.stale;
        let right = (rect.right() - theme::PAD).max(left);
        let cut = self.key_and_title(ui, left, right, cy);
        let cy2 = Self::second_line(rect);
        let (pressed, detail, buttons_left) = self.buttons(ui, left, right, cy2);
        let meta_right = (buttons_left + theme::WIDE_GAP - theme::SMALL_GAP).max(left);
        let tint = |colour: Color32| if calm { t.muted } else { colour };
        let mut x = left;
        if self.shows_status() {
            let avail = (meta_right - x).max(0.0);
            let min_status = theme::STATUS_DOT_BOX + theme::STATUS_DOT_GAP + theme::SMALL_GAP;
            if avail > min_status {
                let full = widgets::status_width(ui, &row.status);
                let w = full.min(avail);
                let spot = Rect::from_min_size(
                    Pos2::new(x, cy2 - theme::ROW / 2.0),
                    egui::vec2(w, theme::ROW),
                );
                let colour = tint(ink(&STATUS, &row.tone, t).unwrap_or(t.muted));
                widgets::status_in(ui, spot, &row.status, colour, calm || row.tone == "done");
                if full > avail {
                    self.tip(ui, spot, "status", &row.status);
                }
                x += w + theme::SMALL_GAP;
            }
        }
        if self.shows_points() {
            let wide = SplitRow::label_w(ui, row.points_number());
            if x + wide <= meta_right {
                let spot = Rect::from_min_size(
                    Pos2::new(x, cy2 - theme::ROW / 2.0),
                    egui::vec2(wide, theme::ROW),
                );
                self.points(ui, spot);
                x += wide + theme::SMALL_GAP;
            }
        }
        if self.shows_priority() {
            let mark = row.priority_mark();
            let pw = SplitRow::label_w(ui, mark);
            if pw > 0.0 && x + pw <= meta_right {
                let spot = Rect::from_min_size(
                    Pos2::new(x, cy2 - theme::ROW / 2.0),
                    egui::vec2(pw, theme::ROW),
                );
                let colour = tint(ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted));
                Self::word(ui, spot, mark, colour);
                self.tip(ui, spot, "priority", &row.priority);
            }
        }
        Head {
            pressed,
            detail,
            cut,
            buttons_left,
        }
    }

    fn points(&self, ui: &Ui, spot: Rect) {
        ui.painter().text(
            spot.center(),
            Align2::CENTER_CENTER,
            self.row.points_number(),
            theme::regular(theme::BODY),
            theme::tokens(ui.ctx()).muted,
        );
        self.tip(ui, spot, "points", &self.row.points_tip());
    }

    fn key_words(&self) -> String {
        format!("{} ↗", self.row.key)
    }

    fn key_width(&self, ui: &Ui) -> f32 {
        text_width(ui.ctx(), &self.key_words(), theme::regular(theme::BODY))
    }

    fn title_width(&self, ui: &Ui) -> f32 {
        let (font, _) = self.title_look(theme::tokens(ui.ctx()));
        text_width(ui.ctx(), &self.row.title, font)
    }

    fn key_and_title(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let key = self.key_words();
        let size = ui
            .painter()
            .layout_no_wrap(key.clone(), theme::regular(theme::BODY), t.blue)
            .size();
        let avail = (right - left).max(0.0);
        let key_w = size.x.min(avail);
        let at = Rect::from_min_size(
            Pos2::new(left, cy - size.y / 2.0),
            egui::vec2(key_w, size.y),
        );
        if row.url.is_empty() {
            let galley = widgets::truncated(ui, &key, theme::regular(theme::BODY), t.blue, key_w);
            let painter = ui.painter_at(at.intersect(ui.clip_rect()));
            painter.galley(at.min, galley, t.blue);
        } else {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(at)
                    .id_salt(("ticket-link", &row.key)),
            );
            child.set_clip_rect(at.intersect(ui.clip_rect()));
            child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            controls::web_link(&mut child, &key, &row.url);
        }
        let x = left + key_w + theme::SMALL_GAP;
        let (font, colour) = self.title_look(t);
        let title = widgets::truncated(ui, &row.title, font, colour, (right - x).max(0.0));
        let cut = title.elided;
        ui.painter()
            .galley(Pos2::new(x, cy - title.size().y / 2.0), title, colour);
        cut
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

    fn buttons(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (Option<usize>, bool, f32) {
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(
            Pos2::new(left.min(right), cy - half),
            Pos2::new(right, cy + half),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("ticket-actions", &self.row.key)),
        );
        child.set_clip_rect(strip.intersect(ui.clip_rect()));
        let mut pressed = None;
        let mut detail = false;
        let mut drew_detail = false;
        for (n, action) in self.head_actions().rev() {
            child.spacing_mut().item_spacing.x = Self::gap_after(action);
            if self.look.flags.foot_shown {
                child.allocate_space(theme::ICON_BUTTON);
            } else if action.show(&mut child, self.pending) {
                pressed = Some(n);
            }
            if action.is_chat() && !drew_detail {
                child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                detail = detail_button(&mut child, &self.row.key).clicked();
                drew_detail = true;
            }
        }
        if !drew_detail {
            detail = detail_button(&mut child, &self.row.key).clicked();
        }
        (pressed, detail, child.min_rect().left() - theme::WIDE_GAP)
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
        let owner_text = owner.as_ref().map(|now| now.text.clone());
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
        if let Some(line) = row.blocked.as_ref() {
            lines.push(Under::blocked(line));
        }
        if let Some(note) = row.comment.as_ref().filter(|note| !note.text.is_empty()) {
            lines.push(Under::comment(note, t));
        }
        if !row.later.is_empty() {
            lines.push(Under::later(&row.later, t));
        }
        let dup_wait = |line: &JiraLine| {
            line.waits
                && (owner_text.as_deref() == Some(line.text.as_str())
                    || stage.is_some_and(|stage| stage.text == line.text))
        };
        if let Some(line) = row
            .jira
            .as_ref()
            .filter(|line| (line.failed || line.waits) && !dup_wait(line))
        {
            lines.push(Under::jira(line, t));
        }
        lines
    }
}

fn remind(words: &mut LayoutJob, reminded: &str, t: &Palette) {
    if reminded.is_empty() {
        return;
    }
    let plain = |colour| TextFormat::simple(theme::regular(theme::SUB_TEXT), colour);
    words.append(" · ", 0.0, plain(t.faint));
    words.append(reminded, 0.0, plain(t.amber));
}

struct Under<'a> {
    dot: Option<Color32>,
    words: LayoutJob,
    link: Option<&'a str>,
    hover_link: Option<String>,
    blocked: Option<&'a BlockedLine>,
    wraps: bool,
}

impl<'a> Under<'a> {
    fn owner(now: &OwnerLine, t: &Palette) -> Under<'a> {
        let tone = ink(&OWNER, &now.tone, t);
        let mut words = LayoutJob::default();
        if !now.label.is_empty() {
            let format =
                TextFormat::simple(theme::semibold(theme::SUB_TEXT), tone.unwrap_or(t.muted));
            words.append(&format!("{} ", now.label), 0.0, format);
        }
        let colour = tone.map_or(t.muted, |_| t.text);
        words.append(
            &now.text,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), colour),
        );
        Under {
            dot: Some(tone.unwrap_or(t.muted)),
            link: None,
            hover_link: (!now.href.is_empty()).then(|| now.href.clone()),
            blocked: None,
            wraps: now.tone == YOU,
            words,
        }
    }

    fn step(stage: &Note, t: &Palette) -> Under<'a> {
        let mut words = LayoutJob::default();
        words.append(
            &stage.text,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), t.muted),
        );
        remind(&mut words, &stage.reminded, t);
        Under {
            dot: None,
            words,
            link: None,
            hover_link: (!stage.href.is_empty()).then(|| stage.href.clone()),
            blocked: None,
            wraps: false,
        }
    }

    fn comment(note: &Note, t: &Palette) -> Under<'a> {
        let mut words = LayoutJob::default();
        words.append(
            &note.text,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), t.amber),
        );
        Under {
            dot: Some(t.amber),
            link: None,
            hover_link: None,
            blocked: None,
            wraps: false,
            words,
        }
    }

    fn later(words: &str, t: &Palette) -> Under<'a> {
        let mut job = LayoutJob::default();
        job.append(
            words,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), t.muted),
        );
        Under {
            dot: None,
            words: job,
            link: None,
            hover_link: None,
            blocked: None,
            wraps: false,
        }
    }

    fn blocked(line: &'a BlockedLine) -> Under<'a> {
        Under {
            dot: None,
            words: LayoutJob::default(),
            link: None,
            hover_link: None,
            blocked: Some(line),
            wraps: false,
        }
    }

    fn jira(line: &'a JiraLine, t: &Palette) -> Under<'a> {
        let mut under = Under::later(&line.text, t);
        under.link = line.href.as_deref().filter(|href| !href.is_empty());
        under
    }

    fn paint(self, ui: &mut Ui, left: f32, right: f32, cy: f32, key: &str) {
        let x = if let Some(colour) = self.dot {
            ui.painter().circle_filled(
                Pos2::new(left + theme::SUB_DOT_RADIUS, cy),
                theme::SUB_DOT_RADIUS,
                colour,
            );
            left + theme::SUB_DOT_RADIUS * 2.0 + theme::STATUS_DOT_GAP
        } else {
            left
        };
        let room = right - x;
        let spot = Rect::from_min_max(
            Pos2::new(x, cy - theme::SUB_ROW / 2.0),
            Pos2::new(x + room.max(0.0), cy + theme::SUB_ROW / 2.0),
        );
        if let Some(line) = self.blocked {
            let mut child = Self::line_ui(ui, spot, "ticket-blocked", key);
            child.style_mut().override_font_id = Some(theme::regular(theme::SUB_TEXT));
            line.show(&mut child, theme::tokens(ui.ctx()).muted);
            return;
        }
        if let Some(url) = self.link {
            let mut child = Self::line_ui(ui, spot, "ticket-line", key);
            controls::web_link(&mut child, &self.words.text, url);
            return;
        }
        if let Some(url) = self.hover_link {
            let mut child = Self::line_ui(ui, spot, "ticket-wait-link", key);
            child.style_mut().override_font_id = Some(theme::regular(theme::SUB_TEXT));
            let colour = theme::tokens(ui.ctx()).muted;
            let text = self.words.text.as_str();
            let line = child.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                if let Some((lead, linked, rest)) = split_inline_link(text, &url) {
                    if !lead.is_empty() {
                        ui.add(
                            egui::Label::new(egui::RichText::new(lead).color(colour))
                                .selectable(false),
                        );
                    }
                    controls::web_link(ui, &format!("{linked} ↗"), &url);
                    if !rest.is_empty() {
                        ui.add(
                            egui::Label::new(egui::RichText::new(rest).color(colour))
                                .selectable(false)
                                .truncate(),
                        );
                    }
                } else {
                    let label = if text.is_empty() { url.as_str() } else { text };
                    controls::web_link(ui, &format!("{label} ↗"), &url);
                }
            });
            widgets::tooltip(line.response.interact(Sense::hover()), &url);
            return;
        }
        let galley = self.galley(ui, room);
        if galley.elided {
            let id = ui.make_persistent_id(("ticket-line-tip", key, &self.words.text));
            widgets::tooltip(ui.interact(spot, id, Sense::hover()), &self.words.text);
        }
        let unset = theme::tokens(ui.ctx()).text;
        let top = cy - Self::line_high(&galley) / 2.0;
        ui.painter().galley(Pos2::new(x, top), galley, unset);
    }

    fn line_ui(ui: &mut Ui, spot: Rect, kind: &str, key: &str) -> Ui {
        let mut child = ui.new_child(UiBuilder::new().max_rect(spot).id_salt((kind, key)));
        child.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
        child
    }

    fn galley(&self, ui: &Ui, room: f32) -> Arc<Galley> {
        if !self.wraps {
            return Self::one_line(ui, self.words.clone(), room);
        }
        let mut words = self.words.clone();
        words.wrap.max_width = room.max(0.0);
        ui.painter().layout_job(words)
    }

    fn high(&self, ui: &Ui, room: f32) -> f32 {
        if !self.wraps {
            return theme::SUB_ROW;
        }
        let galley = self.galley(ui, room);
        theme::SUB_ROW + galley.size().y - Self::line_high(&galley)
    }

    fn line_high(galley: &Galley) -> f32 {
        galley.size().y / galley.rows.len().max(1).to_f32().unwrap_or(1.0)
    }

    fn one_line(ui: &Ui, mut words: LayoutJob, room: f32) -> Arc<Galley> {
        words.wrap.max_width = room.max(0.0);
        words.wrap.max_rows = 1;
        words.wrap.break_anywhere = true;
        ui.painter().layout_job(words)
    }
}

fn split_inline_link<'a>(text: &'a str, url: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let trimmed = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .trim_end_matches('/');
    let key = trimmed.rsplit('/').next().filter(|part| !part.is_empty())?;
    let (lead, rest) = text.split_once(key)?;
    Some((lead, &text[lead.len()..lead.len() + key.len()], rest))
}

pub struct PrRow<'a> {
    pub line: &'a OwnerLine,
    pub depth: u8,
    pub key: &'a str,
}

impl PrRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::SUB_ROW),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.line.text.as_str()));
        let left = rect.left() + theme::PAD + f32::from(self.depth) * theme::TREE_STEP;
        let right = rect.right() - theme::PAD;
        Under::owner(self.line, t).paint(ui, left, right, rect.center().y, self.key);
        rect
    }
}
