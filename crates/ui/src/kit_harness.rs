use crate::fonts::SystemFont;
use crate::theme::{self, Palette};
use egui::{Context, Theme};
use egui_kittest::{Harness, HarnessBuilder};

pub struct KitHarness;

impl KitHarness {
    pub fn builder<State>(
        palette: &'static Palette,
        setup: impl FnOnce(&Context) + 'static,
    ) -> HarnessBuilder<State> {
        let shade = if theme::is_dark(palette) {
            Theme::Dark
        } else {
            Theme::Light
        };
        Harness::builder()
            .with_theme(shade)
            .with_context_setup(move |ctx| {
                setup(ctx);
                theme::install(ctx, palette);
            })
    }
}

pub fn builder<State>(
    palette: &'static Palette,
    setup: impl FnOnce(&Context) + 'static,
) -> HarnessBuilder<State> {
    KitHarness::builder(palette, setup)
}

pub fn semibold_as_regular(ctx: &Context) {
    ctx.set_fonts(SystemFont::bundled().clone());
}
