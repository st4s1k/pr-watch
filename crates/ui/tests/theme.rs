// The palette of the toolkit: every token is there, and there are no two of one name.
use prw_ui::theme::SPRING_NIGHT;
use std::collections::BTreeSet;

#[test]
fn spring_night_gives_every_token() {
    let named = SPRING_NIGHT.named();
    // Every field is a colour, so the struct's size says how many tokens it has: one named() line is missing or doubled
    // when the two differ.
    let fields =
        std::mem::size_of::<prw_ui::theme::Palette>() / std::mem::size_of::<egui::Color32>();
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
fn a_context_reads_the_palette_installed_in_it() {
    let ctx = egui::Context::default();
    assert_eq!(
        prw_ui::theme::tokens(&ctx).bg,
        SPRING_NIGHT.bg,
        "Spring Night until one is installed"
    );
    static OTHER: prw_ui::theme::Palette = {
        let mut p = SPRING_NIGHT;
        p.bg = egui::Color32::from_rgb(1, 2, 3);
        p
    };
    prw_ui::theme::install(&ctx, &OTHER);
    assert_eq!(prw_ui::theme::tokens(&ctx).bg, OTHER.bg);
}
