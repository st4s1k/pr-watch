use eframe::egui::{
    self, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Sense, TextWrapMode, Ui, UiBuilder,
    Vec2,
};
use prw_ui::theme::{self, Tone};
use prw_ui::{controls, parts, widgets};
use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

pub struct Line<'a> {
    ui: &'a mut Ui,
    x: f32,
    right: f32,
    cy: f32,
    dot: Arc<Galley>,
}

impl<'a> Line<'a> {
    pub fn of(ui: &'a mut Ui, x: f32, right: f32, cy: f32) -> Self {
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

    pub fn put_repo(&mut self, repo: &str, font: FontId, colour: Color32, cap: f32) -> bool {
        let cap = cap.min((self.right - self.x).max(0.0));
        let with_space = format!("{repo} ");
        let full = self
            .ui
            .painter()
            .layout_no_wrap(with_space.clone(), font.clone(), colour);
        if full.size().x <= cap + theme::KIT_STROKE {
            self.set(full, colour);
            return false;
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
            return true;
        }
        let galley = widgets::truncated(self.ui, repo, font, colour, word_cap);
        if galley.size().x + space_w <= cap + theme::KIT_STROKE {
            self.set(galley, colour);
            self.x += space_w;
        }
        true
    }

    pub fn dot_put(&mut self, words: impl Into<String>, font: FontId, colour: Color32) -> bool {
        let galley = self.ui.painter().layout_no_wrap(words.into(), font, colour);
        if self.x + self.dot.size().x + galley.size().x > self.right {
            return false;
        }
        self.dot();
        self.set(galley, colour);
        true
    }

    pub fn dot_put_rect(&mut self, words: &str, font: FontId, colour: Color32) -> Rect {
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

    pub fn dot_hover(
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
            let response = self.ui.interact(rect, id, Sense::hover());
            widgets::tooltip(response, tip);
        }
    }

    pub fn link(&mut self, words: String, url: &str, salt: impl Hash + Debug) {
        let room = (self.right - self.x).max(0.0);
        if room <= 0.0 {
            return;
        }
        let t = theme::tokens(self.ui.ctx());
        let ink = if url.is_empty() { t.muted } else { t.blue };
        let galley = self
            .ui
            .painter()
            .layout_no_wrap(words, theme::regular(theme::BODY), ink);
        let size = Vec2::new(galley.size().x.min(room), galley.size().y);
        let at = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        self.x += size.x;
        let mut child = self
            .ui
            .new_child(UiBuilder::new().max_rect(at).id_salt(salt));
        child.set_clip_rect(at.intersect(self.ui.clip_rect()));
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        if url.is_empty() {
            child.label(egui::RichText::new(galley.text()).color(ink));
        } else {
            controls::web_link(&mut child, galley.text(), url);
        }
    }

    pub fn pill(&mut self, words: &str, tone: Tone, key: &str) {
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
