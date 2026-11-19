// Every colour and size of the window, in one place. The colours are the picture's "Spring Night" theme
// (~/.pr-watch-dev/mockups/app-frame-2); the sizes are the devboard's: dense 22 px rows, flat buttons, radius 3.
// Nothing else in this crate names a colour or a size.
use crate::fonts;
use eframe::egui::{self, Color32, Context, CornerRadius, FontId, Stroke, TextStyle, Theme};

// Surfaces, darkest to lightest: the chrome (top bar, status bar), the icon bar and sidebar, the list.
pub const CHROME: Color32 = Color32::from_rgb(0x12, 0x14, 0x17);
pub const SIDE: Color32 = Color32::from_rgb(0x16, 0x19, 0x1d);
pub const BG: Color32 = Color32::from_rgb(0x1b, 0x1f, 0x23);
pub const HEAD: Color32 = Color32::from_rgb(0x21, 0x26, 0x2a); // a group's header
pub const PANEL: Color32 = Color32::from_rgb(0x23, 0x29, 0x2d); // a menu, a popup
pub const RAISED: Color32 = Color32::from_rgb(0x2b, 0x32, 0x37); // a button, a switch track
pub const EDGE: Color32 = Color32::from_rgb(0x2c, 0x33, 0x37); // the line between two surfaces
pub const HAIR: Color32 = Color32::from_rgb(0x30, 0x38, 0x3c); // the line between two rows
pub const SELECTED: Color32 = Color32::from_rgb(0x2d, 0x3e, 0x2f); // the picked row
pub const HOVER: Color32 = Color32::from_rgb(0x26, 0x2b, 0x2f); // a row under the pointer

// Text
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xed, 0xed);
pub const MUTED: Color32 = Color32::from_rgb(0xa2, 0xad, 0xb0);
pub const FAINT: Color32 = Color32::from_rgb(0x7c, 0x86, 0x89);

// State colours
pub const BLUE: Color32 = Color32::from_rgb(0x6c, 0xb8, 0xff);
pub const AMBER: Color32 = Color32::from_rgb(0xf0, 0xb9, 0x5a);
pub const GREEN: Color32 = Color32::from_rgb(0x86, 0xd6, 0x6a);
pub const RED: Color32 = Color32::from_rgb(0xff, 0x8a, 0x80);
pub const ON_GREEN: Color32 = Color32::from_rgb(0x0d, 0x1a, 0x08); // text on a filled green
pub const GREEN_WASH: Color32 = Color32::from_rgb(0x28, 0x3d, 0x2a); // the Check now button
pub const GREEN_EDGE: Color32 = Color32::from_rgb(0x3a, 0x5a, 0x3a);
pub const BLUE_WASH: Color32 = Color32::from_rgb(0x1f, 0x33, 0x45); // the Stages chip
pub const BLUE_EDGE: Color32 = Color32::from_rgb(0x2f, 0x52, 0x72);
pub const RED_WASH: Color32 = Color32::from_rgb(0x3b, 0x1c, 0x1b); // the power button
pub const RED_EDGE: Color32 = Color32::from_rgb(0x8a, 0x4a, 0x47);

// Sizes (points)
pub const ROW: f32 = 22.0; // a list row, a control
pub const HEAD_ROW: f32 = 24.0; // a group's header
pub const BAR: f32 = 34.0; // the top bar
pub const STATUS: f32 = 24.0; // the status bar
pub const ACTS: f32 = 40.0; // the icon bar's width
pub const TAB_BAR: f32 = 26.0;
pub const RADIUS: u8 = 3;
pub const BODY: f32 = 13.0;
pub const TITLE: f32 = 15.0; // the detail pane's title
pub const ICON: f32 = 15.0;
pub const CARET: f32 = 16.0; // the fold arrow's box
pub const PAD: f32 = 8.0; // the side padding of a row

/// What a mark or a state text says, and so its colour
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Muted,
    Blue,
    Amber,
    Green,
    Red,
}

impl Tone {
    pub fn colour(self) -> Color32 {
        match self {
            Tone::Plain => TEXT,
            Tone::Muted => MUTED,
            Tone::Blue => BLUE,
            Tone::Amber => AMBER,
            Tone::Green => GREEN,
            Tone::Red => RED,
        }
    }
}

pub fn corner() -> CornerRadius {
    CornerRadius::same(RADIUS)
}

/// The window's style: dark, flat, dense. Set once at start.
pub fn install(ctx: &Context) {
    fonts::install(ctx);
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |s| {
        s.text_styles = [
            (TextStyle::Small, fonts::regular(BODY)),
            (TextStyle::Body, fonts::regular(BODY)),
            (TextStyle::Button, fonts::regular(BODY)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
            (TextStyle::Heading, fonts::semibold(TITLE)),
        ]
        .into();
        s.animation_time = 0.1;
        s.interaction.selectable_labels = false; // a label that can be selected steals clicks from its row
        s.spacing.item_spacing = egui::vec2(6.0, 3.0);
        s.spacing.button_padding = egui::vec2(8.0, 2.0);
        s.spacing.interact_size = egui::vec2(ROW, ROW);
        s.spacing.menu_margin = egui::Margin::same(4);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.kinetic.rubber_band = false;

        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.extreme_bg_color = CHROME; // egui_tiles paints its tab bar with this
        v.faint_bg_color = HEAD;
        v.window_stroke = Stroke::new(1.0, HAIR);
        v.menu_corner_radius = corner();
        v.window_corner_radius = corner();
        v.hyperlink_color = BLUE;
        v.override_text_color = Some(TEXT);
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x86, 0xd6, 0x6a, 60);
        v.selection.stroke = Stroke::new(1.0, GREEN);
        v.indent_has_left_vline = false;

        let state = |bg: Color32, edge: Color32| egui::style::WidgetVisuals {
            bg_fill: bg,
            weak_bg_fill: bg,
            bg_stroke: Stroke::new(1.0, edge),
            corner_radius: corner(),
            fg_stroke: Stroke::new(1.0, TEXT),
            expansion: 0.0,
        };
        let w = &mut v.widgets;
        w.noninteractive = state(BG, HAIR);
        w.inactive = state(RAISED, Color32::TRANSPARENT); // flat: no edge until the pointer is on it
        w.hovered = state(Color32::from_rgb(0x34, 0x3c, 0x42), HAIR);
        w.active = state(Color32::from_rgb(0x3c, 0x45, 0x4b), HAIR);
        w.open = state(RAISED, HAIR);
    });
}
