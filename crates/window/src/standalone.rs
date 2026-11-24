use crate::pane::Pane;
use eframe::egui::{Vec2, ViewportBuilder, ViewportId};
use prw_ui::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Standalone {
    Settings,
    Welcome,
    Usage,
    #[cfg(feature = "dev")]
    UiKit,
}

impl Standalone {
    pub const ALL: &'static [Standalone] = &[
        Standalone::Settings,
        Standalone::Welcome,
        Standalone::Usage,
        #[cfg(feature = "dev")]
        Standalone::UiKit,
    ];

    pub fn pane(self) -> Pane {
        match self {
            Standalone::Settings => Pane::Settings,
            Standalone::Welcome => Pane::Welcome,
            Standalone::Usage => Pane::Usage,
            #[cfg(feature = "dev")]
            Standalone::UiKit => Pane::UiKit,
        }
    }

    pub fn title(self) -> &'static str {
        self.pane().title()
    }

    pub fn viewport_id(self) -> ViewportId {
        match self {
            Standalone::Settings => ViewportId::from_hash_of("prw standalone settings"),
            Standalone::Welcome => ViewportId::from_hash_of("prw standalone welcome"),
            Standalone::Usage => ViewportId::from_hash_of("prw standalone usage"),
            #[cfg(feature = "dev")]
            Standalone::UiKit => ViewportId::from_hash_of("prw standalone ui kit"),
        }
    }

    pub fn default_size(self) -> Vec2 {
        match self {
            Standalone::Settings => theme::SETTINGS_WINDOW,
            Standalone::Welcome => theme::WELCOME_WINDOW,
            Standalone::Usage => theme::USAGE_WINDOW,
            #[cfg(feature = "dev")]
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
