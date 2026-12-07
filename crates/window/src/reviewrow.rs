use crate::inplace::InPlace;
use crate::pending::{Listed, Pending};
use crate::reviews::{CardPress, Checks, ReviewRow};
use crate::rowactions::RowAction;
use eframe::egui::{
    self, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role, Sense, Stroke,
    TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::{controls, widgets};
use std::sync::Arc;

const LINES: f32 = 2.0;

pub struct Painted {
    pub response: Response,
    pub back: bool,
    pub stages: bool,
}

pub struct ReviewRowView<'a> {
    pub row: &'a ReviewRow,
    pub now: i64,
    pub caret: Option<bool>,
    pub joined: bool,
    pub pending: &'a Pending,
}

impl ReviewRowView<'_> {
    pub fn text_left() -> f32 {
        theme::PAD + theme::CARET + theme::CARET + theme::SMALL_GAP
    }

    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let high = theme::ROW * LINES;
        let sense = match self.caret {
            Some(_) => Sense::click(),
            None => Sense::hover(),
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), sense);
        response.widget_info(|| match self.caret {
            Some(open) => WidgetInfo::selected(Role::Button, true, open, row.label()),
            None => WidgetInfo::labeled(Role::Label, true, row.label()),
        });
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        if !self.joined {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom(),
                Stroke::new(theme::KIT_STROKE, t.hair),
            );
        }
        let first = rect.top() + theme::ROW / 2.0;
        let second = first + theme::ROW;
        let mark_at = rect.left() + theme::PAD + theme::CARET + theme::CARET / 2.0;
        if let Some(open) = self.caret {
            let caret_at = rect.left() + theme::PAD + theme::CARET / 2.0;
            widgets::caret(ui, Pos2::new(caret_at, first), open);
        }
        widgets::mark(ui, Pos2::new(mark_at, first), row.mark.mark());
        let left = rect.left() + Self::text_left();
        let right = rect.right() - theme::PAD;
        let (back, title_right) = self.back_strip(ui, left, right, first);
        let (stages, details_right) = self.stages_strip(ui, left, right, second);
        let title_cut = self.title(ui, left, title_right, first);
        let words_cut = self.details(ui, left, details_right, second);
        let cut: Vec<&str> = [(title_cut, &row.title), (words_cut, &row.words)]
            .into_iter()
            .filter_map(|(cut, text)| cut.then_some(text.as_str()))
            .collect();
        let response = if cut.is_empty() {
            response
        } else {
            response.on_hover_ui(|ui| cut.iter().for_each(|text| _ = ui.label(*text)))
        };
        Painted {
            response,
            back,
            stages,
        }
    }

    fn back_strip(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (bool, f32) {
        let (Some(CardPress { words, tip, .. }), Some(press)) =
            (&self.row.back, self.row.back_press())
        else {
            return (false, right);
        };
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(Pos2::new(left, cy - half), Pos2::new(right, cy + half));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("review-back", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let place = InPlace::listed(self.pending, &press, Listed::Reviews);
        place.reason(&mut child);
        let back = !place.draw(&mut child)
            && widgets::link(&mut child, words, false)
                .on_hover_text(tip)
                .clicked();
        (back, child.min_rect().left() - theme::WIDE_GAP)
    }

    fn stages_strip(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (bool, f32) {
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(Pos2::new(left, cy - half), Pos2::new(right, cy + half));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("review-stages", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let stages = widgets::tooltip(
            RowAction::chip(&mut child, "Stages"),
            "The states this PR went through and is in",
        )
        .clicked();
        (stages, child.min_rect().left() - theme::WIDE_GAP)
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
        let mut line = Line::of(ui, left, cy);
        line.put(&row.repo, theme::regular(theme::BODY), t.muted);
        line.dot();
        line.link(format!("#{} ↗", row.number), &row.url, &row.key);
        if let Some(size) = row.size() {
            line.dot();
            line.put(size, theme::regular(theme::BODY), t.muted);
        }
        if let Some(by) = row.by() {
            line.dot();
            let tip = (!row.author.is_empty()).then_some(row.author.as_str());
            line.hover(
                format!("by {by}"),
                theme::regular(theme::BODY),
                t.muted,
                tip,
            );
        }
        if let Some(age) = row.age(self.now) {
            line.dot();
            let colour = if row.old { t.amber } else { t.muted };
            line.put(age, theme::regular(theme::BODY), colour);
        }
        if row.words.is_empty() {
            return false;
        }
        line.dot();
        let colour = row.words_tone().colour(t);
        line.fit(&row.words, theme::semibold(theme::BODY), colour, right)
    }
}

struct Line<'a> {
    ui: &'a mut Ui,
    x: f32,
    cy: f32,
    dot: Arc<Galley>,
}

impl<'a> Line<'a> {
    fn of(ui: &'a mut Ui, x: f32, cy: f32) -> Self {
        let faint = theme::tokens(ui.ctx()).faint;
        let dot =
            ui.painter()
                .layout_no_wrap(" · ".to_string(), theme::regular(theme::BODY), faint);
        Line { ui, x, cy, dot }
    }

    fn put(&mut self, words: impl Into<String>, font: FontId, colour: Color32) {
        let galley = self.ui.painter().layout_no_wrap(words.into(), font, colour);
        self.set(galley, colour);
    }

    fn dot(&mut self) {
        let faint = theme::tokens(self.ui.ctx()).faint;
        self.set(Arc::clone(&self.dot), faint);
    }

    fn set(&mut self, galley: Arc<Galley>, colour: Color32) {
        let at = Pos2::new(self.x, self.cy - galley.size().y / 2.0);
        self.x += galley.size().x;
        self.ui.painter().galley(at, galley, colour);
    }

    fn hover(
        &mut self,
        words: impl Into<String>,
        font: FontId,
        colour: Color32,
        tip: Option<&str>,
    ) {
        let from = self.x;
        self.put(words, font, colour);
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
        let t = theme::tokens(self.ui.ctx());
        let galley = self
            .ui
            .painter()
            .layout_no_wrap(words, theme::regular(theme::BODY), t.blue);
        let size = galley.size();
        let at = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        self.x += size.x;
        let mut child = self
            .ui
            .new_child(UiBuilder::new().max_rect(at).id_salt(("review-link", key)));
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        if url.is_empty() {
            child.label(egui::RichText::new(galley.text()).color(t.blue));
        } else {
            controls::web_link(&mut child, galley.text(), url);
        }
    }

    fn fit(&mut self, words: &str, font: FontId, colour: Color32, right: f32) -> bool {
        let room = (right - self.x).max(0.0);
        let galley = widgets::truncated(self.ui, words, font, colour, room);
        let cut = galley.elided;
        let at = Pos2::new(self.x, self.cy - galley.size().y / 2.0);
        self.ui.painter().galley(at, galley, colour);
        cut
    }
}
