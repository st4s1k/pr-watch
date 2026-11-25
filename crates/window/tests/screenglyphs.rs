// The symbols Claude Code draws on a session's screen (its spinner and its tool marks) have a glyph in the window's
// monospace face, so none draws as the missing-glyph box. Drawn headless; nothing opens a window.
use eframe::egui::{Context, FontId, RawInput};
use prw_window::window::Window;

const SYMBOLS: [char; 7] = ['✻', '✢', '✳', '∗', '⏺', '⎿', '▸'];

fn set_up() -> Context {
    let ctx = Context::default();
    Window::setup(&ctx);
    ctx.run_pass(RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    ctx
}

#[test]
fn every_symbol_of_claude_codes_screen_has_a_glyph_in_the_monospace_face() {
    let ctx = set_up();
    let font = FontId::monospace(12.0);
    let missing: Vec<char> = SYMBOLS
        .into_iter()
        .filter(|symbol| !ctx.fonts_mut(|fonts| fonts.has_glyph(&font, *symbol)))
        .collect();
    assert!(missing.is_empty(), "no glyph for {missing:?}");
}
