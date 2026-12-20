use crate::lastread::{fit_review_row, LastReadUi, ReviewRowWidths};
use crate::reviews::{CardToneUi, Checks, ReviewRow, RowKindUi, Said};
use crate::rowactions::detail_button;
use eframe::egui::{
    self, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role, Sense, Stroke,
    TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::{controls, parts, widgets};
use std::sync::Arc;

const LINES: f32 = 2.0;

pub struct ReviewRowView<'a> {
    pub row: &'a ReviewRow,
    pub now: i64,
    pub picked: bool,
}

pub struct ReviewRowDrawn {
    pub response: Response,
    pub detail: bool,
}

impl ReviewRowView<'_> {
    pub fn text_left() -> f32 {
        theme::PAD + theme::CARET + theme::CARET + theme::SMALL_GAP
    }

    pub fn blocker(row: &ReviewRow) -> Option<&'static str> {
        let has_conflict = row.words.to_ascii_lowercase().contains("conflict")
            || row.card.as_ref().is_some_and(|card| {
                card.pills
                    .iter()
                    .any(|pill| pill.words.to_ascii_lowercase().contains("conflict"))
            });
        if has_conflict {
            Some("Conflict")
        } else if row.checks == Checks::Red {
            Some("CI failed")
        } else {
            None
        }
    }

    pub fn show(&self, ui: &mut Ui) -> ReviewRowDrawn {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let high = theme::REVIEW_ROW;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, self.picked, row.label()));
        if self.picked {
            ui.painter()
                .add(prw_ui::widgets::picked_shape(t, rect, theme::NO_GAP));
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let pad_y = (high - theme::ROW * LINES) / 2.0;
        let first = rect.top() + pad_y + theme::ROW / 2.0;
        let second = first + theme::ROW;
        let mark_at = rect.left() + theme::PAD + theme::CARET + theme::CARET / 2.0;
        widgets::mark(ui, Pos2::new(mark_at, first), row.mark.mark());
        let left = rect.left() + Self::text_left();
        let detail_cell = Rect::from_center_size(
            Pos2::new(
                rect.right() - theme::PAD - theme::ICON_BUTTON.x / 2.0,
                rect.center().y,
            ),
            theme::ICON_BUTTON,
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(detail_cell)
                .id_salt(("review-detail", &row.key)),
        );
        let detail = detail_button(&mut child, &row.key).clicked();
        let right = detail_cell.left() - theme::WIDE_GAP;
        let title_right = self.tag_strip(ui, left, right, first);
        let title_cut = self.title(ui, left, title_right, first);
        self.details(ui, left, right, second);
        let mut hover_lines: Vec<String> = Vec::new();
        if title_cut {
            hover_lines.push(row.title.clone());
        }
        if let Some(size) = row.size() {
            hover_lines.push(size);
        }
        if !row.words.is_empty() {
            hover_lines.push(row.words.clone());
        }
        let response = if hover_lines.is_empty() {
            response
        } else {
            response.on_hover_ui(|ui| hover_lines.iter().for_each(|text| _ = ui.label(text)))
        };
        ReviewRowDrawn { response, detail }
    }

    pub(crate) fn tag(row: &ReviewRow) -> Option<&Said> {
        row.tag.as_ref().filter(|tag| !tag.words.is_empty())
    }

    pub(crate) fn tag_pill(ui: &mut Ui, tag: &Said) {
        let drawn = parts::pill(ui, &tag.words, tag.tone.pill(), false);
        if !tag.tip.is_empty() {
            drawn.on_hover_text(&tag.tip);
        }
    }

    fn tag_strip(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> f32 {
        let Some(tag) = Self::tag(self.row) else {
            return right;
        };
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(
            Pos2::new(left.min(right), cy - half),
            Pos2::new(right, cy + half),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("review-tag", &self.row.key)),
        );
        child.set_clip_rect(strip.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        Self::tag_pill(&mut child, tag);
        child.min_rect().left() - theme::WIDE_GAP
    }

    fn title(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let mark = match row.checks {
            Checks::Green => Some((Icon::Check, t.green)),
            Checks::Red => Some((Icon::Cross, t.red)),
            Checks::None => None,
        };
        let taken = mark.map_or(0.0, |_| theme::ICON + theme::SMALL_GAP);
        let galley = widgets::truncated(
            ui,
            &row.title,
            theme::semibold(theme::BODY),
            t.text,
            right - left - taken,
        );
        let width = galley.size().x;
        let cut = galley.elided;
        ui.painter()
            .galley(Pos2::new(left, cy - galley.size().y / 2.0), galley, t.text);
        if let Some((icon, colour)) = mark {
            let at = Pos2::new(left + width + theme::SMALL_GAP + theme::ICON / 2.0, cy);
            icon.paint(
                ui,
                Rect::from_center_size(at, Vec2::splat(theme::ICON)),
                colour,
            );
        }
        cut
    }

    fn details(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let body = theme::regular(theme::BODY);
        let Some(lr) = row.last_read.as_ref().filter(|lr| lr.active()) else {
            let mut line = Line::of(ui, left, right, cy);
            line.put(format!("{} ", row.repo), body.clone(), t.muted);
            line.link(format!("#{} \u{2197}", row.number), &row.url, &row.key);
            if let Some(by) = row.by() {
                let tip = (!row.author.is_empty()).then_some(row.author.as_str());
                line.dot_hover(by, body.clone(), t.muted, tip);
            }
            if let Some(age) = row.age(self.now) {
                let colour = if row.old { t.amber } else { t.muted };
                line.dot_put(age, body, colour);
            }
            if let Some(badge) = Self::blocker(row) {
                line.pill(badge, Tone::Red, &row.key);
            }
            return;
        };

        let measure = |text: &str| -> f32 {
            ui.painter()
                .layout_no_wrap(text.to_string(), body.clone(), Color32::TRANSPARENT)
                .size()
                .x
        };
        let repo_words = format!("{} ", row.repo);
        let link_words = format!("#{} \u{2197}", row.number);
        let row_room = (right - left).max(0.0);
        let link_w = measure(&link_words);
        let dot_w = measure(" · ");
        let long_w = measure(&lr.long());
        let short_w = measure(&lr.short());
        let blocker = Self::blocker(row);
        let blocker_w = blocker.map_or(0.0, |b| theme::SMALL_GAP + parts::pill_width(ui.ctx(), b));
        let repo_cap = (row_room - link_w - dot_w - short_w).max(0.0);
        let repo_w = measure(&repo_words).min(repo_cap);
        let fit = fit_review_row(&ReviewRowWidths {
            room: row_room,
            dot: dot_w,
            base: repo_w + link_w,
            author: row.by().map(measure),
            own_age: row.age(self.now).as_deref().map(measure),
            long_age: long_w,
            short_age: short_w,
            blocker: blocker_w,
        });

        let mut line = Line::of(ui, left, right, cy);
        line.put_repo(&row.repo, body.clone(), t.muted, repo_cap);
        line.link(link_words, &row.url, &row.key);
        if fit.show_author {
            if let Some(by) = row.by() {
                let tip = (!row.author.is_empty()).then_some(row.author.as_str());
                line.dot_hover(by, body.clone(), t.muted, tip);
            }
        }
        if fit.show_own_age {
            if let Some(age) = row.age(self.now) {
                let colour = if row.old { t.amber } else { t.muted };
                line.dot_put(age, body.clone(), colour);
            }
        }
        let age_words = lr.text(fit.form);
        let rect = line.dot_put_rect(&age_words, body, t.muted);
        if let Some(badge) = blocker {
            line.pill(badge, Tone::Red, &row.key);
        }
        lr.paint_hover(
            ui,
            &crate::lastread::HoverTarget {
                rect,
                words: &age_words,
                repo: &row.repo,
                kind: "review-last-read",
                key: &row.key,
            },
        );
    }
}

struct Line<'a> {
    ui: &'a mut Ui,
    x: f32,
    right: f32,
    cy: f32,
    dot: Arc<Galley>,
}

impl<'a> Line<'a> {
    fn of(ui: &'a mut Ui, x: f32, right: f32, cy: f32) -> Self {
        let faint = theme::tokens(ui.ctx()).faint;
        let dot =
            ui.painter()
                .layout_no_wrap(" · ".to_string(), theme::regular(theme::BODY), faint);
        Line {
            ui,
            x,
            right: right.max(x),
            cy,
            dot,
        }
    }

    fn put(&mut self, words: impl Into<String>, font: FontId, colour: Color32) {
        let room = (self.right - self.x).max(0.0);
        if room <= 0.0 {
            return;
        }
        let words = words.into();
        let galley = self
            .ui
            .painter()
            .layout_no_wrap(words.clone(), font.clone(), colour);
        let galley = if galley.size().x > room {
            widgets::truncated(self.ui, words, font, colour, room)
        } else {
            galley
        };
        self.set(galley, colour);
    }

    fn put_repo(&mut self, repo: &str, font: FontId, colour: Color32, cap: f32) {
        let cap = cap.min((self.right - self.x).max(0.0));
        let with_space = format!("{repo} ");
        let full = self
            .ui
            .painter()
            .layout_no_wrap(with_space.clone(), font.clone(), colour);
        if full.size().x <= cap + theme::KIT_STROKE {
            self.set(full, colour);
            return;
        }
        let raw_w = self
            .ui
            .painter()
            .layout_no_wrap(repo.to_string(), font.clone(), colour)
            .size()
            .x;
        let space_w = (full.size().x - raw_w).max(0.0);
        let word_cap = (cap - space_w).max(0.0);
        if word_cap <= 0.0 {
            return;
        }
        let galley = widgets::truncated(self.ui, repo, font, colour, word_cap);
        if galley.size().x + space_w <= cap + theme::KIT_STROKE {
            self.set(galley, colour);
            self.x += space_w;
        }
    }

    fn dot_put(&mut self, words: impl Into<String>, font: FontId, colour: Color32) {
        let galley = self.ui.painter().layout_no_wrap(words.into(), font, colour);
        if self.x + self.dot.size().x + galley.size().x > self.right {
            return;
        }
        self.dot();
        self.set(galley, colour);
    }

    fn dot_put_rect(&mut self, words: &str, font: FontId, colour: Color32) -> Rect {
        let dot_w = self.dot.size().x;
        let room = (self.right - self.x - dot_w).max(0.0);
        if self.x + dot_w <= self.right {
            self.dot();
        }
        let galley = widgets::truncated(self.ui, words, font, colour, room);
        let size = galley.size();
        let mut rect = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        rect.max.x = rect.max.x.min(self.right);
        self.set(galley, colour);
        rect
    }

    fn dot(&mut self) {
        if self.x + self.dot.size().x > self.right {
            self.x = self.right;
            return;
        }
        let faint = theme::tokens(self.ui.ctx()).faint;
        self.set(Arc::clone(&self.dot), faint);
    }

    fn set(&mut self, galley: Arc<Galley>, colour: Color32) {
        let at = Pos2::new(self.x, self.cy - galley.size().y / 2.0);
        self.x += galley.size().x;
        self.ui.painter().galley(at, galley, colour);
    }

    fn dot_hover(
        &mut self,
        words: impl Into<String>,
        font: FontId,
        colour: Color32,
        tip: Option<&str>,
    ) {
        let galley = self.ui.painter().layout_no_wrap(words.into(), font, colour);
        if self.x + self.dot.size().x + galley.size().x > self.right {
            return;
        }
        self.dot();
        let from = self.x;
        self.set(galley, colour);
        if let Some(tip) = tip {
            let size = Vec2::new(self.x - from, theme::ROW);
            let rect = Rect::from_min_size(Pos2::new(from, self.cy - size.y / 2.0), size);
            let id = self.ui.next_auto_id();
            self.ui.skip_ahead_auto_ids(1);
            self.ui
                .interact(rect, id, Sense::hover())
                .on_hover_text(tip);
        }
    }

    fn link(&mut self, words: String, url: &str, key: &str) {
        let room = (self.right - self.x).max(0.0);
        if room <= 0.0 {
            return;
        }
        let t = theme::tokens(self.ui.ctx());
        let galley = self
            .ui
            .painter()
            .layout_no_wrap(words, theme::regular(theme::BODY), t.blue);
        let size = Vec2::new(galley.size().x.min(room), galley.size().y);
        let at = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        self.x += size.x;
        let mut child = self
            .ui
            .new_child(UiBuilder::new().max_rect(at).id_salt(("review-link", key)));
        child.set_clip_rect(at.intersect(self.ui.clip_rect()));
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        if url.is_empty() {
            child.label(egui::RichText::new(galley.text()).color(t.blue));
        } else {
            controls::web_link(&mut child, galley.text(), url);
        }
    }

    fn pill(&mut self, words: &str, tone: Tone, key: &str) {
        let start = self.x + theme::SMALL_GAP;
        if start >= self.right {
            return;
        }
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(
            Pos2::new(start, self.cy - half),
            Pos2::new(self.right, self.cy + half),
        );
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("review-blocker", key)),
        );
        child.set_clip_rect(strip.intersect(self.ui.clip_rect()));
        parts::pill(&mut child, words, tone, false);
        self.x = child.min_rect().right();
    }
}
