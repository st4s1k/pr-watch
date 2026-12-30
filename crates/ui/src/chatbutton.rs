use crate::controls::{self, Kind};
use crate::icons::Icon;
use crate::theme;
use egui::{Pos2, Rect, Response, Role, Ui, Vec2, WidgetInfo};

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
            Self::worded(ui, &name)
        } else {
            Self::bare(ui, &name)
        };
        if self.unread && ui.is_rect_visible(response.rect) {
            let t = theme::tokens(ui.ctx());
            let center = Pos2::new(anchor.right(), anchor.top());
            let dot_box = Rect::from_center_size(center, Vec2::splat(theme::UNREAD_DOT * 2.0));
            ui.ctx()
                .layer_painter(ui.layer_id())
                .with_clip_rect(ui.clip_rect().union(dot_box))
                .circle_filled(center, theme::UNREAD_DOT, t.blue);
        }
        response
    }

    fn bare(ui: &mut Ui, name: &str) -> (Response, Rect) {
        let response = crate::widgets::icon_button(ui, Icon::Comment, name, false);
        let icon = Rect::from_center_size(response.rect.center(), Vec2::splat(theme::ICON));
        (response, icon)
    }

    fn worded(ui: &mut Ui, name: &str) -> (Response, Rect) {
        let t = theme::tokens(ui.ctx());
        let face = controls::button_face(Icon::Comment.image(theme::ICON), "Chat", Kind::Plain, t);
        let response = ui.add(face);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
        let rect = response.rect;
        (crate::widgets::tooltip(response, name), rect)
    }
}
