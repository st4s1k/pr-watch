use eframe::egui::{Context, FontDefinitions};
use prw_ui::fonts::SystemFont;

pub use prw_ui::theme::SEMIBOLD;

pub struct Fonts;

impl Fonts {
    pub fn definitions() -> &'static FontDefinitions {
        SystemFont::definitions()
    }

    pub fn install(ctx: &Context) {
        SystemFont::install(ctx);
    }
}

#[cfg(test)]
#[path = "tests/fonts.rs"]
mod tests;
