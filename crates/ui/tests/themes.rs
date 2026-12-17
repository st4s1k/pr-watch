use egui::{Color32, Theme};
use prw_ui::stripebutton::StripeColours;
use prw_ui::theme::{self, Palette, Tone, SPRING_NIGHT};
use prw_ui::themes::{Mode, Scheme};
use std::collections::BTreeSet;

fn check_palette(name: &str, palette: &Palette) {
    let named = palette.named();
    let fields = std::mem::size_of::<Palette>() / std::mem::size_of::<Color32>();
    assert_eq!(named.len(), fields, "{name}: named() lists each token once");
    let names: BTreeSet<&str> = named.iter().map(|(token, _)| *token).collect();
    assert_eq!(
        names.len(),
        named.len(),
        "{name}: each token has its own name"
    );
    for (token, colour) in named {
        assert_eq!(colour.a(), 255, "{name}: the token `{token}` is opaque");
    }
}

#[test]
fn the_list_holds_every_theme_of_the_item() {
    let names: Vec<&str> = Scheme::ALL.iter().map(|s| s.name).collect();
    for want in [
        "Spring Night",
        "Spring",
        "Light",
        "Darcula",
        "Gruvbox Dark",
        "Gruvbox Light",
        "GitHub Light",
        "GitHub Dark",
        "Catppuccin Latte",
        "Catppuccin Frappé",
        "Catppuccin Macchiato",
        "Catppuccin Mocha",
        "Ocean Breeze Dark",
    ] {
        assert!(
            names.contains(&want),
            "{want} is not in the list: {names:?}"
        );
    }
}

#[test]
fn each_palette_gives_every_token() {
    for scheme in Scheme::ALL {
        check_palette(scheme.name, scheme.palette);
    }
}

#[test]
fn spring_night_is_the_first_dark_theme_and_keeps_its_colours() {
    let night = Scheme::default_for(true);
    assert_eq!(night.id, "springnight");
    assert_eq!(*night.palette, SPRING_NIGHT);
    assert_eq!(Scheme::default_for(false).id, "spring");
}

#[test]
fn each_theme_has_its_own_short_id_and_name() {
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for scheme in Scheme::ALL {
        assert!(
            (1..=24).contains(&scheme.id.len())
                && scheme.id.bytes().all(|b| b.is_ascii_lowercase()),
            "{}: the id `{}` is not what `prw` keeps",
            scheme.name,
            scheme.id
        );
        assert!(
            ids.insert(scheme.id),
            "two themes have the id {}",
            scheme.id
        );
        assert!(names.insert(scheme.name), "two themes are {}", scheme.name);
        assert!(
            !scheme.source.is_empty(),
            "{}: names where its colours come from",
            scheme.name
        );
    }
}

#[test]
fn a_theme_is_dark_when_its_ground_is() {
    for scheme in Scheme::ALL {
        let ground = scheme.palette.bg;
        let dark =
            theme::contrast(ground, Color32::BLACK) < theme::contrast(ground, Color32::WHITE);
        assert_eq!(scheme.dark, dark, "{}", scheme.name);
    }
    assert!(Scheme::ALL.iter().any(|s| s.dark));
    assert!(Scheme::ALL.iter().any(|s| !s.dark));
}

#[test]
fn off_ink_reads_on_the_stripe_and_the_panel() {
    let mut short = vec![];
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let ink = theme::off_ink(p);
        for (name, ground) in [("stripe", p.stripe), ("panel", p.panel)] {
            let got = theme::contrast(ink, ground);
            if got < 4.5 {
                short.push(format!("{}: off_ink on {name} is {got:.2}:1", scheme.name));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn each_palettes_text_reads_on_its_ground() {
    let mut short = vec![];
    let check =
        |short: &mut Vec<String>, theme: &str, pair: &str, fg: Color32, bg: Color32, least: f32| {
            let got = theme::contrast(fg, bg);
            if got < least {
                short.push(format!("{theme}: {pair} is {got:.2}:1 (< {least}:1)"));
            }
        };
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        check(&mut short, scheme.name, "text on bg", p.text, p.bg, 7.0);
        for (ground_name, ground) in [
            ("bg", p.bg),
            ("panel", p.panel),
            ("side", p.side),
            ("raised", p.raised),
            ("selected", p.selected),
        ] {
            for (token, ink) in [
                ("text", p.text),
                ("muted", p.muted),
                ("faint", p.faint),
                ("blue", p.blue),
                ("amber", p.amber),
                ("green", p.green),
                ("red", p.red),
                ("violet", p.violet),
                ("builds", p.builds),
                ("prwatch", p.prwatch),
                ("sessions", p.sessions),
            ] {
                check(
                    &mut short,
                    scheme.name,
                    &format!("{token} on {ground_name}"),
                    ink,
                    ground,
                    4.5,
                );
            }
            check(
                &mut short,
                scheme.name,
                &format!("raised_edge on {ground_name}"),
                p.raised_edge,
                ground,
                3.0,
            );
        }
        for (ground_name, ground) in [
            ("chrome", p.chrome),
            ("chrome_hover", p.chrome_hover),
            ("chrome_active", p.chrome_active),
        ] {
            check(
                &mut short,
                scheme.name,
                &format!("on_chrome on {ground_name}"),
                p.on_chrome,
                ground,
                4.5,
            );
            check(
                &mut short,
                scheme.name,
                &format!("on_chrome_muted on {ground_name}"),
                p.on_chrome_muted,
                ground,
                4.5,
            );
        }
        for (tone_name, tone) in [
            ("Plain", Tone::Plain),
            ("Muted", Tone::Muted),
            ("Blue", Tone::Blue),
            ("Amber", Tone::Amber),
            ("Green", Tone::Green),
            ("Red", Tone::Red),
        ] {
            check(
                &mut short,
                scheme.name,
                &format!("on_chrome_tone({tone_name}) on chrome"),
                p.on_chrome_tone(tone),
                p.chrome,
                4.5,
            );
        }
        check(
            &mut short,
            scheme.name,
            "on_green on green",
            p.on_green,
            p.green,
            4.5,
        );
        check(
            &mut short,
            scheme.name,
            "ink_on(red) on red",
            theme::ink_on(p.red),
            p.red,
            4.5,
        );
        if p.selected == p.raised {
            short.push(format!("{}: selected == raised", scheme.name));
        }
        if p.selected == p.edge {
            short.push(format!("{}: selected == edge", scheme.name));
        }
        if !scheme.dark {
            let panel_lum = theme::contrast(p.panel, Color32::BLACK);
            let bg_lum = theme::contrast(p.bg, Color32::BLACK);
            let side_lum = theme::contrast(p.side, Color32::BLACK);
            if !(panel_lum > bg_lum && bg_lum > side_lum) {
                short.push(format!(
                    "{}: light surfaces must satisfy panel > bg > side",
                    scheme.name
                ));
            }
            check(
                &mut short,
                scheme.name,
                "panel vs bg step",
                p.panel,
                p.bg,
                1.05,
            );
            check(
                &mut short,
                scheme.name,
                "bg vs side step",
                p.bg,
                p.side,
                1.05,
            );
            check(
                &mut short,
                scheme.name,
                "panel vs side step",
                p.panel,
                p.side,
                1.12,
            );
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn each_palette_code_bg_differs_and_reads() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        assert_ne!(p.code_bg, p.raised, "{}: code_bg != raised", scheme.name);
        assert_ne!(
            p.code_bg, p.blue_wash,
            "{}: code_bg != blue_wash",
            scheme.name
        );
        assert_ne!(p.code_bg, p.bg, "{}: code_bg != bg", scheme.name);
        assert_ne!(p.well, p.bg, "{}: well != bg", scheme.name);
        assert_ne!(p.well, p.raised, "{}: well != raised", scheme.name);
        assert_ne!(p.well, p.code_bg, "{}: well != code_bg", scheme.name);
        let got = theme::contrast(p.text, p.code_bg);
        assert!(
            got >= 4.5,
            "{}: text on code_bg is {got:.2}:1 (< 4.5:1)",
            scheme.name
        );
        let well_contrast = theme::contrast(p.text, p.well);
        assert!(
            well_contrast >= 4.5,
            "{}: text on well is {well_contrast:.2}:1 (< 4.5:1)",
            scheme.name
        );
    }
}

#[test]
fn each_palettes_violet_side_bar_button_reads_at_rest_hover_and_pressed() {
    for scheme in Scheme::ALL {
        let (name, p) = (scheme.name, scheme.palette);
        assert_ne!(p.violet_wash, p.side, "{name}: violet_wash == side");
        assert_ne!(p.violet_press, p.violet_wash, "{name}: press == wash");
        for (ground_name, ground) in [
            ("side", p.side),
            ("violet_wash", p.violet_wash),
            ("violet_press", p.violet_press),
        ] {
            let got = theme::contrast(p.violet, ground);
            assert!(
                got >= 4.5,
                "{name}: violet on {ground_name} is {got:.2}:1 (< 4.5:1)"
            );
        }
    }
}

#[test]
fn stripe_colours_violet_holds_contrast_in_every_theme() {
    for scheme in Scheme::ALL {
        let (name, p) = (scheme.name, scheme.palette);
        let colours = StripeColours::violet(p);
        assert!(colours.hover_fill.a() > 0, "{name}: hover_fill alpha == 0");
        assert!(
            colours.picked_fill.a() > colours.hover_fill.a(),
            "{name}: picked_fill alpha ({}) <= hover_fill alpha ({})",
            colours.picked_fill.a(),
            colours.hover_fill.a()
        );
        let rest = theme::contrast(colours.ink, p.side);
        assert!(
            rest >= 4.5,
            "{name}: resting ink on side is {rest:.2}:1 (< 4.5:1)"
        );
        let hover = theme::contrast(colours.ink, theme::over(colours.hover_fill, p.side));
        assert!(
            hover >= 4.5,
            "{name}: hover ink on hover_fill is {hover:.2}:1 (< 4.5:1)"
        );
        let picked = theme::contrast(colours.picked_ink, theme::over(colours.picked_fill, p.side));
        assert!(
            picked >= 4.5,
            "{name}: picked_ink on picked_fill is {picked:.2}:1 (< 4.5:1)"
        );
    }
}

#[test]
fn each_palette_story_band_differs_and_reads() {
    for scheme in Scheme::ALL {
        let (name, p) = (scheme.name, scheme.palette);
        assert_ne!(p.story_band, p.bg, "{name}: story_band != bg");
        let got = theme::contrast(p.text, p.story_band);
        assert!(
            got >= 4.5,
            "{name}: text on story_band is {got:.2}:1 (< 4.5:1)"
        );
    }
}

#[test]
fn each_palette_guide_differs_from_surfaces() {
    for scheme in Scheme::ALL {
        let (name, p) = (scheme.name, scheme.palette);
        for (ground_name, ground) in [
            ("bg", p.bg),
            ("chrome", p.chrome),
            ("head", p.head),
            ("story_band", p.story_band),
            ("selected", p.selected),
        ] {
            assert_ne!(p.guide, ground, "{name}: guide != {ground_name}");
        }
    }
}

#[test]
fn the_installed_theme_is_dark_or_light_by_its_palette() {
    for scheme in Scheme::ALL {
        let ctx = egui::Context::default();
        theme::install(&ctx, scheme.palette);
        assert_eq!(*theme::tokens(&ctx), *scheme.palette, "{}", scheme.name);
        assert_eq!(
            ctx.global_style().visuals.dark_mode,
            scheme.dark,
            "{}",
            scheme.name
        );
    }
}

#[test]
fn a_pick_gives_the_theme_of_its_side_or_the_default() {
    assert_eq!(Scheme::pick("darcula", true).id, "darcula");
    assert_eq!(
        Scheme::pick("darcula", false).id,
        "spring",
        "a dark theme is not a light pick"
    );
    assert_eq!(Scheme::pick("gruvboxlight", false).id, "gruvboxlight");
    assert_eq!(Scheme::pick("nosuch", true).id, "springnight");
}

#[test]
fn dark_and_light_picks_list_only_their_own() {
    assert!(Scheme::of_side(true).all(|s| s.dark));
    assert!(Scheme::of_side(false).all(|s| !s.dark));
}

#[test]
fn system_follows_the_look_it_is_given() {
    assert!(Mode::System.is_dark(Some(Theme::Dark)));
    assert!(!Mode::System.is_dark(Some(Theme::Light)));
    assert!(
        Mode::System.is_dark(None),
        "with no look given it is dark, as the window has been"
    );
    assert!(Mode::Dark.is_dark(Some(Theme::Light)));
    assert!(!Mode::Light.is_dark(Some(Theme::Dark)));
}

#[test]
fn a_mode_is_kept_by_its_word() {
    for mode in Mode::ALL {
        assert_eq!(Mode::from_word(mode.word()), Some(mode));
    }
    assert_eq!(Mode::from_word("auto"), None);
}

#[test]
fn harness_draws_every_scheme_with_its_own_visuals() {
    for scheme in Scheme::ALL {
        let palette = scheme.palette;
        let fresh = egui::Context::default();
        theme::install(&fresh, palette);
        let mut expected = fresh.global_style().visuals.clone();
        expected.text_cursor.blink = false;

        let mut harness = prw_ui::kit_harness::builder(palette, |_| {}).build_ui(|_| {});
        harness.step();
        assert_eq!(
            harness.ctx.global_style().visuals,
            expected,
            "{}",
            scheme.name
        );
    }
}

fn code_grounds(p: &Palette) -> [(&'static str, Color32); 8] {
    [
        ("bg", p.bg),
        ("panel", p.panel),
        ("head", p.head),
        ("story_band", p.story_band),
        ("hover", p.hover),
        ("selected", p.selected),
        ("raised", p.raised),
        ("blue_wash", p.blue_wash),
    ]
}

#[test]
fn inline_code_words_read_on_the_wash_and_the_edge_is_quiet_in_every_theme() {
    let mut wrong = Vec::new();
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let wash = p.text.gamma_multiply(theme::CODE_WASH);
        let edge = p.text.gamma_multiply(theme::CODE_EDGE);
        for (name, ground) in code_grounds(p) {
            let words = theme::contrast(p.text, theme::over(wash, ground));
            let line = theme::contrast(theme::over(edge, ground), ground);
            if words < 4.5 {
                wrong.push(format!(
                    "{} on {name}: words on the wash {words:.2}:1 (< 4.5)",
                    scheme.name
                ));
            }
            if !(1.3..=2.5).contains(&line) {
                wrong.push(format!(
                    "{} on {name}: edge on the ground {line:.2}:1 (outside 1.3 to 2.5)",
                    scheme.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
