use egui::{Color32, Theme};
use prw_ui::stripebutton::StripeColours;
use prw_ui::theme::{self, Palette, Tone, SPRING_NIGHT};
use prw_ui::themes::{Mode, Scheme};
use std::collections::BTreeSet;

fn check_palette(name: &str, palette: &Palette) {
    let named = palette.named();
    let color_bytes = std::mem::size_of::<Palette>() - std::mem::size_of::<theme::Shapes>();
    assert_eq!(color_bytes % std::mem::size_of::<Color32>(), 0);
    let fields = color_bytes / std::mem::size_of::<Color32>();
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
            if scheme.dark || matches!(ground_name, "bg" | "panel" | "card") {
                let min_edge = if scheme.dark { 3.0 } else { 3.05 };
                check(
                    &mut short,
                    scheme.name,
                    &format!("raised_edge on {ground_name}"),
                    p.raised_edge,
                    ground,
                    min_edge,
                );
            }
        }
        check(
            &mut short,
            scheme.name,
            "chrome_edge on chrome",
            p.chrome_edge,
            p.chrome,
            3.0,
        );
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
            "main_ink on main_fill",
            p.main_ink,
            p.main_fill,
            4.5,
        );
        check(
            &mut short,
            scheme.name,
            "main_ink on main_hover",
            p.main_ink,
            p.main_hover,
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
            if p.shapes.line_parted {
                check(&mut short, scheme.name, "edge on bg", p.edge, p.bg, 1.2);
            } else {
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
        if p.shapes.head_line != theme::HeadLine::Bottom {
            assert_ne!(p.story_band, p.bg, "{name}: story_band != bg");
        }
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
fn inline_code_words_read_on_the_wash_in_every_theme() {
    let mut wrong = Vec::new();
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let wash = theme::code_wash(p);
        for (name, ground) in code_grounds(p) {
            let words = theme::contrast(p.text, theme::over(wash, ground));
            if words < 4.5 {
                wrong.push(format!(
                    "{} on {name}: words on the wash {words:.2}:1 (< 4.5)",
                    scheme.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn srgb_to_linear(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn oklab(c: Color32) -> (f64, f64, f64) {
    let (red, green, blue) = (
        srgb_to_linear(c.r()),
        srgb_to_linear(c.g()),
        srgb_to_linear(c.b()),
    );
    let long = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
    let mid = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
    let short = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
    (
        0.2104542553 * long + 0.7936177850 * mid - 0.0040720468 * short,
        1.9779984951 * long - 2.4285922050 * mid + 0.4505937099 * short,
        0.0259040371 * long + 0.7827717662 * mid - 0.8086757660 * short,
    )
}

fn oklch_l(c: Color32) -> f64 {
    oklab(c).0 * 100.0
}

fn oklab_dist_100(a: Color32, b: Color32) -> f64 {
    let (l1, a1, b1) = oklab(a);
    let (l2, a2, b2) = oklab(b);
    100.0 * ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
}

type TokenSnap = (&'static str, [u8; 3]);
type ThemeSnap = (&'static str, &'static [TokenSnap]);

const DARK_SNAPSHOT: &[ThemeSnap] = &[
    (
        "springnight",
        &[
            ("chrome", [18, 20, 23]),
            ("side", [22, 25, 29]),
            ("bg", [27, 31, 35]),
            ("head", [33, 38, 42]),
            ("story_band", [39, 45, 50]),
            ("stripe", [30, 35, 39]),
            ("panel", [35, 41, 45]),
            ("raised", [43, 50, 55]),
            ("code_bg", [19, 22, 25]),
            ("well", [22, 26, 30]),
            ("edge", [44, 51, 55]),
            ("hair", [48, 56, 60]),
            ("raised_edge", [124, 135, 140]),
            ("selected", [44, 51, 58]),
            ("hover", [38, 43, 47]),
            ("text", [232, 237, 237]),
            ("muted", [175, 186, 189]),
            ("faint", [162, 173, 175]),
            ("dim", [94, 103, 106]),
            ("blue", [108, 184, 255]),
            ("amber", [240, 185, 90]),
            ("green", [134, 214, 106]),
            ("red", [255, 138, 128]),
            ("violet", [180, 154, 255]),
            ("builds", [108, 169, 248]),
            ("prwatch", [70, 196, 216]),
            ("sessions", [240, 137, 97]),
            ("green_wash", [40, 61, 42]),
            ("green_edge", [58, 90, 58]),
            ("blue_wash", [31, 51, 69]),
            ("blue_edge", [47, 82, 114]),
            ("red_wash", [59, 28, 27]),
            ("red_edge", [138, 74, 71]),
            ("hovered_fill", [52, 60, 66]),
            ("active_fill", [60, 69, 75]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [232, 237, 237]),
            ("on_chrome_muted", [175, 186, 189]),
            ("chrome_hover", [38, 43, 47]),
            ("chrome_active", [43, 50, 55]),
            ("guide", [117, 127, 129]),
        ],
    ),
    (
        "darcula",
        &[
            ("chrome", [50, 53, 55]),
            ("side", [48, 51, 53]),
            ("bg", [43, 43, 43]),
            ("head", [52, 52, 52]),
            ("story_band", [57, 57, 57]),
            ("stripe", [48, 48, 48]),
            ("panel", [52, 55, 57]),
            ("raised", [60, 63, 65]),
            ("code_bg", [31, 31, 31]),
            ("well", [37, 37, 37]),
            ("edge", [78, 82, 84]),
            ("hair", [78, 82, 84]),
            ("raised_edge", [140, 142, 143]),
            ("selected", [58, 62, 66]),
            ("hover", [69, 72, 74]),
            ("text", [216, 216, 216]),
            ("muted", [192, 196, 201]),
            ("faint", [180, 184, 189]),
            ("dim", [104, 104, 104]),
            ("blue", [136, 190, 255]),
            ("amber", [240, 190, 96]),
            ("green", [119, 207, 132]),
            ("red", [255, 156, 156]),
            ("violet", [210, 179, 230]),
            ("builds", [136, 190, 255]),
            ("prwatch", [124, 203, 237]),
            ("sessions", [245, 166, 98]),
            ("green_wash", [55, 69, 57]),
            ("green_edge", [75, 112, 80]),
            ("blue_wash", [58, 67, 77]),
            ("blue_edge", [82, 105, 132]),
            ("red_wash", [77, 61, 61]),
            ("red_edge", [132, 90, 90]),
            ("hovered_fill", [69, 72, 74]),
            ("active_fill", [77, 80, 82]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [216, 216, 216]),
            ("on_chrome_muted", [192, 196, 201]),
            ("chrome_hover", [60, 63, 65]),
            ("chrome_active", [70, 73, 74]),
            ("guide", [139, 143, 147]),
        ],
    ),
    (
        "gruvboxdark",
        &[
            ("chrome", [29, 32, 33]),
            ("side", [40, 40, 40]),
            ("bg", [50, 48, 47]),
            ("head", [59, 57, 54]),
            ("story_band", [65, 62, 57]),
            ("stripe", [56, 53, 51]),
            ("panel", [57, 53, 51]),
            ("raised", [66, 61, 58]),
            ("code_bg", [36, 35, 34]),
            ("well", [43, 41, 40]),
            ("edge", [84, 77, 72]),
            ("hair", [84, 77, 72]),
            ("raised_edge", [152, 141, 120]),
            ("selected", [63, 59, 56]),
            ("hover", [76, 70, 65]),
            ("text", [235, 219, 178]),
            ("muted", [210, 195, 170]),
            ("faint", [197, 183, 159]),
            ("dim", [115, 108, 93]),
            ("blue", [163, 204, 189]),
            ("amber", [250, 189, 47]),
            ("green", [194, 198, 56]),
            ("red", [255, 155, 141]),
            ("violet", [230, 165, 182]),
            ("builds", [163, 204, 189]),
            ("prwatch", [156, 208, 139]),
            ("sessions", [255, 156, 69]),
            ("green_wash", [73, 72, 48]),
            ("green_edge", [110, 111, 51]),
            ("blue_wash", [68, 73, 70]),
            ("blue_edge", [97, 114, 107]),
            ("red_wash", [83, 65, 62]),
            ("red_edge", [136, 93, 86]),
            ("hovered_fill", [76, 70, 65]),
            ("active_fill", [85, 78, 71]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [235, 219, 178]),
            ("on_chrome_muted", [210, 195, 170]),
            ("chrome_hover", [41, 43, 42]),
            ("chrome_active", [54, 54, 50]),
            ("guide", [152, 141, 124]),
        ],
    ),
    (
        "githubdark",
        &[
            ("chrome", [1, 4, 9]),
            ("side", [22, 27, 34]),
            ("bg", [13, 17, 23]),
            ("head", [24, 28, 34]),
            ("story_band", [30, 35, 41]),
            ("stripe", [20, 24, 30]),
            ("panel", [22, 27, 34]),
            ("raised", [33, 38, 45]),
            ("code_bg", [9, 12, 17]),
            ("well", [11, 15, 20]),
            ("edge", [48, 54, 61]),
            ("hair", [48, 54, 61]),
            ("raised_edge", [112, 118, 125]),
            ("selected", [35, 41, 49]),
            ("hover", [45, 50, 57]),
            ("text", [230, 237, 243]),
            ("muted", [172, 181, 192]),
            ("faint", [151, 160, 171]),
            ("dim", [89, 94, 100]),
            ("blue", [114, 182, 255]),
            ("amber", [224, 168, 50]),
            ("green", [78, 201, 96]),
            ("red", [255, 132, 124]),
            ("violet", [188, 148, 255]),
            ("builds", [114, 182, 255]),
            ("prwatch", [75, 208, 218]),
            ("sessions", [238, 138, 74]),
            ("green_wash", [23, 46, 35]),
            ("green_edge", [40, 94, 54]),
            ("blue_wash", [29, 43, 60]),
            ("blue_edge", [55, 86, 120]),
            ("red_wash", [52, 35, 39]),
            ("red_edge", [115, 65, 65]),
            ("hovered_fill", [45, 50, 57]),
            ("active_fill", [55, 60, 67]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [230, 237, 243]),
            ("on_chrome_muted", [172, 181, 192]),
            ("chrome_hover", [15, 18, 23]),
            ("chrome_active", [28, 32, 37]),
            ("guide", [110, 118, 127]),
        ],
    ),
    (
        "frappe",
        &[
            ("chrome", [35, 38, 52]),
            ("side", [41, 44, 60]),
            ("bg", [48, 52, 70]),
            ("head", [56, 61, 79]),
            ("story_band", [61, 66, 85]),
            ("stripe", [53, 57, 76]),
            ("panel", [56, 60, 79]),
            ("raised", [64, 69, 90]),
            ("code_bg", [35, 37, 50]),
            ("well", [41, 45, 60]),
            ("edge", [82, 88, 112]),
            ("hair", [82, 88, 112]),
            ("raised_edge", [141, 148, 176]),
            ("selected", [62, 67, 88]),
            ("hover", [73, 78, 100]),
            ("text", [213, 222, 254]),
            ("muted", [200, 209, 239]),
            ("faint", [189, 198, 227]),
            ("dim", [106, 112, 134]),
            ("blue", [173, 197, 255]),
            ("amber", [236, 210, 160]),
            ("green", [178, 220, 151]),
            ("red", [255, 172, 174]),
            ("violet", [218, 182, 244]),
            ("builds", [173, 197, 255]),
            ("prwatch", [145, 214, 204]),
            ("sessions", [246, 177, 140]),
            ("green_wash", [69, 79, 83]),
            ("green_edge", [103, 123, 104]),
            ("blue_wash", [68, 75, 100]),
            ("blue_edge", [101, 113, 148]),
            ("red_wash", [81, 71, 87]),
            ("red_edge", [135, 102, 114]),
            ("hovered_fill", [73, 78, 100]),
            ("active_fill", [80, 86, 108]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [213, 222, 254]),
            ("on_chrome_muted", [200, 209, 239]),
            ("chrome_hover", [46, 49, 64]),
            ("chrome_active", [56, 60, 76]),
            ("guide", [146, 154, 181]),
        ],
    ),
    (
        "macchiato",
        &[
            ("chrome", [24, 25, 38]),
            ("side", [30, 32, 48]),
            ("bg", [36, 39, 58]),
            ("head", [45, 48, 68]),
            ("story_band", [50, 54, 74]),
            ("stripe", [41, 44, 64]),
            ("panel", [48, 52, 72]),
            ("raised", [58, 62, 84]),
            ("code_bg", [26, 28, 42]),
            ("well", [31, 34, 50]),
            ("edge", [76, 81, 106]),
            ("hair", [76, 81, 106]),
            ("raised_edge", [138, 144, 172]),
            ("selected", [56, 60, 82]),
            ("hover", [67, 72, 94]),
            ("text", [213, 222, 253]),
            ("muted", [197, 206, 239]),
            ("faint", [184, 192, 220]),
            ("dim", [98, 103, 126]),
            ("blue", [163, 192, 255]),
            ("amber", [240, 216, 165]),
            ("green", [173, 224, 156]),
            ("red", [255, 164, 177]),
            ("violet", [209, 177, 250]),
            ("builds", [163, 192, 255]),
            ("prwatch", [146, 220, 209]),
            ("sessions", [247, 178, 140]),
            ("green_wash", [58, 69, 74]),
            ("green_edge", [94, 117, 99]),
            ("blue_wash", [56, 63, 90]),
            ("blue_edge", [89, 103, 141]),
            ("red_wash", [71, 59, 77]),
            ("red_edge", [128, 92, 108]),
            ("hovered_fill", [67, 72, 94]),
            ("active_fill", [75, 80, 103]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [213, 222, 253]),
            ("on_chrome_muted", [197, 206, 239]),
            ("chrome_hover", [35, 37, 51]),
            ("chrome_active", [47, 49, 64]),
            ("guide", [141, 148, 174]),
        ],
    ),
    (
        "mocha",
        &[
            ("chrome", [17, 17, 27]),
            ("side", [24, 24, 37]),
            ("bg", [30, 30, 46]),
            ("head", [39, 39, 56]),
            ("story_band", [44, 45, 62]),
            ("stripe", [35, 36, 52]),
            ("panel", [42, 43, 60]),
            ("raised", [54, 56, 75]),
            ("code_bg", [22, 22, 33]),
            ("well", [26, 26, 40]),
            ("edge", [73, 76, 97]),
            ("hair", [73, 76, 97]),
            ("raised_edge", [126, 131, 156]),
            ("selected", [52, 54, 73]),
            ("hover", [63, 65, 85]),
            ("text", [205, 214, 244]),
            ("muted", [190, 198, 226]),
            ("faint", [176, 182, 208]),
            ("dim", [91, 94, 115]),
            ("blue", [150, 190, 255]),
            ("amber", [249, 226, 175]),
            ("green", [166, 227, 161]),
            ("red", [246, 152, 179]),
            ("violet", [207, 174, 249]),
            ("builds", [150, 190, 255]),
            ("prwatch", [148, 226, 213]),
            ("sessions", [250, 179, 135]),
            ("green_wash", [52, 62, 64]),
            ("green_edge", [87, 113, 94]),
            ("blue_wash", [49, 56, 79]),
            ("blue_edge", [80, 97, 134]),
            ("red_wash", [65, 50, 67]),
            ("red_edge", [121, 81, 102]),
            ("hovered_fill", [63, 65, 85]),
            ("active_fill", [71, 73, 94]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [205, 214, 244]),
            ("on_chrome_muted", [190, 198, 226]),
            ("chrome_hover", [28, 29, 40]),
            ("chrome_active", [40, 41, 53]),
            ("guide", [135, 140, 164]),
        ],
    ),
    (
        "oceanbreezedark",
        &[
            ("chrome", [21, 27, 32]),
            ("side", [26, 31, 36]),
            ("bg", [15, 20, 25]),
            ("head", [25, 31, 36]),
            ("story_band", [32, 37, 42]),
            ("stripe", [21, 26, 31]),
            ("panel", [26, 32, 38]),
            ("raised", [37, 47, 61]),
            ("code_bg", [11, 14, 18]),
            ("well", [13, 17, 22]),
            ("edge", [50, 63, 80]),
            ("hair", [50, 63, 80]),
            ("raised_edge", [120, 130, 143]),
            ("selected", [40, 51, 64]),
            ("hover", [48, 58, 72]),
            ("text", [224, 230, 237]),
            ("muted", [180, 194, 201]),
            ("faint", [158, 176, 189]),
            ("dim", [88, 94, 99]),
            ("blue", [92, 201, 245]),
            ("amber", [255, 184, 77]),
            ("green", [68, 204, 104]),
            ("red", [255, 130, 130]),
            ("violet", [221, 160, 221]),
            ("builds", [92, 201, 245]),
            ("prwatch", [64, 224, 208]),
            ("sessions", [255, 160, 122]),
            ("green_wash", [23, 49, 38]),
            ("green_edge", [37, 97, 58]),
            ("blue_wash", [27, 49, 60]),
            ("blue_edge", [47, 96, 117]),
            ("red_wash", [53, 38, 42]),
            ("red_edge", [116, 66, 69]),
            ("hovered_fill", [48, 58, 72]),
            ("active_fill", [58, 67, 80]),
            ("knob", [255, 255, 255]),
            ("on_chrome", [224, 230, 237]),
            ("on_chrome_muted", [180, 194, 201]),
            ("chrome_hover", [33, 39, 44]),
            ("chrome_active", [45, 51, 57]),
            ("guide", [115, 131, 145]),
        ],
    ),
];

#[test]
fn dark_themes_keep_exact_tokens() {
    let dark: Vec<_> = Scheme::of_side(true).collect();
    assert_eq!(dark.len(), DARK_SNAPSHOT.len());
    for (scheme, (snap_id, expected)) in dark.iter().zip(DARK_SNAPSHOT) {
        assert_eq!(scheme.id, *snap_id);
        let p = scheme.palette;
        let named = p.named();
        for (token, rgb) in *expected {
            let got = named
                .iter()
                .find(|(n, _)| n == token)
                .unwrap_or_else(|| panic!("{}: missing {token}", scheme.id))
                .1;
            assert_eq!(
                [got.r(), got.g(), got.b()],
                *rgb,
                "{}: {token} drifted",
                scheme.name
            );
        }
        assert_eq!(p.band_hover, p.hovered_fill, "{}: band_hover", scheme.name);
        assert_eq!(p.picked, p.raised, "{}: picked", scheme.name);
        assert_eq!(p.blue_mark, p.blue, "{}: blue_mark", scheme.name);
        assert_eq!(p.amber_mark, p.amber, "{}: amber_mark", scheme.name);
        assert_eq!(p.green_mark, p.green, "{}: green_mark", scheme.name);
        assert_eq!(p.red_mark, p.red, "{}: red_mark", scheme.name);
        assert_eq!(p.violet_mark, p.violet, "{}: violet_mark", scheme.name);
        assert_eq!(p.prwatch_mark, p.prwatch, "{}: prwatch_mark", scheme.name);
        assert_eq!(
            p.sessions_mark, p.sessions,
            "{}: sessions_mark",
            scheme.name
        );
        assert_eq!(p.shapes, theme::Shapes::DEFAULT, "{}: shapes", scheme.name);
        assert_eq!(p.brand, p.green, "{}: brand", scheme.name);
        assert_eq!(p.brand_edge, p.green, "{}: brand_edge", scheme.name);
        assert_eq!(p.focus, p.green, "{}: focus", scheme.name);
        assert_eq!(p.bar_line, p.chrome, "{}: bar_line", scheme.name);
        assert_eq!(p.top_strip, p.chrome, "{}: top_strip", scheme.name);
        assert_eq!(p.foot, p.chrome, "{}: foot", scheme.name);
        assert_eq!(p.card, p.head, "{}: card", scheme.name);
        assert_eq!(p.pane_head, p.head, "{}: pane_head", scheme.name);
        assert_eq!(p.face, p.raised, "{}: face", scheme.name);
        assert_eq!(p.main_fill, p.green, "{}: main_fill", scheme.name);
        assert_eq!(p.power_fill, p.red_wash, "{}: power_fill", scheme.name);
        assert_eq!(p.power_edge, p.red_edge, "{}: power_edge", scheme.name);
        assert_eq!(p.chip_fill, p.raised, "{}: chip_fill", scheme.name);
        assert_eq!(p.rail_ink, p.muted, "{}: rail_ink", scheme.name);
    }
}

#[test]
fn light_picked_rail_differs_from_side() {
    for scheme in Scheme::of_side(false) {
        let p = scheme.palette;
        let diff = (oklch_l(p.picked) - oklch_l(p.side)).abs();
        let bar_diff = (oklch_l(p.brand) - oklch_l(p.side)).abs();
        assert!(
            diff >= 3.0 || (p.shapes.picked_row == theme::PickedRow::Bar && bar_diff >= 20.0),
            "{}: |L(picked) - L(side)| is {diff:.2} (< 3.0)",
            scheme.name
        );
    }
}

#[test]
fn spring_matches_d2_values_and_shapes() {
    let spring = Scheme::pick("spring", false).palette;
    assert_eq!(spring.panel, theme::hex(0xffffff));
    assert_eq!(spring.bg, spring.panel);
    assert_eq!(spring.side, spring.panel);
    assert_eq!(spring.edge, theme::hex(0xd9e9e9));
    assert_eq!(spring.selected, theme::hex(0xebf1f4));
    assert_eq!(spring.brand, theme::hex(0x6db33f));
    assert_eq!(spring.brand_edge, theme::hex(0x4f941c));
    assert_eq!(spring.chip_fill, theme::hex(0x80ea6e));
    assert_eq!(spring.main_fill, theme::hex(0x191e1e));
    assert_eq!(spring.main_ink, theme::hex(0xffffff));
    assert_eq!(spring.main_hover, theme::hex(0x3b4545));
    assert_eq!(spring.foot, theme::hex(0xebf2f2));
    assert_eq!(spring.card, theme::hex(0xf4f8fa));
    assert_eq!(spring.top_strip, theme::hex(0x6db33f));
    assert_eq!(
        spring.shapes,
        theme::Shapes {
            picked_row: theme::PickedRow::Bar,
            head_line: theme::HeadLine::Bottom,
            head_bump: 2,
            bold_buttons: true,
            top_strip: theme::TopBarStrip::Accent,
            panel_head: theme::PanelHead::AccentTop,
            chosen_mark: theme::ChosenMark::TopLine,
            radio_ink: theme::RadioInk::Brand,
            dot_halo: false,
            chip_style: theme::ChipStyle::Solid,
            switch_knob: theme::SwitchKnob::White,
            line_parted: true,
        }
    );
    for scheme in Scheme::ALL.iter().filter(|s| s.id != "spring") {
        assert_eq!(
            scheme.palette.shapes,
            theme::Shapes::DEFAULT,
            "{}: non-Spring keeps default shapes",
            scheme.name
        );
    }
}

#[test]
fn marks_and_bar_dots_hold_three_to_one() {
    let mut short = vec![];
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for (mark_name, mark) in [
            ("blue_mark", p.blue_mark),
            ("amber_mark", p.amber_mark),
            ("green_mark", p.green_mark),
            ("red_mark", p.red_mark),
            ("violet_mark", p.violet_mark),
            ("prwatch_mark", p.prwatch_mark),
            ("sessions_mark", p.sessions_mark),
        ] {
            for (ground_name, ground) in [
                ("panel", p.panel),
                ("bg", p.bg),
                ("side", p.side),
                ("selected", p.selected),
                ("hover", p.hover),
            ] {
                if !scheme.dark && !matches!(ground_name, "panel" | "bg") {
                    continue;
                }
                let got = theme::contrast(mark, ground);
                if got < 3.0 {
                    short.push(format!(
                        "{}: {mark_name} on {ground_name} is {got:.2}:1 (< 3.0)",
                        scheme.name
                    ));
                }
            }
        }
        for (tone_name, tone) in [
            ("Plain", Tone::Plain),
            ("Muted", Tone::Muted),
            ("Blue", Tone::Blue),
            ("Amber", Tone::Amber),
            ("Green", Tone::Green),
            ("Red", Tone::Red),
        ] {
            for (bar_name, bar) in [("chrome", p.chrome), ("foot", p.foot)] {
                let got = theme::contrast(p.on_chrome_tone(tone), bar);
                if got < 3.0 {
                    short.push(format!(
                        "{}: bar dot {tone_name} on {bar_name} is {got:.2}:1 (< 3.0)",
                        scheme.name
                    ));
                }
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn light_hover_is_nearer_bg_than_selected() {
    for scheme in Scheme::of_side(false) {
        let p = scheme.palette;
        let hover_d = oklab_dist_100(p.hover, p.bg);
        let sel_d = oklab_dist_100(p.selected, p.bg);
        assert!(
            hover_d < sel_d,
            "{}: hover ({hover_d:.2}) must be nearer bg than selected ({sel_d:.2})",
            scheme.name
        );
    }
}

#[test]
fn light_muted_steps_under_text() {
    for scheme in Scheme::of_side(false) {
        let p = scheme.palette;
        let step = theme::apca_lc(p.text, p.bg).abs() - theme::apca_lc(p.muted, p.bg).abs();
        let least = if scheme.id == "gruvboxlight" {
            5.0
        } else {
            10.0
        };
        assert!(
            step >= least,
            "{}: muted step under text is {step:.2} Lc (< {least})",
            scheme.name
        );
    }
}

#[test]
fn apca_lc_matches_apca_w3_reference_pairs() {
    let dark_on_light = theme::apca_lc(Color32::BLACK, Color32::WHITE);
    assert!(
        (dark_on_light - 106.04).abs() < 0.1,
        "black on white: got {dark_on_light:.2}"
    );
    let light_on_dark = theme::apca_lc(Color32::WHITE, Color32::BLACK);
    assert!(
        (light_on_dark - (-107.88)).abs() < 0.1,
        "white on black: got {light_on_dark:.2}"
    );
    assert_eq!(theme::apca_lc(Color32::BLACK, Color32::BLACK), 0.0);
    assert_eq!(theme::apca_lc(Color32::WHITE, Color32::WHITE), 0.0);
    assert_eq!(
        theme::apca_lc(theme::hex(0x23292d), theme::hex(0x23292d)),
        0.0
    );
}

#[test]
fn dark_themes_meet_tiered_apca_floors_and_separation() {
    let mut short = vec![];
    for scheme in Scheme::of_side(true) {
        let p = scheme.palette;
        for (ground_name, ground) in [("bg", p.bg), ("panel", p.panel)] {
            let text_lc = theme::apca_lc(p.text, ground);
            let muted_lc = theme::apca_lc(p.muted, ground);
            let faint_lc = theme::apca_lc(p.faint, ground);
            let text_abs = text_lc.abs();
            let muted_abs = muted_lc.abs();
            let faint_abs = faint_lc.abs();
            if text_lc >= 0.0 || text_abs < 75.0 {
                short.push(format!(
                    "{}: text on {ground_name} is {text_lc:.2} Lc (need <= -75.0)",
                    scheme.name
                ));
            }
            if muted_lc >= 0.0 || muted_abs < 60.0 {
                short.push(format!(
                    "{}: muted on {ground_name} is {muted_lc:.2} Lc (need <= -60.0)",
                    scheme.name
                ));
            }
            if faint_lc >= 0.0 || faint_abs < 48.0 {
                short.push(format!(
                    "{}: faint on {ground_name} is {faint_lc:.2} Lc (need <= -48.0)",
                    scheme.name
                ));
            }
            if text_abs <= muted_abs {
                short.push(format!(
                    "{}: text ({text_abs:.2}) must exceed muted ({muted_abs:.2}) on {ground_name}",
                    scheme.name
                ));
            }
            if muted_abs - faint_abs < 5.0 {
                short.push(format!(
                    "{}: muted ({muted_abs:.2}) - faint ({faint_abs:.2}) on {ground_name} is {:.2} (< 5.0)",
                    scheme.name,
                    muted_abs - faint_abs
                ));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn a_pills_words_read_on_its_own_ground_in_every_theme() {
    let mut short = vec![];
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for tone in [
            Tone::Plain,
            Tone::Muted,
            Tone::Blue,
            Tone::Amber,
            Tone::Green,
            Tone::Red,
        ] {
            let ink = tone.colour(p);
            let got = theme::contrast(ink, p.pill_ground(ink, theme::PILL_WASH));
            if got < 4.5 {
                short.push(format!("{}: {tone:?} is {got:.2}:1", scheme.name));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn words_on_a_card_and_on_a_hovered_row_read_in_every_theme() {
    let mut short = vec![];
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for (ground, under) in [("card", p.card), ("hover", p.hover)] {
            for (name, ink) in [
                ("text", p.text),
                ("muted", p.muted),
                ("faint", p.faint),
                ("blue", p.blue),
                ("amber", p.amber),
                ("green", p.green),
                ("red", p.red),
            ] {
                let got = theme::contrast(ink, under);
                if got < 4.5 {
                    short.push(format!("{}: {name} on {ground} is {got:.2}:1", scheme.name));
                }
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn light_themes_use_bright_amber_mark_soft_guide_and_panel_derived_raised_edge() {
    let expected = [
        ("light", theme::hex(0xd17300), theme::hex(0x878a91)),
        ("githublight", theme::hex(0xcb6e00), theme::hex(0x848b91)),
        ("spring", theme::hex(0xd17300), theme::hex(0x859090)),
        ("gruvboxlight", theme::hex(0xc66900), theme::hex(0x8a7f6d)),
        ("latte", theme::hex(0xc56800), theme::hex(0x808395)),
        (
            "oceanbreezelight",
            theme::hex(0xcc6f00),
            theme::hex(0x778ca0),
        ),
    ];
    for (id, want_amber, want_edge) in expected {
        let p = Scheme::pick(id, false).palette;
        assert_eq!(p.amber_mark, want_amber, "{id}: amber_mark");
        assert_eq!(p.raised_edge, want_edge, "{id}: raised_edge");
        for (ground_name, ground) in [("panel", p.panel), ("bg", p.bg)] {
            assert!(
                theme::contrast(p.amber_mark, ground) >= 3.0,
                "{id}: amber_mark on {ground_name}"
            );
            let guide_c = theme::contrast(p.guide, ground);
            assert!(
                guide_c < 2.5,
                "{id}: guide on {ground_name} must stay soft (< 2.5:1), got {guide_c:.2}"
            );
            assert_ne!(p.guide, ground, "{id}: guide != {ground_name}");
        }
        for (ground_name, ground) in [("panel", p.panel), ("bg", p.bg), ("card", p.card)] {
            assert!(
                theme::contrast(p.raised_edge, ground) >= 3.05,
                "{id}: raised_edge on {ground_name}"
            );
        }
        assert_eq!(p.mark(p.builds), p.blue_mark, "{id}: mark(builds)");
    }
    assert_eq!(
        Scheme::pick("spring", false).palette.guide,
        theme::hex(0xa3b3b1)
    );
    for scheme in Scheme::of_side(true) {
        let p = scheme.palette;
        assert_eq!(p.mark(p.builds), p.builds, "{}: mark(builds)", scheme.id);
    }
}

#[test]
fn disabled_tokens_stay_recessed_under_enabled_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for (ground_name, ground) in [("bg", p.bg), ("panel", p.panel)] {
            let edge_c = theme::contrast(p.edge, ground);
            let raised_edge_c = theme::contrast(p.raised_edge, ground);
            assert!(
                edge_c < raised_edge_c,
                "{}: edge on {ground_name} ({edge_c:.2}) must stay below raised_edge ({raised_edge_c:.2})",
                scheme.name
            );
            let dim_c = theme::contrast(p.dim, ground);
            let faint_c = theme::contrast(p.faint, ground);
            let text_c = theme::contrast(p.text, ground);
            assert!(
                dim_c > 1.5,
                "{}: dim on {ground_name} ({dim_c:.2}) stays readable on glance (> 1.5:1)",
                scheme.name
            );
            assert!(
                dim_c < faint_c,
                "{}: dim on {ground_name} ({dim_c:.2}) must stay dimmer than faint ({faint_c:.2})",
                scheme.name
            );
            assert!(
                dim_c < text_c,
                "{}: dim on {ground_name} ({dim_c:.2}) must stay dimmer than text ({text_c:.2})",
                scheme.name
            );
        }
    }
}

#[test]
fn main_button_focus_ring_and_chrome_contrast_hold_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        assert!(
            theme::contrast(p.main_ink, p.main_fill) >= 3.0,
            "{}: main_ink on main_fill",
            scheme.name
        );
        assert!(
            theme::contrast(p.main_ink, p.main_hover) >= 3.0,
            "{}: main_ink on main_hover",
            scheme.name
        );
        let fill_ok = theme::contrast(p.main_fill, p.chrome) >= 3.0;
        let edge_ok = theme::contrast(p.on_chrome, p.chrome) >= 3.0;
        assert!(
            fill_ok || edge_ok,
            "{}: main_button needs >= 3:1 contrast on chrome",
            scheme.name
        );
    }
}

#[test]
fn light_power_edge_holds_three_to_one_against_surfaces() {
    for scheme in Scheme::of_side(false) {
        let p = scheme.palette;
        for (name, ground) in [("panel", p.panel), ("bg", p.bg)] {
            let got = theme::contrast(p.power_edge, ground);
            assert!(
                got >= 3.0,
                "{}: power_edge on {name} is {got:.2}:1 (< 3.0)",
                scheme.name
            );
        }
        let chrome_ok = if p.on_chrome == p.text {
            theme::contrast(p.power_edge, p.chrome) >= 3.0
        } else {
            theme::contrast(p.power_fill, p.chrome) >= 3.0
        };
        assert!(
            chrome_ok,
            "{}: power control needs >= 3:1 contrast on chrome",
            scheme.name
        );
    }
}

#[test]
fn hovered_pill_words_read_in_every_theme() {
    let mut short = vec![];
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for tone in [
            Tone::Plain,
            Tone::Muted,
            Tone::Blue,
            Tone::Amber,
            Tone::Green,
            Tone::Red,
            Tone::Violet,
            Tone::Teal,
        ] {
            let ink = tone.colour(p);
            let got = theme::contrast(ink, p.pill_ground(ink, theme::PILL_HOVER_WASH));
            if got < 4.5 {
                short.push(format!(
                    "{}: hovered {tone:?} is {got:.2}:1 (< 4.5)",
                    scheme.name
                ));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn selection_stroke_reads_on_selection_fill_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let ctx = egui::Context::default();
        theme::install(&ctx, p);
        let sel = ctx.global_style().visuals.selection;
        assert_eq!(
            sel.stroke.color, p.text,
            "{}: selection stroke",
            scheme.name
        );
        for (name, ground) in [("bg", p.bg), ("panel", p.panel)] {
            let got = theme::contrast(sel.stroke.color, theme::over(sel.bg_fill, ground));
            assert!(
                got >= 4.5,
                "{}: selection ink on {name} is {got:.2}:1 (< 4.5)",
                scheme.name
            );
        }
    }
}

#[test]
fn amber_badge_and_chart_washes_hold_contrast_in_every_theme() {
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        let fill = p.pill_ground(p.amber, theme::PILL_WASH);
        assert_eq!(fill.a(), 255, "{}: amber badge fill is opaque", scheme.name);
        let got = theme::contrast(p.amber, theme::over(fill, p.side));
        assert!(
            got >= 4.5,
            "{}: amber badge on side is {got:.2}:1 (< 4.5)",
            scheme.name
        );
        assert_ne!(
            theme::over(theme::day_hover(p), p.bg),
            p.bg,
            "{}: day_hover differs from bg",
            scheme.name
        );
        assert_ne!(
            theme::over(theme::quiet_band(p), p.bg),
            p.bg,
            "{}: quiet_band differs from bg",
            scheme.name
        );
        for (name, ground) in [("panel", p.panel), ("bg", p.bg)] {
            assert!(
                theme::contrast(p.raised_edge, ground) >= 3.0,
                "{}: pill_face border on {name}",
                scheme.name
            );
            assert!(
                theme::contrast(p.brand_edge, ground) >= 3.0,
                "{}: green_face border on {name}",
                scheme.name
            );
        }
    }
}

#[test]
fn text_ink_maps_every_mark_to_readable_ink_in_every_theme() {
    let mut short = vec![];
    for scheme in Scheme::ALL {
        let p = scheme.palette;
        for (name, mark, want) in [
            ("blue_mark", p.blue_mark, p.blue),
            ("amber_mark", p.amber_mark, p.amber),
            ("green_mark", p.green_mark, p.green),
            ("red_mark", p.red_mark, p.red),
            ("violet_mark", p.violet_mark, p.violet),
            ("prwatch_mark", p.prwatch_mark, p.prwatch),
            ("sessions_mark", p.sessions_mark, p.sessions),
        ] {
            let ink = p.text_ink(mark);
            assert_eq!(ink, want, "{}: text_ink({name})", scheme.name);
            for (ground_name, ground) in [("bg", p.bg), ("raised", p.raised)] {
                let got = theme::contrast(ink, ground);
                if got < 4.5 {
                    short.push(format!(
                        "{}: text_ink({name}) on {ground_name} is {got:.2}:1 (< 4.5:1)",
                        scheme.name
                    ));
                }
            }
        }
        assert_eq!(
            p.text_ink(p.muted),
            p.muted,
            "{}: non-mark colour passes through",
            scheme.name
        );
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}
