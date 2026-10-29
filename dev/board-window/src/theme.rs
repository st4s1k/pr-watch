// The board's look, set once for the whole window (the maintainer, 2026-10-29: "make it as good looking and modern
// as possible, and use existing components for consistency and a natural feel"): graphite surfaces, the system's
// own type (fonts.rs), and colour kept for state. Every part takes its look from here (parts.rs, controls.rs,
// tables.rs); none sets its own colours or sizes.
use crate::fonts::{DISPLAY, SEMIBOLD};
use eframe::egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, Theme,
};

// Surfaces, from the window up
pub const BG: Color32 = Color32::from_rgb(0x15, 0x17, 0x1c);
pub const SURFACE: Color32 = Color32::from_rgb(0x1c, 0x1f, 0x26);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x2a, 0x33);
pub const LINE: Color32 = Color32::from_rgb(0x2b, 0x30, 0x3b);

// Text: the words, what explains them, what only places them. On a card they read at 13.6, 7 and 4.5 to 1, the third
// the least small text may have (WCAG AA)
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xe9, 0xee);
pub const TEXT2: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb6);
pub const TEXT3: Color32 = Color32::from_rgb(0x7f, 0x86, 0x96);

// State, the terminal board's hues (devboard/hooks/palette.ts) set to one lightness
pub const ACCENT: Color32 = Color32::from_rgb(0x93, 0xa5, 0xff); // what you can act on, and what runs
pub const GREEN: Color32 = Color32::from_rgb(0x5e, 0xc9, 0x86);
pub const AMBER: Color32 = Color32::from_rgb(0xf0, 0xb4, 0x4c);
pub const RED: Color32 = Color32::from_rgb(0xf2, 0x73, 0x80);
pub const VIOLET: Color32 = Color32::from_rgb(0xa8, 0x8c, 0xff);
pub const BUILDS: Color32 = Color32::from_rgb(0x5a, 0x9b, 0xf2); // who used what, on the chart
pub const PRWATCH: Color32 = Color32::from_rgb(0x46, 0xc4, 0xd8);
pub const SESSIONS: Color32 = Color32::from_rgb(0xf0, 0x89, 0x61); // your own sessions: the terminal board's orange

/// What a mark says, and so its colour
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Accent,
    Good,
    Warn,
    Bad,
    Vip,
}

impl Tone {
    pub fn colour(self) -> Color32 {
        match self {
            Tone::Plain => TEXT2,
            Tone::Accent => ACCENT,
            Tone::Good => GREEN,
            Tone::Warn => AMBER,
            Tone::Bad => RED,
            Tone::Vip => VIOLET,
        }
    }

    /// The colour as a quiet fill behind words in it
    pub fn wash(self, how_much: f32) -> Color32 {
        self.colour().gamma_multiply(how_much)
    }
}

// The type scale (points): small words, the body, a section's title, a lane's, a big number
pub const SMALL: f32 = 11.5;
pub const BODY: f32 = 13.0;
pub const TITLE: f32 = 14.0;
pub const LANE: f32 = 17.0;
pub const BIG: f32 = 24.0;

/// A font of the scale, regular
pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// A font of the scale, semibold (the system font's own weight, fonts.rs)
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

/// A big number: semibold, drawn at its display size
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY.into()))
}

// Corners, by how big a thing is: a card, a control, a mark
pub const CARD_CORNER: u8 = 10;
pub const CONTROL_CORNER: u8 = 6;
pub const PILL_CORNER: u8 = 9;

/// The window's style: dark always, one height for every control, no bounce past the edge, floating scroll bars, and
/// every widget's look in each of its states
pub fn style(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |s| {
        s.text_styles = [
            (TextStyle::Small, regular(SMALL)),
            (TextStyle::Body, regular(BODY)),
            (TextStyle::Button, regular(BODY)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
            (TextStyle::Heading, semibold(LANE)),
        ]
        .into();
        s.animation_time = 0.14;
        // words are read here, not copied: a label that can be selected takes the pointer from the row under it (the
        // text cursor, and no row lit; the maintainer, 2026-10-29, on the first round-3 window)
        s.interaction.selectable_labels = false;

        let sp = &mut s.spacing;
        sp.item_spacing = egui::vec2(8.0, 6.0);
        sp.button_padding = egui::vec2(10.0, 3.0);
        sp.interact_size = egui::vec2(28.0, 24.0);
        sp.indent = 18.0;
        sp.icon_width = 14.0;
        sp.icon_width_inner = 8.0;
        sp.icon_spacing = 6.0;
        sp.combo_height = 280.0;
        sp.menu_margin = egui::Margin::same(6);
        sp.window_margin = egui::Margin::same(14);
        sp.tooltip_width = 460.0;
        sp.scroll = egui::style::ScrollStyle::floating();
        sp.scroll.kinetic.rubber_band = false; // the first live window: "overscroll has this weird effect"

        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = RAISED;
        v.extreme_bg_color = RAISED; // a progress bar's track
        v.faint_bg_color = Color32::from_rgb(0x20, 0x23, 0x2b);
        v.code_bg_color = RAISED;
        v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x34, 0x3a, 0x47));
        v.window_corner_radius = CornerRadius::same(CARD_CORNER);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_shadow = Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(150),
        };
        v.popup_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(130),
        };
        v.hyperlink_color = ACCENT;
        v.warn_fg_color = AMBER;
        v.error_fg_color = RED;
        v.weak_text_color = Some(TEXT3);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x93, 0xa5, 0xff, 52);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.collapsing_header_frame = false;
        v.indent_has_left_vline = false;
        v.striped = false;
        v.image_loading_spinners = false;

        let state =
            |bg: Color32, weak: Color32, edge: Color32, fg: Color32| egui::style::WidgetVisuals {
                bg_fill: bg,
                weak_bg_fill: weak,
                bg_stroke: Stroke::new(1.0, edge),
                corner_radius: CornerRadius::same(CONTROL_CORNER),
                fg_stroke: Stroke::new(1.0, fg),
                expansion: 0.0, // nothing grows under the pointer
            };
        let w = &mut v.widgets;
        w.noninteractive = state(SURFACE, SURFACE, LINE, TEXT);
        w.inactive = state(RAISED, RAISED, Color32::TRANSPARENT, TEXT);
        // a table row under the pointer takes `bg_fill`: a step above the card, no more
        w.hovered = state(
            Color32::from_rgb(0x23, 0x27, 0x30),
            Color32::from_rgb(0x30, 0x35, 0x41),
            Color32::from_rgb(0x3b, 0x42, 0x51),
            TEXT,
        );
        w.active = state(
            Color32::from_rgb(0x2a, 0x2f, 0x3a),
            Color32::from_rgb(0x38, 0x3e, 0x4b),
            Color32::from_rgb(0x48, 0x50, 0x62),
            Color32::WHITE,
        );
        w.open = state(RAISED, RAISED, LINE, TEXT);
    });
}
