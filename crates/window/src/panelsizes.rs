use crate::slot::Slot;
use eframe::egui::{pos2, Rect};
use prw_ui::theme;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct PanelSizes {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub bottom_left: f32,
}

impl Default for PanelSizes {
    fn default() -> Self {
        Self {
            left: theme::SIDE_LEFT,
            right: theme::SIDE_RIGHT,
            bottom: theme::BOTTOM_HEIGHT,
            bottom_left: theme::BOTTOM_HALF,
        }
    }
}

impl PanelSizes {
    pub fn bottom_limit(height: f32) -> f32 {
        (height * 0.5).max(theme::BOTTOM_MIN)
    }

    pub fn bottom_fit(self, height: f32) -> f32 {
        self.bottom
            .clamp(theme::BOTTOM_MIN, Self::bottom_limit(height))
    }

    pub fn half_limit(width: f32) -> f32 {
        (width * 0.75).max(theme::SIDE_MIN)
    }

    pub fn half_fit(self, width: f32) -> f32 {
        self.bottom_left
            .clamp(theme::SIDE_MIN, Self::half_limit(width))
    }

    pub fn side_limit(width: f32) -> f32 {
        (width * 0.45).min((width - theme::CENTER_MIN).max(0.0))
    }

    pub fn right_limit(width: f32, left_width: f32) -> f32 {
        (width - left_width - theme::CENTER_MIN).max(0.0)
    }

    pub fn left_fit(self, width: f32) -> f32 {
        let max = Self::side_limit(width);
        self.left.clamp(theme::SIDE_MIN.min(max), max)
    }

    pub fn right_fit(self, width: f32, left_width: f32) -> f32 {
        let max = Self::right_limit(width, left_width);
        self.right.clamp(theme::SIDE_MIN.min(max), max)
    }

    pub fn zone(self, slot: Slot, area: Rect, shown: impl Fn(Slot) -> bool) -> Rect {
        let bottom_shown = shown(Slot::LeftBottom) || shown(Slot::RightBottom);
        let top = area.bottom() - self.bottom_fit(area.height());
        let side_bottom = if bottom_shown { top } else { area.bottom() };
        let split = area.left() + self.half_fit(area.width());
        let both = shown(Slot::LeftBottom) && shown(Slot::RightBottom);
        match slot {
            Slot::LeftTop => Rect::from_min_max(
                area.min,
                pos2(area.left() + self.left_fit(area.width()), side_bottom),
            ),
            Slot::RightTop => {
                let left_width = if shown(Slot::LeftTop) {
                    self.left_fit(area.width())
                } else {
                    0.0
                };
                Rect::from_min_max(
                    pos2(
                        area.right() - self.right_fit(area.width(), left_width),
                        area.top(),
                    ),
                    pos2(area.right(), side_bottom),
                )
            }
            Slot::LeftBottom => Rect::from_min_max(
                pos2(area.left(), top),
                pos2(if both { split } else { area.right() }, area.bottom()),
            ),
            Slot::RightBottom => {
                Rect::from_min_max(pos2(if both { split } else { area.left() }, top), area.max)
            }
        }
    }
}
