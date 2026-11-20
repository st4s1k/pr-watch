// The board's look, set once for the whole window (the maintainer, 2026-10-29: "make it as good looking and modern
// as possible, and use existing components for consistency and a natural feel"): graphite surfaces, the system's
// own type (fonts.rs), and colour kept for state. Every part takes its look from here (parts.rs, controls.rs,
// tables.rs); none sets its own colours or sizes.
use crate::fonts::SEMIBOLD;
use eframe::egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, Theme,
};

// Surfaces: the board is one surface, the window and every section on it the same colour (the maintainer, 2026-10-30,
// on the first tight mock: the cards "look like windows inside some environment"). A table's column names and its
// stripes sit a step above it, a control above them (each a step apart, so the structure shows without a shadow), and
// the hairlines between the sections. The same graphite hue as before, stepped further apart (the maintainer,
// 2026-10-29: "things are not clearly separated, blend together")
pub const SURFACE: Color32 = Color32::from_rgb(0x1b, 0x1e, 0x25);
pub const COLUMNS: Color32 = Color32::from_rgb(0x24, 0x29, 0x33);
pub const STRIPE: Color32 = Color32::from_rgb(0x21, 0x25, 0x2e);
pub const RAISED: Color32 = Color32::from_rgb(0x2f, 0x35, 0x41);
pub const LINE: Color32 = Color32::from_rgb(0x40, 0x48, 0x57);
pub const RAISED_EDGE: Color32 = Color32::from_rgb(0x45, 0x4d, 0x5d); // the edge of a framed button at rest

// Text: the words, what explains them, what only places them. On the board's surface they read at 13.7, 7.1 and 5.8
// to 1, more than the least small text may have (4.5 to 1, WCAG AA)
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xe9, 0xee);
pub const TEXT2: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb6);
pub const TEXT3: Color32 = Color32::from_rgb(0x92, 0x99, 0xa9);
/// A count of 0 and its word: meant to recede, dimmer than TEXT3 (about 3 to 1 on SURFACE, on purpose below AA)
pub const DIM: Color32 = Color32::from_rgb(0x63, 0x6a, 0x78);

// State, the terminal board's hues (it was devboard/hooks/palette.ts) set to one lightness
/// The space between two widgets, and the box a part's mark stands in (a table sets the gap for its cells)
pub const GAP: egui::Vec2 = egui::vec2(6.0, 3.0);
pub const MARK_BOX: f32 = 16.0;
pub const ICON_BOX: f32 = 16.0; // the size of a button's icon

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
    /// Not now: the teal of the release tag "Not in the next release"
    Later,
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
            Tone::Later => PRWATCH,
        }
    }

    /// The colour as a quiet fill behind words in it
    pub fn wash(self, how_much: f32) -> Color32 {
        self.colour().gamma_multiply(how_much)
    }
}

// The type scale (points): one size, as IntelliJ and Blender set theirs (the maintainer, 2026-10-29: "this devboard is
// not web UI ... it is a technical instrument"). A note is the body's size in a dimmer colour, a title the body's size
// in semibold, a figure the same: no extra-small text, no display sizes. The names stay so a call says what its words are.
pub const BODY: f32 = 13.0;
pub const SMALL: f32 = BODY;
pub const TITLE: f32 = BODY;
pub const LANE: f32 = BODY;
/// A heading in an item's Markdown (a card's title is `TITLE`): one step over the body so a heading still reads as one
pub const HEADING: f32 = 15.0;

/// A font of the scale, regular
pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// A font of the scale, semibold (the system font's own weight, fonts.rs)
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

// Corners, by how big a thing is: a callout or a popup, a control, a mark. Small and square-ish, as an instrument's
// panels. A section has none: it has no frame
pub const CARD_CORNER: u8 = 4;
pub const CONTROL_CORNER: u8 = 3;
pub const PILL_CORNER: u8 = 3;

/// The height of every control and of a table row, the width of a quiet icon button (a 16 pt icon in it)
pub const CONTROL_HIGH: f32 = 22.0;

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
            (TextStyle::Heading, semibold(HEADING)),
        ]
        .into();
        s.animation_time = 0.14;
        // words are read here, not copied: a label that can be selected takes the pointer from the row under it (the
        // text cursor, and no row lit; the maintainer, 2026-10-29, on the first round-3 window)
        s.interaction.selectable_labels = false;

        let sp = &mut s.spacing;
        sp.item_spacing = GAP;
        sp.button_padding = egui::vec2(7.0, 2.0);
        sp.interact_size = egui::vec2(CONTROL_HIGH, CONTROL_HIGH);
        sp.indent = 14.0;
        sp.icon_width = 14.0;
        sp.icon_width_inner = 8.0;
        sp.icon_spacing = 5.0;
        sp.combo_height = 280.0;
        sp.menu_margin = egui::Margin::same(4);
        sp.window_margin = egui::Margin::same(8);
        sp.tooltip_width = 460.0;
        sp.scroll = egui::style::ScrollStyle::floating();
        sp.scroll.kinetic.rubber_band = false; // the first live window: "overscroll has this weird effect"

        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = SURFACE;
        v.window_fill = RAISED;
        v.extreme_bg_color = RAISED; // a progress bar's track
        v.faint_bg_color = STRIPE; // a striped row of a table or a grid
        v.code_bg_color = RAISED;
        v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x4d, 0x56, 0x68));
        v.window_corner_radius = CornerRadius::same(CARD_CORNER);
        v.menu_corner_radius = CornerRadius::same(CONTROL_CORNER);
        v.window_shadow = Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(130),
        };
        v.popup_shadow = Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(110),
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
        // a button has no fill and no edge at rest, as the dropdowns (the maintainer, 2026-11-14: "I don't like the background"); the pointer gives it a faint fill
        w.inactive = state(RAISED, Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT);
        // a table row under the pointer takes `bg_fill`: a step above the card, no more
        w.hovered = state(
            Color32::from_rgb(0x30, 0x37, 0x47),
            Color32::from_rgb(0x30, 0x37, 0x47),
            Color32::TRANSPARENT,
            TEXT,
        );
        w.active = state(
            Color32::from_rgb(0x38, 0x40, 0x52),
            Color32::from_rgb(0x44, 0x4c, 0x5e),
            Color32::TRANSPARENT,
            Color32::WHITE,
        );
        w.open = state(RAISED, RAISED, LINE, TEXT);
    });
}
