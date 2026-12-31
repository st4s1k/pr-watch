use crate::collision;
use crate::icons::Icon;
use crate::tabs::TabMark;
use crate::theme::{self, Palette, PickedRow, Tone};
use crate::widgets;
use egui::{Color32, Id, LayerId, Pos2, Rect, Response, Role, Sense, Ui, Vec2};

#[derive(Clone, Copy)]
pub struct StripeColours {
    pub ink: Color32,
    pub picked_ink: Color32,
    pub hover_fill: Color32,
    pub picked_fill: Color32,
    pub picked_bar: bool,
}

impl StripeColours {
    pub fn plain(t: &Palette) -> Self {
        StripeColours {
            ink: t.rail_ink,
            picked_ink: t.text,
            hover_fill: t.hover,
            picked_fill: t.picked,
            picked_bar: t.shapes.picked_row == PickedRow::Bar,
        }
    }

    pub fn violet(t: &Palette) -> Self {
        let dark = theme::is_dark(t);
        let ink = t.muted.lerp_to_gamma(t.violet, 0.45);
        StripeColours {
            ink,
            picked_ink: t.violet,
            hover_fill: Self::violet_fill(t, ink, if dark { 14 } else { 12 }),
            picked_fill: Self::violet_fill(t, t.violet, if dark { 24 } else { 20 }),
            picked_bar: false,
        }
    }

    fn violet_fill(t: &Palette, ink: Color32, target_pct: u8) -> Color32 {
        for pct in (1..=target_pct).rev() {
            let fill = t.violet.gamma_multiply(f32::from(pct) / 100.0);
            if theme::contrast(ink, theme::over(fill, t.side)) >= 4.5 {
                return fill;
            }
        }
        Color32::TRANSPARENT
    }
}

pub struct StripeButton<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub label: Option<&'a str>,
    pub width: f32,
    pub badge: Option<(String, Tone)>,
    pub mark: TabMark,
    pub colours: StripeColours,
}

impl StripeButton<'_> {
    pub fn badge_rect(ui: &Ui, icon_box: Rect, text: &str) -> Rect {
        let width = widgets::badge_width(ui, text);
        Rect::from_min_size(
            icon_box.right_top() + egui::vec2(theme::BADGE_INSET_X, theme::BADGE_INSET_Y),
            Vec2::new(width, theme::BADGE_SIDE),
        )
    }

    pub fn label_left(icon_box: Rect) -> f32 {
        icon_box.right() + theme::STRIPE_LABEL_LEFT
    }

    pub fn labelled_width(ui: &Ui, text: &str) -> f32 {
        let t = theme::tokens(ui.ctx());
        let text_width = ui
            .painter()
            .layout_no_wrap(text.to_owned(), theme::regular(theme::BODY), t.text)
            .size()
            .x
            .ceil();
        theme::TOOL_BUTTON + theme::STRIPE_LABEL_LEFT + text_width + theme::STRIPE_LABEL_RIGHT
    }

    pub fn show(self, ui: &mut Ui, picked: bool, sense: Sense) -> Response {
        let t = theme::tokens(ui.ctx());
        let active = theme::window_focused(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(self.width, theme::TOOL_BUTTON), sense);
        response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, picked, self.name));
        let hovered = response.hovered() || theme::forced_hover(ui.ctx());
        if picked && self.colours.picked_bar {
            ui.painter()
                .add(widgets::picked_shape_in(ui, rect, theme::NO_GAP));
        } else if picked || hovered {
            let fill = if picked {
                if active {
                    self.colours.picked_fill
                } else {
                    t.inactive_picked()
                }
            } else {
                self.colours.hover_fill
            };
            ui.painter().rect_filled(rect, theme::corner(), fill);
        }
        let icon_box = Rect::from_min_size(rect.min, Vec2::splat(theme::TOOL_BUTTON));
        let ink = if picked {
            if active {
                self.colours.picked_ink
            } else {
                t.text
            }
        } else {
            self.colours.ink
        };
        self.icon.paint(
            ui,
            Rect::from_center_size(icon_box.center(), Vec2::splat(theme::TOOL_ICON)),
            ink,
        );
        let dot_colour = match self.mark {
            TabMark::Waits => Some(theme::tokens(ui.ctx()).amber),
            TabMark::Unread => Some(theme::tokens(ui.ctx()).blue),
            TabMark::None | TabMark::Working | TabMark::Stopped | TabMark::Ended => None,
        };
        if let Some(colour) = dot_colour {
            let center = Pos2::new(icon_box.right() - 6.0, icon_box.top() + 6.0);
            if picked || hovered {
                widgets::raw_dot(ui, center, colour);
            } else {
                widgets::dot(ui, center, colour);
            }
        }
        if let Some((text, tone)) = self.badge {
            let badge_rect = Self::badge_rect(ui, icon_box, &text);
            let badge_layer = LayerId::new(ui.layer_id().order, Id::unique(collision::BADGE_LAYER));
            let painter = ui
                .ctx()
                .layer_painter(badge_layer)
                .with_clip_rect(ui.clip_rect());
            widgets::badge_on(&painter, ui.ctx(), badge_rect, &text, tone);
        }
        if let Some(text) = self.label {
            let galley =
                ui.painter()
                    .layout_no_wrap(text.to_owned(), theme::regular(theme::BODY), ink);
            let pos = Pos2::new(
                Self::label_left(icon_box),
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(pos, galley, ink);
        }
        if self.label == Some(self.name) {
            response
        } else {
            widgets::tooltip(response, self.name)
        }
    }
}
