// The window's set-up, once: its style (theme.rs), its fonts (the system's own, fonts.rs; the system's fallback
// fonts fill in any mark they lack), and egui_extras' image loaders, which draw the SVG icons (icons.rs).
use crate::{fonts, theme};
use eframe::egui::{Context, Id};
use egui_system_font_provider::SystemFontProvider;
use std::sync::Arc;

pub fn once(ctx: &Context) {
    let done = Id::unique("board-window-set-up");
    if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
        theme::style(ctx);
        fonts::install(ctx);
        ctx.add_font_provider(Arc::new(SystemFontProvider::new()));
        egui_extras::install_image_loaders(ctx);
        ctx.data_mut(|d| d.insert_temp(done, true));
    }
}
