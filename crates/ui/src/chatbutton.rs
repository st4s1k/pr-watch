use crate::controls::{self, Kind};
use crate::icons::Icon;
use crate::theme;
use egui::{Pos2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

pub struct ChatButton<'a> {
    pub about: &'a str,
    pub words: bool,
    pub unread: bool,
}

impl ChatButton<'_> {
    pub fn name(&self) -> String {
        if self.unread {
            format!("Chat about {}, new messages", self.about)
        } else {
            format!("Chat about {}", self.about)
        }
    }

    pub fn show(&self, ui: &mut Ui) -> Response {
        let name = self.name();
        let (response, anchor) = if self.words {
            Self::worded(ui)
        } else {
            Self::bare(ui)
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name));
        if self.unread && ui.is_rect_visible(response.rect) {
            let t = theme::tokens(ui.ctx());
            let center = Pos2::new(anchor.right(), anchor.top());
            let dot_box = Rect::from_center_size(center, Vec2::splat(theme::UNREAD_DOT * 2.0));
            ui.ctx()
                .layer_painter(ui.layer_id())
                .with_clip_rect(ui.clip_rect().union(dot_box))
                .circle_filled(center, theme::UNREAD_DOT, t.blue);
        }
        crate::widgets::tooltip(response, &name)
    }

    fn bare(ui: &mut Ui) -> (Response, Rect) {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(theme::ICON_BUTTON, Sense::click());
        if response.hovered() || theme::forced_hover(ui.ctx()) {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let icon = Rect::from_center_size(rect.center(), Vec2::splat(theme::ICON));
        Icon::Comment.paint(ui, icon, t.muted);
        (response, icon)
    }

    fn worded(ui: &mut Ui) -> (Response, Rect) {
        let t = theme::tokens(ui.ctx());
        let face = controls::button_face(Icon::Comment.image(theme::ICON), "Chat", Kind::Plain, t);
        let response = ui.add(face);
        let rect = response.rect;
        (response, rect)
    }
}
