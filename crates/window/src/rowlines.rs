use crate::myprs::Card;
use crate::rowroom::RowRoom;
use eframe::egui::{self, Color32, Galley, Pos2, Rect, Ui};
use prw_ui::controls;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;
use std::sync::Arc;

const BETWEEN: &str = " · ";

pub struct RowStand<'a> {
    pub words: &'a str,
    pub colour: Color32,
    pub spins: bool,
}

impl RowStand<'_> {
    fn full(&self, ui: &Ui) -> Arc<Galley> {
        ui.painter().layout_no_wrap(
            self.words.to_string(),
            theme::semibold(theme::BODY),
            self.colour,
        )
    }

    fn spin_width(&self) -> f32 {
        if self.spins {
            theme::SPINNER_SMALL + theme::SMALL_GAP
        } else {
            0.0
        }
    }

    fn spin(&self, ui: &Ui, left: f32, cy: f32) {
        let centre = Pos2::new(left + theme::SPINNER_SMALL / 2.0, cy);
        let rect = Rect::from_center_size(centre, egui::Vec2::splat(theme::SPINNER_SMALL));
        Spin::paint(ui, rect, self.colour);
    }
}

pub struct RowDrawn {
    pub link_hovered: bool,
    pub title_cut: bool,
    pub stand_rect: Option<Rect>,
}

pub struct RowLines<'a> {
    pub card: &'a Card,
    pub stand: RowStand<'a>,
    pub left: f32,
    pub right: f32,
    pub cy: f32,
    pub in_group: bool,
}

impl RowLines<'_> {
    pub fn number_width(ui: &Ui, card: &Card) -> f32 {
        Self::link_galley(ui, card).size().x
    }

    pub fn wide(&self, ui: &mut Ui, num_w: f32) -> RowDrawn {
        let t = theme::tokens(ui.ctx());
        let link_hovered = self.number(ui, self.left, self.cy).0;
        let text_left = self.left + num_w + theme::SMALL_GAP;
        let calls_full = self.calls(ui);
        let state_full = self.stand.full(ui);
        let split = RowRoom {
            left: text_left,
            right: self.right,
            calls: calls_full.as_ref().map_or(0.0, |full| full.size().x),
            state: state_full.size().x,
            spin: self.stand.spin_width(),
        }
        .split();

        if let Some(full) = calls_full.filter(|_| split.calls.span() > 0.0) {
            let galley = Self::cut_to(ui, full, t.amber, split.calls.span());
            let x = split.calls.max - galley.size().x;
            Self::paint(ui, galley, x, self.cy, t.amber);
        }

        let stand_rect = if split.state.span() > 0.0 {
            let galley = Self::cut_to(ui, state_full, self.stand.colour, split.state.span());
            let size = galley.size();
            let x = split.state.max - size.x;
            Self::paint(ui, galley, x, self.cy, self.stand.colour);
            if self.stand.spins {
                self.stand.spin(ui, x - self.stand.spin_width(), self.cy);
            }
            Some(Rect::from_min_size(
                Pos2::new(x, self.cy - size.y / 2.0),
                size,
            ))
        } else {
            None
        };

        let room = split.title.span();
        let half = theme::ROW / 2.0;
        let title_cut = if room > 0.0 {
            let cut = self.title(ui, text_left, self.cy - half, room);
            self.meta(ui, text_left, self.cy + half, room);
            cut
        } else {
            true
        };
        RowDrawn {
            link_hovered,
            title_cut,
            stand_rect,
        }
    }

    pub fn narrow(&self, ui: &mut Ui) -> RowDrawn {
        let t = theme::tokens(ui.ctx());
        let half = theme::ROW / 2.0;
        let room = (self.right - self.left).max(0.0);
        let title_cut = self.title(ui, self.left, self.cy - half, room);

        let mut run = Run {
            start: self.left,
            x: self.left,
            right: self.right,
            cy: self.cy + half,
        };
        if let Some(full) = self.calls(ui) {
            run.put(ui, full, t.amber);
        }
        let stand_rect = if (!self.stand.words.is_empty() || self.stand.spins)
            && run.part(ui, self.stand.spin_width())
        {
            if self.stand.spins {
                self.stand.spin(ui, run.x, run.cy);
                run.x += self.stand.spin_width();
            }
            Some(run.put(ui, self.stand.full(ui), self.stand.colour))
        } else {
            None
        };
        let mut link_hovered = false;
        if run.fits(ui, Self::number_width(ui, self.card)) && run.part(ui, 0.0) {
            let (hovered, end) = self.number(ui, run.x, run.cy);
            link_hovered = hovered;
            run.x = end;
        }
        if run.part(ui, 0.0) {
            self.meta(ui, run.x, run.cy, run.room());
        }
        RowDrawn {
            link_hovered,
            title_cut,
            stand_rect,
        }
    }

    fn calls(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let t = theme::tokens(ui.ctx());
        self.card.calls_words().map(|calls| {
            ui.painter()
                .layout_no_wrap(calls, theme::semibold(theme::BODY), t.amber)
        })
    }

    fn cut_to(ui: &Ui, full: Arc<Galley>, colour: Color32, room: f32) -> Arc<Galley> {
        if full.size().x <= room + theme::KIT_STROKE {
            return full;
        }
        let font = theme::semibold(theme::BODY);
        widgets::truncated(ui, full.text(), font, colour, room)
    }

    fn paint(ui: &Ui, galley: Arc<Galley>, x: f32, cy: f32, colour: Color32) {
        ui.painter()
            .galley(Pos2::new(x, cy - galley.size().y / 2.0), galley, colour);
    }

    fn link_galley(ui: &Ui, card: &Card) -> Arc<Galley> {
        let t = theme::tokens(ui.ctx());
        ui.painter()
            .layout_no_wrap(card.link_words(), theme::regular(theme::BODY), t.blue)
    }

    fn number(&self, ui: &mut Ui, left: f32, cy: f32) -> (bool, f32) {
        let t = theme::tokens(ui.ctx());
        let galley = Self::link_galley(ui, self.card);
        let rect = Rect::from_min_size(Pos2::new(left, cy - galley.size().y / 2.0), galley.size());
        if self.card.url.is_empty() {
            ui.painter().galley(rect.min, galley, t.blue);
            return (false, rect.right());
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .id_salt(("pr-link", &self.card.key)),
        );
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        controls::web_link(&mut child, galley.text(), &self.card.url);
        (child.ui_contains_pointer(), rect.right())
    }

    fn title(&self, ui: &Ui, left: f32, cy: f32, room: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::BODY);
        let title = widgets::truncated(ui, &self.card.title, font, t.text, room);
        let cut = title.elided;
        Self::paint(ui, title, left, cy, t.text);
        cut
    }

    fn meta(&self, ui: &Ui, left: f32, cy: f32, room: f32) {
        let t = theme::tokens(ui.ctx());
        let words = widgets::truncated(
            ui,
            self.card.second_line(self.in_group),
            theme::regular(theme::BODY),
            t.muted,
            room,
        );
        Self::paint(ui, words, left, cy, t.muted);
    }
}

struct Run {
    start: f32,
    x: f32,
    right: f32,
    cy: f32,
}

impl Run {
    fn room(&self) -> f32 {
        (self.right - self.x).max(0.0)
    }

    fn between(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let t = theme::tokens(ui.ctx());
        (self.x > self.start).then(|| {
            ui.painter()
                .layout_no_wrap(BETWEEN.to_string(), theme::regular(theme::BODY), t.muted)
        })
    }

    fn fits(&self, ui: &Ui, width: f32) -> bool {
        let lead = self.between(ui).map_or(0.0, |dot| dot.size().x);
        lead + width <= self.room()
    }

    fn part(&mut self, ui: &Ui, ahead: f32) -> bool {
        if !self.fits(ui, ahead + theme::BODY) {
            return false;
        }
        if let Some(dot) = self.between(ui) {
            let t = theme::tokens(ui.ctx());
            let width = dot.size().x;
            RowLines::paint(ui, dot, self.x, self.cy, t.muted);
            self.x += width;
        }
        true
    }

    fn put(&mut self, ui: &Ui, full: Arc<Galley>, colour: Color32) -> Rect {
        let galley = RowLines::cut_to(ui, full, colour, self.room());
        let size = galley.size();
        let rect = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        RowLines::paint(ui, galley, self.x, self.cy, colour);
        self.x += size.x;
        rect
    }
}
