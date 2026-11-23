// The palettes of the toolkit: every token is there, and there are no two of one name.
use prw_ui::theme::{install_board, tokens, Palette, TermHue, DEVBOARD, SPRING_NIGHT, TERM_WASH};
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

#[test]
fn a_terminal_screen_is_painted_in_the_palettes_own_colours() {
    let t = &SPRING_NIGHT;
    // the 16 colors are the palette's: grey, red, green, amber, blue, two mixes, then the text, and the bright ones the same
    let ink = |n| t.term_ink(TermHue::Ansi(n));
    assert_eq!(
        [ink(0), ink(1), ink(2), ink(3), ink(4), ink(7)],
        [t.muted, t.red, t.green, t.amber, t.blue, t.text]
    );
    assert_eq!(
        [ink(9), ink(10), ink(15)],
        [t.red, t.green, t.text],
        "the bright half has the colours of the first"
    );
    for n in [5, 6] {
        assert!(
            ![t.muted, t.red, t.green, t.amber, t.blue, t.text].contains(&ink(n)),
            "colour {n} is a mix of two"
        );
    }
    // the screen's own text is the palette's text, its own ground the panel, and a value of its own stays as it is
    assert_eq!(t.term_ink(TermHue::Text), t.text);
    assert_eq!(t.term_ink(TermHue::Ground), t.panel);
    assert_eq!(
        t.term_ink(TermHue::Rgb(1, 2, 3)),
        egui::Color32::from_rgb(1, 2, 3)
    );
}

#[test]
fn a_terminal_ground_is_a_wash_of_its_colour_and_the_panels_own_is_none() {
    let t = &SPRING_NIGHT;
    assert_eq!(t.term_fill(TermHue::Ground), None);
    let wash = t.term_fill(TermHue::Ansi(1)).expect("a wash of red");
    assert_eq!(wash, t.red.gamma_multiply(TERM_WASH));
    assert!(wash.a() < 255, "a wash lets the panel through");
    assert_eq!(
        t.term_fill(TermHue::Ansi(7)),
        Some(t.edge),
        "white on a ground is the line's colour"
    );
    assert_eq!(
        t.term_fill(TermHue::Text),
        Some(t.text),
        "inverse video: the text colour is the ground"
    );
    assert_eq!(
        t.term_fill(TermHue::Rgb(4, 5, 6)),
        Some(egui::Color32::from_rgb(4, 5, 6))
    );
}
