use crate::theme;
use egui::Ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    Compact,
    Medium,
    Wide,
}

impl Density {
    pub fn of(width: f32) -> Self {
        if width < theme::COMPACT {
            Self::Compact
        } else if width < theme::MEDIUM {
            Self::Medium
        } else {
            Self::Wide
        }
    }

    pub fn of_ui(ui: &Ui) -> Self {
        Self::of(ui.available_width())
    }

    pub fn is_compact(self) -> bool {
        self == Self::Compact
    }

    pub fn is_wide(self) -> bool {
        self == Self::Wide
    }
}
