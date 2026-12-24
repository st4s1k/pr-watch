use crate::blockedline::{BlockedLine, BlockedLineUi};
use crate::rowtext::RowSpot;
use crate::tickets::{JiraLine, Note, OwnerLine, TicketRow};
use eframe::egui::{
    self, text::LayoutJob, Color32, Galley, Pos2, Rect, Sense, TextFormat, TextWrapMode, Ui,
    UiBuilder,
};
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette};
use prw_ui::{controls, widgets};
use std::sync::Arc;

type Ink = fn(&Palette) -> Color32;

const YOU: &str = "you";
const PR_LINE: &str = "pr";
const OWNER: [(&str, Ink); 3] = [(YOU, |t| t.amber), ("run", |t| t.blue), ("fix", |t| t.red)];

fn owner_ink(kind: &str, t: &Palette) -> Option<Color32> {
    OWNER
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, ink)| ink(t))
}

fn remind(words: &mut LayoutJob, reminded: &str, t: &Palette) {
    if reminded.is_empty() {
        return;
    }
    let plain = |colour| TextFormat::simple(theme::regular(theme::SUB_TEXT), colour);
    words.append("\u{00A0}\u{00B7}\u{00A0}", 0.0, plain(t.faint));
    words.append(&reminded.replace(' ', "\u{00A0}"), 0.0, plain(t.amber));
}

pub struct TicketUnder<'a> {
    dot: Option<Color32>,
    words: LayoutJob,
    link: Option<&'a str>,
    hover_link: Option<String>,
    blocked: Option<&'a BlockedLine>,
    wraps: bool,
}

impl<'a> TicketUnder<'a> {
    pub fn for_row(row: &'a TicketRow, open: bool, t: &Palette) -> Vec<Self> {
        Self::collect(row, open, false, t)
    }

    pub fn for_detail(row: &'a TicketRow, amber_shown: bool, t: &Palette) -> Vec<Self> {
        Self::collect(row, false, amber_shown, t)
    }

    fn collect(row: &'a TicketRow, open: bool, amber_shown: bool, t: &Palette) -> Vec<Self> {
        let mut lines = Vec::new();
        let listed = open && !row.prs.is_empty();
        let owner = row
            .owner()
            .filter(|now| !now.text.is_empty() && (!listed || now.kind != PR_LINE));
        let stage = row.stage.as_ref().filter(|stage| !stage.text.is_empty());
        let asks_you = owner.as_ref().is_some_and(|now| now.tone == YOU);
        let joined = stage.filter(|stage| stage.yours && asks_you);
        let owner_text = owner.as_ref().map(|now| now.text.clone());
        if let Some(now) = owner.filter(|_| !(amber_shown && asks_you)) {
            let mut under = Self::owner(&now, t);
            if let Some(stage) = joined {
                remind(&mut under.words, &stage.reminded, t);
            }
            lines.push(under);
        }
        let keep_stage = stage.is_some_and(|stage| stage.state() == "waits" || stage.parked);
        let barred = open && row.work.is_some() && !keep_stage;
        if let Some(stage) = stage.filter(|_| !barred && joined.is_none()) {
            lines.push(Self::step(stage, t));
        }
        if let Some(line) = row.blocked.as_ref() {
            lines.push(Self::blocked(line));
        }
        if let Some(note) = row.comment.as_ref().filter(|note| !note.text.is_empty()) {
            lines.push(Self::comment(note, t));
        }
        if !row.later.is_empty() {
            lines.push(Self::later(&row.later, t));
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
            lines.push(Self::jira(line, t));
        }
        lines
    }

    pub fn owner(now: &OwnerLine, t: &Palette) -> Self {
        let tone = owner_ink(&now.tone, t);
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
        Self {
            dot: Some(tone.unwrap_or(t.muted)),
            link: None,
            hover_link: (!now.href.is_empty()).then(|| now.href.clone()),
            blocked: None,
            wraps: now.tone == YOU,
            words,
        }
    }

    fn step(stage: &Note, t: &Palette) -> Self {
        let mut words = LayoutJob::default();
        words.append(
            &stage.text,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), t.muted),
        );
        remind(&mut words, &stage.reminded, t);
        Self {
            dot: None,
            words,
            link: None,
            hover_link: (!stage.href.is_empty()).then(|| stage.href.clone()),
            blocked: None,
            wraps: false,
        }
    }

    fn comment(note: &Note, t: &Palette) -> Self {
        let mut words = LayoutJob::default();
        words.append(
            &note.text,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), t.amber),
        );
        Self {
            dot: Some(t.amber),
            link: None,
            hover_link: None,
            blocked: None,
            wraps: false,
            words,
        }
    }

    fn later(words: &str, t: &Palette) -> Self {
        let mut job = LayoutJob::default();
        job.append(
            words,
            0.0,
            TextFormat::simple(theme::regular(theme::SUB_TEXT), t.muted),
        );
        Self {
            dot: None,
            words: job,
            link: None,
            hover_link: None,
            blocked: None,
            wraps: false,
        }
    }

    fn blocked(line: &'a BlockedLine) -> Self {
        Self {
            dot: None,
            words: LayoutJob::default(),
            link: None,
            hover_link: None,
            blocked: Some(line),
            wraps: false,
        }
    }

    fn jira(line: &'a JiraLine, t: &Palette) -> Self {
        let mut under = Self::later(&line.text, t);
        under.link = line.href.as_deref().filter(|href| !href.is_empty());
        under
    }

    fn dot_offset(&self) -> f32 {
        if self.dot.is_some() {
            theme::STATUS_DOT_BOX + theme::STATUS_DOT_GAP
        } else {
            0.0
        }
    }

    pub fn paint(self, ui: &mut Ui, left: f32, right: f32, cy: f32, key: &str) -> Option<String> {
        let x = if let Some(colour) = self.dot {
            ui.painter().circle_filled(
                Pos2::new(left + theme::STATUS_DOT_BOX / 2.0, cy),
                theme::SUB_DOT_RADIUS,
                colour,
            );
            left + self.dot_offset()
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
            return None;
        }
        if let Some(url) = self.link {
            let mut child = Self::line_ui(ui, spot, "ticket-line", key);
            if let Some(pr_key) = pr_key_from_href(url) {
                return widgets::link(&mut child, &self.words.text, false)
                    .clicked()
                    .then_some(pr_key);
            }
            controls::web_link(&mut child, &self.words.text, url);
            return None;
        }
        if let Some(url) = self.hover_link {
            let mut child = Self::line_ui(ui, spot, "ticket-wait-link", key);
            child.style_mut().override_font_id = Some(theme::regular(theme::SUB_TEXT));
            return Self::inline_link(&mut child, &self.words.text, &url, true);
        }
        let galley = self.galley(ui, room);
        if self.wraps {
            let unset = theme::tokens(ui.ctx()).text;
            let top = cy - Self::line_high(&galley) / 2.0;
            ui.painter().galley(Pos2::new(x, top), galley, unset);
        } else {
            RowSpot { left: x, cy }.words(ui, galley, &self.words.text, (key, &self.words.text));
        }
        None
    }

    pub fn show(self, ui: &mut Ui) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        if let Some(line) = self.blocked {
            ui.scope(|ui| {
                ui.style_mut().override_font_id = Some(theme::regular(theme::SUB_TEXT));
                line.show(ui, t.muted);
            });
            return None;
        }
        if let Some(url) = self.link {
            if let Some(pr_key) = pr_key_from_href(url) {
                return widgets::link(ui, &self.words.text, false)
                    .clicked()
                    .then_some(pr_key);
            }
            controls::web_link(ui, &self.words.text, url);
            return None;
        }
        if let Some(url) = self.hover_link {
            let mut open_pr = None;
            ui.scope(|ui| {
                ui.style_mut().override_font_id = Some(theme::regular(theme::SUB_TEXT));
                open_pr = Self::inline_link(ui, &self.words.text, &url, false);
            });
            return open_pr;
        }
        let x_offset = self.dot_offset();
        let room = (ui.available_width() - x_offset).max(0.0);
        let mut words = self.words;
        words.wrap.max_width = room;
        let galley = ui.painter().layout_job(words);
        let line_high = Self::line_high(&galley);
        let high = galley.size().y.max(theme::SUB_ROW);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::hover());
        let top = if galley.rows.len() <= 1 {
            rect.center().y - galley.size().y / 2.0
        } else {
            rect.top()
        };
        if let Some(colour) = self.dot {
            ui.painter().circle_filled(
                Pos2::new(
                    rect.left() + theme::STATUS_DOT_BOX / 2.0,
                    top + line_high / 2.0,
                ),
                theme::SUB_DOT_RADIUS,
                colour,
            );
        }
        ui.painter()
            .galley(Pos2::new(rect.left() + x_offset, top), galley, t.text);
        None
    }

    fn inline_link(ui: &mut Ui, text: &str, url: &str, truncate: bool) -> Option<String> {
        if let Some(key) = pr_key_from_href(url) {
            let label = if text.is_empty() { url } else { text };
            let clicked = if truncate {
                ui.horizontal(|ui| widgets::link(ui, label, false).clicked())
                    .inner
            } else {
                ui.horizontal_wrapped(|ui| widgets::link(ui, label, false).clicked())
                    .inner
            };
            return clicked.then_some(key);
        }
        let colour = theme::tokens(ui.ctx()).muted;
        let draw = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = theme::NO_GAP;
            if let Some((lead, linked, rest)) = split_inline_link(text, url) {
                if !lead.is_empty() {
                    ui.add(
                        egui::Label::new(egui::RichText::new(lead).color(colour)).selectable(false),
                    );
                }
                controls::web_link(ui, &format!("{linked} ↗"), url);
                if !rest.is_empty() {
                    let label =
                        egui::Label::new(egui::RichText::new(rest).color(colour)).selectable(false);
                    if truncate {
                        ui.add(label.truncate());
                    } else {
                        ui.add(label.wrap());
                    }
                }
            } else {
                let label = if text.is_empty() { url } else { text };
                controls::web_link(ui, &format!("{label} ↗"), url);
            }
        };
        let line = if truncate {
            ui.horizontal(draw)
        } else {
            ui.horizontal_wrapped(draw)
        };
        widgets::tooltip(line.response.interact(Sense::hover()), url);
        None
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

    pub fn high(&self, ui: &Ui, room: f32) -> f32 {
        if !self.wraps {
            return theme::SUB_ROW;
        }
        let galley = self.galley(ui, room - self.dot_offset());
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

pub fn pr_key_from_href(href: &str) -> Option<String> {
    let rest = href.strip_prefix('#')?;
    let rest = rest.strip_prefix("my-prs/").unwrap_or(rest);
    let (repo, num) = rest.rsplit_once('/')?;
    if repo.is_empty() || num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(format!("{repo}#{num}"))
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
