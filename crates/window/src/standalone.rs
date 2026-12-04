use crate::pane::Pane;
use eframe::egui::{Vec2, ViewportBuilder, ViewportId};
use prw_ui::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Standalone {
    UiKit,
}

impl Standalone {
    pub const ALL: &'static [Standalone] = &[Standalone::UiKit];

    pub fn pane(self) -> Pane {
        match self {
            Standalone::UiKit => Pane::UiKit,
        }
    }

    pub fn title(self) -> &'static str {
        self.pane().title()
    }

    pub fn viewport_id(self) -> ViewportId {
        match self {
            Standalone::UiKit => ViewportId::from_hash_of("prw standalone ui kit"),
        }
    }

    pub fn default_size(self) -> Vec2 {
        match self {
            Standalone::UiKit => theme::UI_KIT_WINDOW,
        }
    }

    pub fn builder(self) -> ViewportBuilder {
        ViewportBuilder::default()
            .with_title(self.title())
            .with_inner_size(self.default_size())
            .with_min_inner_size(theme::STANDALONE_MIN)
    }
}
