use eframe::egui::{
    Color32, Galley, Pos2, Rect, RichText, Sense, TextWrapMode, Ui, UiBuilder, Vec2,
};
use prw_ui::controls;
use prw_ui::parts;
use prw_ui::theme;
use prw_ui::widgets;
use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct RowSpot {
    pub left: f32,
    pub cy: f32,
}

impl RowSpot {
    fn rect(self, size: Vec2) -> Rect {
        Rect::from_min_size(Pos2::new(self.left, self.cy - size.y / 2.0), size)
    }

    pub fn words(self, ui: &Ui, galley: Arc<Galley>, full: &str, salt: impl Hash + Debug) -> Rect {
        let rect = self.rect(galley.size());
        let cut = galley.elided;
        ui.painter()
            .galley(rect.min, galley, ui.visuals().text_color());
        if cut {
            let hover = ui.interact(
                rect,
                ui.scope_id().with(("cut-words", salt)),
                Sense::hover(),
            );
            widgets::tooltip(hover, full);
        }
        rect
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmptyLink {
    #[default]
    MutedPlain,
    BlueArrow,
}

pub struct RowLink<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub empty: EmptyLink,
}

impl<'a> RowLink<'a> {
    pub fn new(name: &'a str, url: &'a str) -> Self {
        Self {
            name,
            url,
            empty: EmptyLink::MutedPlain,
        }
    }

    pub fn blue(name: &'a str, url: &'a str) -> Self {
        Self {
            name,
            url,
            empty: EmptyLink::BlueArrow,
        }
    }

    pub fn words(&self) -> String {
        let arrow = !self.url.is_empty() || self.empty == EmptyLink::BlueArrow;
        widgets::link_words(self.name, arrow)
    }

    fn ink(&self, ui: &Ui) -> Color32 {
        let t = theme::tokens(ui.ctx());
        if !self.url.is_empty() || self.empty == EmptyLink::BlueArrow {
            t.blue
        } else {
            t.muted
        }
    }

    pub fn width(&self, ui: &Ui) -> f32 {
        parts::text_width(ui.ctx(), &self.words(), theme::regular(theme::BODY))
    }

    pub fn show(&self, ui: &mut Ui, spot: RowSpot, salt: impl Hash + Debug) -> Rect {
        self.show_within(ui, spot, f32::INFINITY, salt)
    }

    pub fn show_within(
        &self,
        ui: &mut Ui,
        spot: RowSpot,
        max_width: f32,
        salt: impl Hash + Debug,
    ) -> Rect {
        Self::paint_words(
            ui,
            self.words(),
            self.url,
            self.ink(ui),
            spot,
            max_width,
            salt,
        )
    }

    pub fn show_words(
        ui: &mut Ui,
        words: String,
        url: &str,
        spot: RowSpot,
        salt: impl Hash + Debug,
    ) -> Rect {
        Self::show_words_within(ui, words, url, spot, f32::INFINITY, salt)
    }

    pub fn show_words_within(
        ui: &mut Ui,
        words: String,
        url: &str,
        spot: RowSpot,
        max_width: f32,
        salt: impl Hash + Debug,
    ) -> Rect {
        let ink = theme::tokens(ui.ctx()).blue;
        Self::paint_words(ui, words, url, ink, spot, max_width, salt)
    }

    fn paint_words(
        ui: &mut Ui,
        words: String,
        url: &str,
        ink: Color32,
        spot: RowSpot,
        max_width: f32,
        salt: impl Hash + Debug,
    ) -> Rect {
        let font = theme::regular(theme::BODY);
        let full = ui.painter().layout_no_wrap(words, font.clone(), ink);
        let avail = max_width.max(0.0);
        let cut = full.size().x > avail;
        let width = full.size().x.min(avail);
        let rect = spot.rect(Vec2::new(width, full.size().y));
        if url.is_empty() {
            if cut {
                let galley = widgets::truncated(ui, full.text(), font, ink, width);
                let painter = ui.painter_at(rect.intersect(ui.clip_rect()));
                painter.galley(rect.min, galley, ink);
            } else {
                ui.painter()
                    .galley(rect.min, full, ui.visuals().text_color());
            }
            return rect;
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("row-link", salt)));
        if cut {
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
        }
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        controls::web_link(&mut child, full.text(), url);
        rect
    }

    pub fn show_inline(&self, ui: &mut Ui) {
        let words = self.words();
        if self.url.is_empty() {
            ui.label(RichText::new(words).color(self.ink(ui)));
        } else {
            controls::web_link(ui, &words, self.url);
        }
    }
}
