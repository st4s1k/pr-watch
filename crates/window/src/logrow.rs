use eframe::egui::{
    CursorIcon, Frame, Margin, Pos2, Rect, Response, RichText, Role, Sense, Ui, Vec2, WidgetInfo,
};
use prw_core::clock;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use std::borrow::Cow;

const JUST_NOW: i64 = 10;

pub struct LogRow<'a> {
    pub icon: Icon,
    pub tone: Tone,
    pub what: Cow<'a, str>,
    pub when: String,
    pub at: &'a str,
    pub title: &'a str,
    pub link: bool,
}

impl LogRow<'_> {
    pub fn ago(secs: i64, now: i64) -> String {
        let age = now - secs;
        if age < JUST_NOW {
            "just now".into()
        } else {
            format!("{} ago", clock::span(age))
        }
    }

    pub fn when_ago(at: &str, now: i64) -> String {
        match clock::parse(at) {
            Some(secs) => format!("{} · {}", clock::when(secs, now), Self::ago(secs, now)),
            None => at.to_string(),
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let width = ui.available_width();
        let room = width - 2.0 * theme::PAD - theme::ICON_BOX - theme::SMALL_GAP;
        let what = ui.painter().layout(
            self.what.into_owned(),
            theme::semibold(theme::BODY),
            t.text,
            room,
        );
        let when = ui
            .painter()
            .layout(self.when, theme::regular(theme::SMALL), t.muted, room);
        let height = (what.size().y + when.size().y + 2.0 * theme::ROW_GAP).max(theme::ROW);
        let sense = if self.link {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let role = if self.link { Role::Link } else { Role::Label };
        response.widget_info(|| WidgetInfo::labeled(role, true, what.text()));
        if self.link && response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let top = rect.top() + theme::ROW_GAP;
        let icon = Rect::from_min_size(
            Pos2::new(rect.left() + theme::PAD, top),
            Vec2::splat(theme::ICON_BOX),
        );
        self.icon.paint(ui, icon, self.tone.colour(t));
        let left = icon.right() + theme::SMALL_GAP;
        let when_top = top + what.size().y;
        ui.painter().galley(Pos2::new(left, top), what, t.text);
        ui.painter()
            .galley(Pos2::new(left, when_top), when, t.muted);
        let response = Self::hover(response, self.title, self.at);
        if self.link {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }

    fn hover(response: Response, title: &str, at: &str) -> Response {
        let utc = (!at.is_empty()).then(|| format!("{at} (UTC)"));
        let lines: Vec<&str> = [
            Some(title).filter(|title| !title.is_empty()),
            utc.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect();
        if lines.is_empty() {
            response
        } else {
            response.on_hover_text(lines.join("\n"))
        }
    }
}

pub fn detail_box(ui: &mut Ui, text: &str) {
    let t = theme::tokens(ui.ctx());
    Frame::new()
        .fill(t.panel)
        .corner_radius(theme::corner())
        .inner_margin(Margin::same(theme::KIT_CARD_PAD))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(text)
                    .monospace()
                    .size(theme::CODE_SIZE)
                    .color(t.text),
            );
        });
}
