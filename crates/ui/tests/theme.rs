// The palettes of the toolkit: every token is there, and there are no two of one name.
use prw_ui::theme::{install_board, tokens, Palette, DEVBOARD, SPRING_NIGHT};
use std::collections::BTreeSet;

fn check_palette(palette: &Palette) {
    let named = palette.named();
    // Every field is a colour, so the struct's size says how many tokens it has: one named() line is missing or doubled
    // when the two differ.
    let fields = std::mem::size_of::<Palette>() / std::mem::size_of::<egui::Color32>();
    assert_eq!(
        named.len(),
        fields,
        "named() lists each token of the palette once"
    );
    let names: BTreeSet<&str> = named.iter().map(|(name, _)| *name).collect();
    assert_eq!(names.len(), named.len(), "each token has its own name");
    for (name, colour) in named {
        assert_eq!(colour.a(), 255, "the token `{name}` is opaque");
    }
}

#[test]
fn spring_night_gives_every_token() {
    check_palette(&SPRING_NIGHT);
}

#[test]
fn devboard_gives_every_token() {
    check_palette(&DEVBOARD);
}

#[test]
fn a_context_reads_the_palette_installed_in_it() {
    let ctx = egui::Context::default();
    assert_eq!(
        tokens(&ctx).bg,
        SPRING_NIGHT.bg,
        "Spring Night until one is installed"
    );
    static OTHER: Palette = {
        let mut p = SPRING_NIGHT;
        p.bg = egui::Color32::from_rgb(1, 2, 3);
        p
    };
    prw_ui::theme::install(&ctx, &OTHER);
    assert_eq!(tokens(&ctx).bg, OTHER.bg);
}

#[test]
fn install_board_sets_the_devboard_palette() {
    let ctx = egui::Context::default();
    install_board(&ctx);
    assert_eq!(*tokens(&ctx), DEVBOARD);
}
