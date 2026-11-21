// Every colour and the shared sizes of the toolkit, in one place. The colours are one `Palette`, a set of design tokens
// that every widget reads through `tokens` (the layout Rerun's re_ui uses); the sizes are the devboard's: dense 22 px
// rows, flat buttons, radius 3. Nothing else in the toolkit or the window names a colour. A size in a layout call is raw
// in the files of `KEPT` in `tests/rules.rs` and falls from there; the rule test counts the calls it lists, not every number.
use egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Id, Stroke, TextStyle, Theme,
};

/// One theme's colours. Each field is one token; a widget never names a colour of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    // Surfaces, darkest to lightest: the chrome (top bar, status bar), the icon bar and sidebar, the list.
    pub chrome: Color32,
    pub side: Color32,
    pub bg: Color32,
    pub head: Color32,     // a group's header
    pub panel: Color32,    // a menu, a popup
    pub raised: Color32,   // a button, a switch track
    pub edge: Color32,     // the line between two surfaces
    pub hair: Color32,     // the line between two rows
    pub selected: Color32, // the picked row
    pub hover: Color32,    // a row under the pointer
    // Text
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    // State colours
    pub blue: Color32,
    pub amber: Color32,
    pub green: Color32,
    pub red: Color32,
    pub on_green: Color32,   // text on a filled green
    pub green_wash: Color32, // the Check now button
    pub green_edge: Color32,
    pub blue_wash: Color32, // the Stages chip
    pub blue_edge: Color32,
    pub red_wash: Color32, // the power button
    pub red_edge: Color32,
    // A button's fills under the pointer and while pressed
    pub hovered_fill: Color32,
    pub active_fill: Color32,
    pub knob: Color32, // a switch's knob
}

/// Spring dark of the list in the egui window's themes; our own. The picture's "Spring Night" (app-frame-2).
pub const SPRING_NIGHT: Palette = Palette {
    chrome: Color32::from_rgb(0x12, 0x14, 0x17),
    side: Color32::from_rgb(0x16, 0x19, 0x1d),
    bg: Color32::from_rgb(0x1b, 0x1f, 0x23),
    head: Color32::from_rgb(0x21, 0x26, 0x2a),
    panel: Color32::from_rgb(0x23, 0x29, 0x2d),
    raised: Color32::from_rgb(0x2b, 0x32, 0x37),
    edge: Color32::from_rgb(0x2c, 0x33, 0x37),
    hair: Color32::from_rgb(0x30, 0x38, 0x3c),
    selected: Color32::from_rgb(0x2d, 0x3e, 0x2f),
    hover: Color32::from_rgb(0x26, 0x2b, 0x2f),
    text: Color32::from_rgb(0xe8, 0xed, 0xed),
    muted: Color32::from_rgb(0xa2, 0xad, 0xb0),
    faint: Color32::from_rgb(0x7c, 0x86, 0x89),
    blue: Color32::from_rgb(0x6c, 0xb8, 0xff),
    amber: Color32::from_rgb(0xf0, 0xb9, 0x5a),
    green: Color32::from_rgb(0x86, 0xd6, 0x6a),
    red: Color32::from_rgb(0xff, 0x8a, 0x80),
    on_green: Color32::from_rgb(0x0d, 0x1a, 0x08),
    green_wash: Color32::from_rgb(0x28, 0x3d, 0x2a),
    green_edge: Color32::from_rgb(0x3a, 0x5a, 0x3a),
    blue_wash: Color32::from_rgb(0x1f, 0x33, 0x45),
    blue_edge: Color32::from_rgb(0x2f, 0x52, 0x72),
    red_wash: Color32::from_rgb(0x3b, 0x1c, 0x1b),
    red_edge: Color32::from_rgb(0x8a, 0x4a, 0x47),
    hovered_fill: Color32::from_rgb(0x34, 0x3c, 0x42),
    active_fill: Color32::from_rgb(0x3c, 0x45, 0x4b),
    knob: Color32::from_rgb(0xff, 0xff, 0xff),
};

impl Palette {
    /// Every token with its name, once each: what the UI kit lists and the tests check.
    pub fn named(&self) -> Vec<(&'static str, Color32)> {
        vec![
            ("chrome", self.chrome),
            ("side", self.side),
            ("bg", self.bg),
            ("head", self.head),
            ("panel", self.panel),
            ("raised", self.raised),
            ("edge", self.edge),
            ("hair", self.hair),
            ("selected", self.selected),
            ("hover", self.hover),
            ("text", self.text),
            ("muted", self.muted),
            ("faint", self.faint),
            ("blue", self.blue),
            ("amber", self.amber),
            ("green", self.green),
            ("red", self.red),
            ("on_green", self.on_green),
            ("green_wash", self.green_wash),
            ("green_edge", self.green_edge),
            ("blue_wash", self.blue_wash),
            ("blue_edge", self.blue_edge),
            ("red_wash", self.red_wash),
            ("red_edge", self.red_edge),
            ("hovered_fill", self.hovered_fill),
            ("active_fill", self.active_fill),
            ("knob", self.knob),
        ]
    }
}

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

/// The font family of the semibold cut; the window registers it with its fonts.
pub const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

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
    pub fn colour(self, t: &Palette) -> Color32 {
        match self {
            Tone::Plain => t.text,
            Tone::Muted => t.muted,
            Tone::Blue => t.blue,
            Tone::Amber => t.amber,
            Tone::Green => t.green,
            Tone::Red => t.red,
        }
    }
}

pub fn corner() -> CornerRadius {
    CornerRadius::same(RADIUS)
}

/// Where the installed palette is kept in the context
fn palette_id() -> Id {
    Id::unique("prw palette")
}

/// The installed palette: what every widget reads its colours from. Spring Night until one is installed.
pub fn tokens(ctx: &Context) -> &'static Palette {
    ctx.data(|d| d.get_temp::<&'static Palette>(palette_id()))
        .unwrap_or(&SPRING_NIGHT)
}

/// The style of a palette: dark, flat, dense. Set once at start; the fonts are the window's own.
pub fn install(ctx: &Context, palette: &'static Palette) {
    let p = palette;
    ctx.data_mut(|d| d.insert_temp(palette_id(), palette));
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |s| {
        s.text_styles = [
            (TextStyle::Small, regular(BODY)),
            (TextStyle::Body, regular(BODY)),
            (TextStyle::Button, regular(BODY)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
            (TextStyle::Heading, semibold(TITLE)),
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
        v.panel_fill = p.bg;
        v.window_fill = p.panel;
        v.extreme_bg_color = p.chrome; // egui_tiles paints its tab bar with this
        v.faint_bg_color = p.head;
        v.window_stroke = Stroke::new(1.0, p.hair);
        v.menu_corner_radius = corner();
        v.window_corner_radius = corner();
        v.hyperlink_color = p.blue;
        v.override_text_color = Some(p.text);
        v.weak_text_color = Some(p.muted);
        v.selection.bg_fill =
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 60);
        v.selection.stroke = Stroke::new(1.0, p.green);
        v.indent_has_left_vline = false;

        let state = |bg: Color32, edge: Color32| egui::style::WidgetVisuals {
            bg_fill: bg,
            weak_bg_fill: bg,
            bg_stroke: Stroke::new(1.0, edge),
            corner_radius: corner(),
            fg_stroke: Stroke::new(1.0, p.text),
            expansion: 0.0,
        };
        let w = &mut v.widgets;
        w.noninteractive = state(p.bg, p.hair);
        w.inactive = state(p.raised, Color32::TRANSPARENT); // flat: no edge until the pointer is on it
        w.hovered = state(p.hovered_fill, p.hair);
        w.active = state(p.active_fill, p.hair);
        w.open = state(p.raised, p.hair);
    });
}
