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
        let (response, icon) = if self.words {
            Self::worded(ui)
        } else {
            Self::bare(ui)
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name));
        if self.unread {
            let t = theme::tokens(ui.ctx());
            ui.painter().circle_filled(
                Pos2::new(icon.right(), icon.top()),
                theme::UNREAD_DOT,
                t.blue,
            );
        }
        response.on_hover_text(name)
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
        let at = response.rect.left_top() + ui.spacing().button_padding;
        let icon = Rect::from_min_size(at, Vec2::splat(theme::ICON));
        (response, icon)
    }
}
