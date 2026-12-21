use crate::theme::{self, Palette, SEMIBOLD};
use egui::{Context, FontDefinitions, FontFamily, Theme};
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
    let mut defs = FontDefinitions::default();
    let regular = defs.families[&FontFamily::Proportional].clone();
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), regular);
    ctx.set_fonts(defs);
}
