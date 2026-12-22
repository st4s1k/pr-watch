use eframe::egui::{Galley, Pos2, Rect, Sense, TextWrapMode, Ui, UiBuilder};
use prw_ui::controls;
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
    fn rect(self, size: eframe::egui::Vec2) -> Rect {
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

pub struct RowLink<'a> {
    pub name: &'a str,
    pub url: &'a str,
}

impl RowLink<'_> {
    pub fn words(&self) -> String {
        if self.url.is_empty() {
            self.name.to_string()
        } else {
            format!("{} \u{2197}", self.name)
        }
    }

    fn galley(&self, ui: &Ui) -> Arc<Galley> {
        let t = theme::tokens(ui.ctx());
        let ink = if self.url.is_empty() { t.muted } else { t.blue };
        let font = theme::regular(theme::BODY);
        ui.painter().layout_no_wrap(self.words(), font, ink)
    }

    pub fn width(&self, ui: &Ui) -> f32 {
        self.galley(ui).size().x
    }

    pub fn show(&self, ui: &mut Ui, spot: RowSpot, salt: impl Hash + Debug) -> Rect {
        let galley = self.galley(ui);
        let rect = spot.rect(galley.size());
        if self.url.is_empty() {
            ui.painter()
                .galley(rect.min, galley, ui.visuals().text_color());
            return rect;
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("row-link", salt)));
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        controls::web_link(&mut child, galley.text(), self.url);
        rect
    }
}
