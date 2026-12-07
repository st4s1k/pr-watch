use eframe::egui::{Context, FontDefinitions, Id};
use egui_system_font_provider::SystemFontProvider;
use prw_ui::fonts::SystemFont;
use std::sync::Arc;

pub use prw_ui::theme::SEMIBOLD;

const SYSTEM_FALLBACK: &str = "board-window-system-fallback";

pub struct Fonts;

impl Fonts {
    pub fn definitions() -> &'static FontDefinitions {
        SystemFont::definitions()
    }

    pub fn install(ctx: &Context) {
        SystemFont::install(ctx);
    }

    pub fn attach_system_fallback(ctx: &Context) {
        let done = Id::unique(SYSTEM_FALLBACK);
        if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
            ctx.add_font_provider(Arc::new(SystemFontProvider::new()));
            ctx.data_mut(|d| d.insert_temp(done, true));
        }
    }

    pub fn has_system_fallback(ctx: &Context) -> bool {
        ctx.data(|d| d.get_temp::<bool>(Id::unique(SYSTEM_FALLBACK)))
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[path = "tests/fonts.rs"]
mod tests;
