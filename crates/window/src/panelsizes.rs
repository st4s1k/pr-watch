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
