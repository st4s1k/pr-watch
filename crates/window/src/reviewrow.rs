use crate::reviews::{Checks, ReviewRow, Said};
use crate::rowactions::detail_button;
use eframe::egui::{
    self, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role, Sense, Stroke,
    TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::{controls, parts, theme, widgets};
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

    pub fn show(&self, ui: &mut Ui) -> ReviewRowDrawn {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let high = theme::ROW * LINES;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, self.picked, row.label()));
        if self.picked {
            ui.painter().rect_filled(rect, 0.0, t.selected);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let first = rect.top() + theme::ROW / 2.0;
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
        let words_cut = self.details(ui, left, right, second);
        let cut: Vec<&str> = [(title_cut, &row.title), (words_cut, &row.words)]
            .into_iter()
            .filter_map(|(cut, text)| cut.then_some(text.as_str()))
            .collect();
        let response = if cut.is_empty() {
            response
        } else {
            response.on_hover_ui(|ui| cut.iter().for_each(|text| _ = ui.label(*text)))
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

    fn details(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let mut line = Line::of(ui, left, right, cy);
        line.put(&row.repo, theme::regular(theme::BODY), t.muted);
        line.dot();
        line.link(format!("#{} ↗", row.number), &row.url, &row.key);
        if let Some(size) = row.size() {
            line.dot_put(size, theme::regular(theme::BODY), t.muted);
        }
        if let Some(by) = row.by() {
            let tip = (!row.author.is_empty()).then_some(row.author.as_str());
            line.dot_hover(
                format!("by {by}"),
                theme::regular(theme::BODY),
                t.muted,
                tip,
            );
        }
        if let Some(age) = row.age(self.now) {
            let colour = if row.old { t.amber } else { t.muted };
            line.dot_put(age, theme::regular(theme::BODY), colour);
        }
        if row.words.is_empty() {
            return false;
        }
        line.dot();
        let colour = row.words_tone().colour(t);
        line.fit(&row.words, theme::semibold(theme::BODY), colour)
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

    fn dot_put(&mut self, words: impl Into<String>, font: FontId, colour: Color32) {
        let galley = self.ui.painter().layout_no_wrap(words.into(), font, colour);
        if self.x + self.dot.size().x + galley.size().x > self.right {
            return;
        }
        self.dot();
        self.set(galley, colour);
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

    fn fit(&mut self, words: &str, font: FontId, colour: Color32) -> bool {
        let room = (self.right - self.x).max(0.0);
        if room <= 0.0 {
            return !words.is_empty();
        }
        let galley = widgets::truncated(self.ui, words, font, colour, room);
        let cut = galley.elided;
        let at = Pos2::new(self.x, self.cy - galley.size().y / 2.0);
        self.ui.painter().galley(at, galley, colour);
        cut
    }
}
