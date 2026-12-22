use prw_ui::theme::{tokens, Palette, TermHue, SPRING_NIGHT, TERM_WASH};

#[test]
fn a_context_reads_the_palette_installed_in_it() {
    static OTHER: Palette = {
        let mut p = SPRING_NIGHT;
        p.bg = egui::Color32::from_rgb(1, 2, 3);
        p
    };
    let ctx = egui::Context::default();
    assert_eq!(
        tokens(&ctx).bg,
        SPRING_NIGHT.bg,
        "Spring Night until one is installed"
    );
    prw_ui::theme::install(&ctx, &OTHER);
    assert_eq!(tokens(&ctx).bg, OTHER.bg);
}

#[test]
fn a_terminal_screen_is_painted_in_the_palettes_own_colours() {
    let t = &SPRING_NIGHT;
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

#[test]
fn a_dialog_has_an_18_px_edge_and_no_shadow_and_a_menu_keeps_its_own() {
    let ctx = egui::Context::default();
    prw_ui::theme::install(&ctx, &SPRING_NIGHT);
    let style = ctx.global_style();
    let menu = egui::Frame::popup(&style);
    let dialog = prw_ui::theme::dialog_frame(&style);
    assert_eq!(dialog.inner_margin, egui::Margin::same(18));
    assert_eq!(dialog.shadow, egui::Shadow::NONE);
    assert_eq!(
        (dialog.fill, dialog.stroke, dialog.corner_radius),
        (menu.fill, menu.stroke, menu.corner_radius)
    );
    assert_eq!(menu.inner_margin, egui::Margin::same(4));
    assert_ne!(menu.shadow, egui::Shadow::NONE);
}
