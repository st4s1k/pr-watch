// Every colour and the shared sizes of the toolkit, in one place. The colours are one `Palette`, a set of design tokens
// that every widget reads through `tokens` (the layout Rerun's re_ui uses); the sizes are the devboard's: dense 22 px
// rows, flat buttons, radius 3. Nothing else in the toolkit or the window names a colour. A size in a layout call is raw
// in the files of `KEPT` in `tests/rules.rs` and falls from there; the rule test counts the calls it lists, not every number.
use egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Id, Shadow, Stroke, TextStyle, Theme,
};

/// One theme's colours. Each field is one token; a widget never names a colour of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    // Surfaces, darkest to lightest: the chrome (top bar, status bar), the icon bar and sidebar, the list.
    pub chrome: Color32,
    pub side: Color32,
    pub bg: Color32,
    pub head: Color32,        // a group's header or a table's column strip
    pub stripe: Color32,      // a striped row of a table
    pub panel: Color32,       // a menu, a popup
    pub raised: Color32,      // a button, a switch track
    pub edge: Color32,        // the line between two surfaces
    pub hair: Color32,        // the line between two rows
    pub raised_edge: Color32, // the edge of a framed button at rest
    pub window_edge: Color32, // the edge of a popup or dialog window
    pub selected: Color32,    // the picked row
    pub hover: Color32,       // a row under the pointer
    // Text
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub dim: Color32, // a count of 0 and its word: meant to recede
    // State colours
    pub blue: Color32,
    pub amber: Color32,
    pub green: Color32,
    pub red: Color32,
    pub violet: Color32,
    pub builds: Color32,
    pub prwatch: Color32,
    pub sessions: Color32,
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
    pub active_weak: Color32,
    pub knob: Color32, // a switch's knob
}

/// Spring dark of the list in the egui window's themes; our own. The picture's "Spring Night" (app-frame-2).
pub const SPRING_NIGHT: Palette = Palette {
    chrome: Color32::from_rgb(0x12, 0x14, 0x17),
    side: Color32::from_rgb(0x16, 0x19, 0x1d),
    bg: Color32::from_rgb(0x1b, 0x1f, 0x23),
    head: Color32::from_rgb(0x21, 0x26, 0x2a),
    stripe: Color32::from_rgb(0x1e, 0x23, 0x27),
    panel: Color32::from_rgb(0x23, 0x29, 0x2d),
    raised: Color32::from_rgb(0x2b, 0x32, 0x37),
    edge: Color32::from_rgb(0x2c, 0x33, 0x37),
    hair: Color32::from_rgb(0x30, 0x38, 0x3c),
    raised_edge: Color32::from_rgb(0x3a, 0x43, 0x48),
    window_edge: Color32::from_rgb(0x30, 0x38, 0x3c),
    selected: Color32::from_rgb(0x2d, 0x3e, 0x2f),
    hover: Color32::from_rgb(0x26, 0x2b, 0x2f),
    text: Color32::from_rgb(0xe8, 0xed, 0xed),
    muted: Color32::from_rgb(0xa2, 0xad, 0xb0),
    faint: Color32::from_rgb(0x7c, 0x86, 0x89),
    dim: Color32::from_rgb(0x5e, 0x67, 0x6a),
    blue: Color32::from_rgb(0x6c, 0xb8, 0xff),
    amber: Color32::from_rgb(0xf0, 0xb9, 0x5a),
    green: Color32::from_rgb(0x86, 0xd6, 0x6a),
    red: Color32::from_rgb(0xff, 0x8a, 0x80),
    violet: Color32::from_rgb(0xa8, 0x8c, 0xff),
    builds: Color32::from_rgb(0x5a, 0x9b, 0xf2),
    prwatch: Color32::from_rgb(0x46, 0xc4, 0xd8),
    sessions: Color32::from_rgb(0xf0, 0x89, 0x61),
    on_green: Color32::from_rgb(0x0d, 0x1a, 0x08),
    green_wash: Color32::from_rgb(0x28, 0x3d, 0x2a),
    green_edge: Color32::from_rgb(0x3a, 0x5a, 0x3a),
    blue_wash: Color32::from_rgb(0x1f, 0x33, 0x45),
    blue_edge: Color32::from_rgb(0x2f, 0x52, 0x72),
    red_wash: Color32::from_rgb(0x3b, 0x1c, 0x1b),
    red_edge: Color32::from_rgb(0x8a, 0x4a, 0x47),
    hovered_fill: Color32::from_rgb(0x34, 0x3c, 0x42),
    active_fill: Color32::from_rgb(0x3c, 0x45, 0x4b),
    active_weak: Color32::from_rgb(0x3c, 0x45, 0x4b),
    knob: Color32::from_rgb(0xff, 0xff, 0xff),
};

/// The devboard's graphite palette: one surface, column strip and stripes a step up, colour kept for state.
pub const DEVBOARD: Palette = Palette {
    chrome: Color32::from_rgb(0x1b, 0x1e, 0x25),
    side: Color32::from_rgb(0x1b, 0x1e, 0x25),
    bg: Color32::from_rgb(0x1b, 0x1e, 0x25),
    head: Color32::from_rgb(0x24, 0x29, 0x33),
    stripe: Color32::from_rgb(0x21, 0x25, 0x2e),
    panel: Color32::from_rgb(0x2f, 0x35, 0x41),
    raised: Color32::from_rgb(0x2f, 0x35, 0x41),
    edge: Color32::from_rgb(0x40, 0x48, 0x57),
    hair: Color32::from_rgb(0x40, 0x48, 0x57),
    raised_edge: Color32::from_rgb(0x45, 0x4d, 0x5d),
    window_edge: Color32::from_rgb(0x4d, 0x56, 0x68),
    selected: Color32::from_rgb(0x38, 0x40, 0x52),
    hover: Color32::from_rgb(0x30, 0x37, 0x47),
    text: Color32::from_rgb(0xe7, 0xe9, 0xee),
    muted: Color32::from_rgb(0xa3, 0xa9, 0xb6),
    faint: Color32::from_rgb(0x92, 0x99, 0xa9),
    dim: Color32::from_rgb(0x63, 0x6a, 0x78),
    blue: Color32::from_rgb(0x93, 0xa5, 0xff),
    amber: Color32::from_rgb(0xf0, 0xb4, 0x4c),
    green: Color32::from_rgb(0x5e, 0xc9, 0x86),
    red: Color32::from_rgb(0xf2, 0x73, 0x80),
    violet: Color32::from_rgb(0xa8, 0x8c, 0xff),
    builds: Color32::from_rgb(0x5a, 0x9b, 0xf2),
    prwatch: Color32::from_rgb(0x46, 0xc4, 0xd8),
    sessions: Color32::from_rgb(0xf0, 0x89, 0x61),
    on_green: Color32::from_rgb(0x0d, 0x1a, 0x08),
    green_wash: Color32::from_rgb(0x23, 0x37, 0x32),
    green_edge: Color32::from_rgb(0x35, 0x58, 0x48),
    blue_wash: Color32::from_rgb(0x26, 0x2e, 0x47),
    blue_edge: Color32::from_rgb(0x41, 0x4f, 0x7a),
    red_wash: Color32::from_rgb(0x3e, 0x23, 0x2b),
    red_edge: Color32::from_rgb(0x8a, 0x48, 0x52),
    hovered_fill: Color32::from_rgb(0x30, 0x37, 0x47),
    active_fill: Color32::from_rgb(0x38, 0x40, 0x52),
    active_weak: Color32::from_rgb(0x44, 0x4c, 0x5e),
    knob: Color32::from_rgb(0xff, 0xff, 0xff),
};

/// Translucent fills painted over the week chart: a hovered day and the quiet last 12 h band.
pub const DAY_HOVER: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
pub const QUIET_BAND: Color32 = Color32::from_rgba_premultiplied(10, 10, 10, 10);

/// The colour of text that takes the one of the widget it is drawn in, such as a tab title with a badge after it.
pub const INHERITED: Color32 = Color32::PLACEHOLDER;

impl Palette {
    /// Every token with its name, once each: what the UI kit lists and the tests check.
    pub fn named(&self) -> Vec<(&'static str, Color32)> {
        vec![
            ("chrome", self.chrome),
            ("side", self.side),
            ("bg", self.bg),
            ("head", self.head),
            ("stripe", self.stripe),
            ("panel", self.panel),
            ("raised", self.raised),
            ("edge", self.edge),
            ("hair", self.hair),
            ("raised_edge", self.raised_edge),
            ("window_edge", self.window_edge),
            ("selected", self.selected),
            ("hover", self.hover),
            ("text", self.text),
            ("muted", self.muted),
            ("faint", self.faint),
            ("dim", self.dim),
            ("blue", self.blue),
            ("amber", self.amber),
            ("green", self.green),
            ("red", self.red),
            ("violet", self.violet),
            ("builds", self.builds),
            ("prwatch", self.prwatch),
            ("sessions", self.sessions),
            ("on_green", self.on_green),
            ("green_wash", self.green_wash),
            ("green_edge", self.green_edge),
            ("blue_wash", self.blue_wash),
            ("blue_edge", self.blue_edge),
            ("red_wash", self.red_wash),
            ("red_edge", self.red_edge),
            ("hovered_fill", self.hovered_fill),
            ("active_fill", self.active_fill),
            ("active_weak", self.active_weak),
            ("knob", self.knob),
        ]
    }
}

/// The colours a theme is made from.
#[derive(Clone, Copy)]
pub struct Roles {
    pub chrome: Color32, // the top bar and the status bar
    pub side: Color32,   // the icon bar and the sidebar
    pub bg: Color32,     // the list
    pub panel: Color32,  // a menu, a popup
    pub raised: Color32, // a button
    pub line: Color32,   // the line between two surfaces and two rows
    pub selected: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub blue: Color32,
    pub amber: Color32,
    pub green: Color32,
    pub red: Color32,
    pub violet: Color32,
    pub teal: Color32,
    pub orange: Color32,
}

pub const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// `a` with `pct` percent of `b` mixed in
const fn mix(a: Color32, b: Color32, pct: u32) -> Color32 {
    Color32::from_rgb(
        part(a.r(), b.r(), pct),
        part(a.g(), b.g(), pct),
        part(a.b(), b.b(), pct),
    )
}

const fn part(x: u8, y: u8, pct: u32) -> u8 {
    ((x as u32 * (100 - pct) + y as u32 * pct + 50) / 100) as u8
}

/// The ink on a filled green: dark on a light green, white on a dark one.
const fn on(fill: Color32) -> Color32 {
    let light = fill.r() as u32 * 299 + fill.g() as u32 * 587 + fill.b() as u32 * 114 > 140_000;
    if light {
        hex(0x10_14_10)
    } else {
        hex(0xff_ff_ff)
    }
}

impl Palette {
    /// The palette of `r`: its grounds and colours as they are, the washes and fills mixed from them.
    pub const fn from_roles(r: Roles) -> Palette {
        let fill = mix(r.raised, r.text, 10);
        let press = mix(r.raised, r.text, 16);
        Palette {
            chrome: r.chrome,
            side: r.side,
            bg: r.bg,
            head: mix(r.bg, r.text, 5),
            stripe: mix(r.bg, r.text, 3),
            panel: r.panel,
            raised: r.raised,
            edge: r.line,
            hair: r.line,
            raised_edge: mix(r.line, r.text, 15),
            window_edge: r.line,
            selected: r.selected,
            hover: mix(r.bg, r.text, 6),
            text: r.text,
            muted: r.muted,
            faint: r.faint,
            dim: mix(r.bg, r.text, 35),
            blue: r.blue,
            amber: r.amber,
            green: r.green,
            red: r.red,
            violet: r.violet,
            builds: r.blue,
            prwatch: r.teal,
            sessions: r.orange,
            on_green: on(r.green),
            green_wash: mix(r.bg, r.green, 20),
            green_edge: mix(r.bg, r.green, 42),
            blue_wash: mix(r.bg, r.blue, 20),
            blue_edge: mix(r.bg, r.blue, 42),
            red_wash: mix(r.bg, r.red, 20),
            red_edge: mix(r.bg, r.red, 42),
            hovered_fill: fill,
            active_fill: press,
            active_weak: press,
            knob: hex(0xff_ff_ff),
        }
    }
}

/// A colour of a terminal screen as `prw` gives it: the screen's own text or ground, one of the terminal's 16, or a value
/// of its own. The palette says what each looks like (`Palette::term_ink`, `Palette::term_fill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermHue {
    Text,
    Ground,
    Ansi(u8),
    Rgb(u8, u8, u8),
}

impl Palette {
    /// The colour of text in `hue`. The 16 are the palette's own: the first eight are grey, red, green, amber, blue, a mix of
    /// red and blue, a mix of blue and green, and the text colour; the bright eight look the same.
    pub fn term_ink(&self, hue: TermHue) -> Color32 {
        match hue {
            TermHue::Text => self.text,
            TermHue::Ground => self.panel,
            TermHue::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
            TermHue::Ansi(n) => match n % 8 {
                0 => self.muted,
                1 => self.red,
                2 => self.green,
                3 => self.amber,
                4 => self.blue,
                5 => self.red.lerp_to_gamma(self.blue, TERM_MIX),
                6 => self.blue.lerp_to_gamma(self.green, TERM_MIX),
                _ => self.text,
            },
        }
    }

    /// The ground behind text whose ground is `hue`: none for the screen's own (the panel shows), a wash of the colour for
    /// the 16 (the line's colour for the white), and the colour itself for inverse video and a value of its own.
    pub fn term_fill(&self, hue: TermHue) -> Option<Color32> {
        match hue {
            TermHue::Ground => None,
            TermHue::Text => Some(self.text),
            TermHue::Rgb(r, g, b) => Some(Color32::from_rgb(r, g, b)),
            TermHue::Ansi(n) if n % 8 == 7 => Some(self.edge),
            TermHue::Ansi(_) => Some(self.term_ink(hue).gamma_multiply(TERM_WASH)),
        }
    }
}

// Sizes (points)
pub const ROW: f32 = 22.0; // a list row, a control
pub const HEAD_ROW: f32 = 24.0; // a group's header
pub const BAR: f32 = 34.0; // the top bar
pub const STATUS: f32 = 24.0; // the status bar
pub const STATUS_TEXT: f32 = 12.0; // the words in it
pub const ACTS: f32 = 40.0; // the icon bar's width
pub const SIDE_LEFT: f32 = 220.0;
pub const SIDE_RIGHT: f32 = 380.0;
pub const SIDE_MIN: f32 = 180.0;
pub const BOTTOM_HEIGHT: f32 = 250.0;
pub const BOTTOM_MIN: f32 = 140.0;
pub const BOTTOM_HALF: f32 = 600.0;
pub const TOOL_BUTTON: f32 = 30.0;
pub const TOOL_ICON: f32 = 17.0;
pub const BAR_PAD_X: i8 = 10;
pub const BAR_PAD_Y: i8 = 0;
pub const ICON_BAR_PAD_X: i8 = 5;
pub const ICON_BAR_PAD_Y: i8 = 6;
pub const BADGE_SIDE: f32 = 13.0;
pub const BADGE_INSET_X: f32 = -9.0;
pub const BADGE_INSET_Y: f32 = -3.0;
pub const STATUS_GAP: f32 = 14.0;
pub const ICON_BAR_GAP: f32 = 4.0;
pub const CHECK_NOW_TEXT: f32 = 12.5;
pub const POWER_ICON: f32 = 14.0;
pub const BADGE_TEXT: f32 = 11.0; // a count in a badge
pub const RADIUS: u8 = 3;
pub const BODY: f32 = 13.0;
pub const SMALL: f32 = BODY;
pub const LANE: f32 = BODY;
pub const TITLE: f32 = 15.0; // the detail pane's title
pub const HEADING: f32 = 15.0; // a heading in Markdown
pub const ICON: f32 = 15.0;
pub const CARET: f32 = 16.0; // the fold arrow's box
pub const PAD: f32 = 8.0; // the side padding of a row
pub const SIDEBAR_INDENT: f32 = 30.0;
pub const NO_GAP: f32 = 0.0;
pub const NO_MARGIN: i8 = 0;
pub const TIGHT_GAP: f32 = 2.0;
pub const SMALL_GAP: f32 = 6.0;
pub const WIDE_GAP: f32 = 12.0;
pub const COVER_PAD_X: i8 = 12;
pub const COVER_PAD_Y: i8 = 8;
pub const DETAIL_PAD_X: i8 = 12;
pub const DETAIL_PAD_Y: i8 = 8;
pub const SPINNER_SMALL: f32 = 12.0;
pub const CODE_SIZE: f32 = 12.0;
pub const CODE_PAD_X: f32 = 4.0;
pub const CODE_PAD_Y: f32 = 1.0;
pub const CODE_CORNER: u8 = 3;
pub const INLINE_LINE_GAP: f32 = 3.0;
pub const SECTION_GAP: f32 = 8.0;
pub const ROW_GAP: f32 = 4.0;
pub const BAR_GAP: f32 = 10.0;
pub const KIT_INLINE_WIDTH: f32 = 240.0;
pub const GAP: egui::Vec2 = egui::vec2(6.0, 3.0);
pub const MARK_BOX: f32 = 16.0;
pub const ICON_BOX: f32 = 16.0;
pub const QUEUE_MARK: f32 = 18.0; // the column of a Review queue row's place, spinner or pause
pub const CARD_CORNER: u8 = 4;
pub const CONTROL_CORNER: u8 = 3;
pub const PILL_CORNER: u8 = 3;
pub const CONTROL_HIGH: f32 = 22.0;
pub const STEP_BAR_HIGH: f32 = 4.0; // the thin bar of a running review
pub const STEP_BAR_GAP: f32 = 2.0; // between its parts
pub const STEP_BAR_CORNER: u8 = 1;
pub const ASK_WIDTH: f32 = 380.0; // a question over the window
pub const DIALOG_WIDTH: f32 = 420.0; // a dialog that holds a list, over the window
pub const DIALOG_LIST: f32 = 264.0; // that list's height: twelve rows
pub const UPDATE_WIDTH: f32 = 360.0; // the top bar's update line: its most width
pub const SEARCH_WIDTH: f32 = 560.0; // the search popup over the window
pub const SEARCH_TOP: f32 = 72.0; // its distance from the top of the window
pub const PANEL_WIDTH: f32 = 300.0; // the menu-bar panel, as the page's 300 px
pub const PANEL_GAP: f32 = 6.0; // between the menu-bar icon and the panel under it
pub const PANEL_EDGE: f32 = 8.0; // the panel keeps this far from the screen's edge
pub const SETTINGS_WINDOW: egui::Vec2 = egui::vec2(960.0, 680.0);
pub const WELCOME_WINDOW: egui::Vec2 = egui::vec2(640.0, 520.0);
pub const USAGE_WINDOW: egui::Vec2 = egui::vec2(860.0, 740.0);
pub const UI_KIT_WINDOW: egui::Vec2 = egui::vec2(1040.0, 760.0);
pub const STANDALONE_MIN: egui::Vec2 = egui::vec2(480.0, 360.0);

// Left index sizes (points), shared by the UI kit and Settings panes
pub const INDEX_WIDTH: f32 = 180.0;
pub const INDEX_MIN: f32 = 140.0;
pub const INDEX_MAX: f32 = 280.0;
pub const INDEX_MAX_SHARE: f32 = 0.4;
pub const KEY_LABEL_WIDTH: f32 = 140.0; // Settings › Keys: the column of an action's name
pub const KEY_FACE_WIDTH: f32 = 120.0; // and the face of its key
pub const SWATCH: egui::Vec2 = egui::vec2(88.0, 22.0); // Settings › Appearance: a theme's ground with its colours on it
pub const SWATCH_DOT: f32 = 4.0; // one of those colours
pub const LOG_FILTER_WIDTH: f32 = 280.0; // the Logs pane's filter field, wide enough for its hint
pub const STEP_NAME_MIN: f32 = 56.0; // Settings › Jira moves: a step name's column gives way down to this
pub const STEP_NAME_MAX: f32 = 160.0; // and grows up to this
pub const KIT_MARGIN: i8 = 12;
pub const KIT_CARD_PAD: i8 = 10;
pub const KIT_SECTION_GAP: f32 = 14.0;
pub const KIT_GROUP_GAP: f32 = 8.0;
pub const KIT_ROW_GAP: f32 = 4.0;
pub const KIT_PREVIEW_MIN: f32 = 220.0;
pub const KIT_FIELD_WIDTH: f32 = 160.0;
pub const KIT_FIELDS_MIN: f32 = 260.0;
pub const KIT_ICON_SAMPLE: egui::Vec2 = egui::vec2(24.0, 24.0);
pub const KIT_CHIP_SIZE: egui::Vec2 = egui::vec2(72.0, 22.0);
pub const KIT_BADGE_SIZE: egui::Vec2 = egui::vec2(28.0, 18.0);
/// A button that is only an icon.
pub const ICON_BUTTON: egui::Vec2 = egui::vec2(28.0, 24.0);
pub const KIT_MARK_SIZE: egui::Vec2 = egui::vec2(24.0, 22.0);
pub const KIT_SPINNER: f32 = 14.0;
pub const KIT_TABLE_COL: f32 = 110.0;
pub const KIT_PLOT_WIDTH: f32 = 340.0;
pub const KIT_PLOT_HEIGHT: f32 = 110.0;
pub const USAGE_PLOT_HIGH: f32 = 190.0; // the Usage pane's chart
pub const KIT_CUT_WIDTH: f32 = 160.0;
pub const KIT_STROKE: f32 = 1.0;
pub const DROP_ZONE: f32 = 0.25;
pub const TERM_WASH: f32 = 0.18; // a terminal ground: its colour at this strength over the panel
pub const TERM_MIX: f32 = 0.45; // the two mixed colours of a terminal: how much of the second joins the first
pub const TERM_DIM: f32 = 0.6; // faint text on a terminal screen
pub const SCREEN_SHARE: f32 = 0.8; // a session's screen over the window: its share of the window's width and height
pub const STAGES_SHARE: f32 = 0.92; // the Stages map over the window: its share of the window's width and height
pub const STAGES_LIST: f32 = 300.0; // its list's width
pub const CHIP_TEXT: f32 = 12.0; // the words of the Stages chip
pub const MAP_TITLE: f32 = 15.0; // a box's title in the picture's own units (its viewBox), which the zoom scales
pub const MAP_SMALL: f32 = 11.5; // a box's owner and notes, and an arrow's words
pub const MAP_GROUP: f32 = 13.0; // a frame's name
pub const MAP_KEY: f32 = 11.5; // a subtask's key under its box
pub const MAP_MIN_TEXT: f32 = 7.0; // the least a word is drawn at, on screen
pub const MAP_LINE: f32 = 1.6; // an arrow, and a box's edge
pub const MAP_TAKEN: f32 = 2.2; // an arrow the PR took
pub const MAP_NOW: f32 = 3.0; // the edge of the box it is in
pub const MAP_CORNER: f32 = 10.0; // a box's corner
pub const MAP_HEAD: f32 = 9.0; // an arrowhead's length
pub const MAP_DASH: f32 = 5.0; // a dash of a dashed edge
pub const MAP_GAP: f32 = 4.0; // the gap between two dashes
pub const MAP_PAD: f32 = 12.0; // the room round the picture in its pane
pub const MAP_OFF: f32 = 0.22; // a box that is not on the way
pub const MAP_ARROW_OFF: f32 = 0.14; // an arrow that is not on the way
pub const MAP_LABEL_OFF: f32 = 0.3; // an arrow's words, when it is not on the way
pub const MAP_WASH: f32 = 0.18; // a lit box's fill: its colour at this strength
pub const MAP_DONE_WASH: f32 = 0.12; // a box that is done
pub const ZOOM_MAX: f32 = 4.0; // the picture's zoom: 400 % of the fitted size
pub const ZOOM_STEP: f32 = 1.25; // one press of + or -
pub const BUSY_OPACITY: f32 = 0.5; // a list while it is asked again
pub const LIT_WASH: f32 = 0.18; // a row lit for a moment after it changed

/// The font family of the semibold cut; the window registers it with its fonts.
pub const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

static SEMIBOLD_FAMILY: std::sync::LazyLock<FontFamily> =
    std::sync::LazyLock::new(|| FontFamily::Name(SEMIBOLD.into()));

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, SEMIBOLD_FAMILY.clone())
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

/// Where the forced-hover flag is kept in the context for the UI kit's Hover state
fn forced_hover_id() -> Id {
    Id::unique("prw forced hover")
}

/// Whether the UI kit is currently drawing a part in its forced Hover state
pub fn forced_hover(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(forced_hover_id()))
        .unwrap_or(false)
}

/// Draws `draw` with forced hover on: sets the temp flag and points `widgets.inactive` at `widgets.hovered`
pub fn with_forced_hover<R>(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let prev = forced_hover(ui.ctx());
    ui.ctx()
        .data_mut(|d| d.insert_temp(forced_hover_id(), true));
    let out = ui
        .scope(|ui| {
            let hovered = ui.style().visuals.widgets.hovered;
            ui.style_mut().visuals.widgets.inactive = hovered;
            draw(ui)
        })
        .inner;
    ui.ctx()
        .data_mut(|d| d.insert_temp(forced_hover_id(), prev));
    out
}

/// The installed palette: what every widget reads its colours from. Spring Night until one is installed.
pub fn tokens(ctx: &Context) -> &'static Palette {
    ctx.data(|d| d.get_temp::<&'static Palette>(palette_id()))
        .unwrap_or(&SPRING_NIGHT)
}

/// Whether a palette is a dark one: its ground is nearer black than white.
pub fn is_dark(palette: &Palette) -> bool {
    let g = palette.bg;
    g.r() as u32 * 299 + g.g() as u32 * 587 + g.b() as u32 * 114 < 128_000
}

/// The style of a palette: flat, dense, dark or light as the palette is. Set at start and again when another theme is
/// picked; the fonts are the window's own.
pub fn install(ctx: &Context, palette: &'static Palette) {
    let p = palette;
    let dark = is_dark(p);
    let theme = if dark { Theme::Dark } else { Theme::Light };
    ctx.data_mut(|d| d.insert_temp(palette_id(), palette));
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |s| {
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
        s.spacing.item_spacing = GAP;
        s.spacing.button_padding = egui::vec2(8.0, 2.0);
        s.spacing.interact_size = egui::vec2(ROW, ROW);
        s.spacing.menu_margin = egui::Margin::same(4);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.kinetic.rubber_band = false;

        let v = &mut s.visuals;
        *v = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = p.bg;
        v.window_fill = p.panel;
        v.extreme_bg_color = p.chrome;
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

/// The devboard's style: dark always, one height for every control, no bounce past the edge, floating scroll bars, and
/// every widget's look in each of its states.
pub fn install_board(ctx: &Context) {
    let p = &DEVBOARD;
    ctx.data_mut(|d| d.insert_temp(palette_id(), p));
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
        // words are read here, not copied: a label that can be selected takes the pointer from the row under it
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
        sp.scroll.kinetic.rubber_band = false;

        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = p.bg;
        v.window_fill = p.raised;
        v.extreme_bg_color = p.raised; // a progress bar's track
        v.faint_bg_color = p.stripe; // a striped row of a table or a grid
        v.code_bg_color = p.raised;
        v.window_stroke = Stroke::new(1.0, p.window_edge);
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
        v.hyperlink_color = p.blue;
        v.warn_fg_color = p.amber;
        v.error_fg_color = p.red;
        v.weak_text_color = Some(p.faint);
        v.selection.bg_fill =
            Color32::from_rgba_unmultiplied(p.blue.r(), p.blue.g(), p.blue.b(), 52);
        v.selection.stroke = Stroke::new(1.0, p.blue);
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
        w.noninteractive = state(p.bg, p.bg, p.hair, p.text);
        // a button has no fill and no edge at rest; the pointer gives it a faint fill
        w.inactive = state(p.raised, Color32::TRANSPARENT, Color32::TRANSPARENT, p.text);
        w.hovered = state(p.hovered_fill, p.hovered_fill, Color32::TRANSPARENT, p.text);
        w.active = state(p.active_fill, p.active_weak, Color32::TRANSPARENT, p.knob);
        w.open = state(p.raised, p.raised, p.hair, p.text);
    });
}

/// The devboard's own names for the shared tokens in `DEVBOARD`.
pub mod board {
    pub use super::{
        regular, semibold, BODY, CARD_CORNER, CONTROL_CORNER, CONTROL_HIGH, GAP, HEADING, ICON_BOX,
        LANE, MARK_BOX, PILL_CORNER, SMALL,
    };
    use super::{Color32, Context, Palette, DEVBOARD};

    pub const TITLE: f32 = BODY;

    pub const SURFACE: Color32 = DEVBOARD.bg;
    pub const COLUMNS: Color32 = DEVBOARD.head;
    pub const STRIPE: Color32 = DEVBOARD.stripe;
    pub const RAISED: Color32 = DEVBOARD.raised;
    pub const LINE: Color32 = DEVBOARD.hair;
    pub const RAISED_EDGE: Color32 = DEVBOARD.raised_edge;

    pub const TEXT: Color32 = DEVBOARD.text;
    pub const TEXT2: Color32 = DEVBOARD.muted;
    pub const TEXT3: Color32 = DEVBOARD.faint;
    pub const DIM: Color32 = DEVBOARD.dim;

    pub const ACCENT: Color32 = DEVBOARD.blue;
    pub const GREEN: Color32 = DEVBOARD.green;
    pub const AMBER: Color32 = DEVBOARD.amber;
    pub const RED: Color32 = DEVBOARD.red;
    pub const VIOLET: Color32 = DEVBOARD.violet;
    pub const BUILDS: Color32 = DEVBOARD.builds;
    pub const PRWATCH: Color32 = DEVBOARD.prwatch;
    pub const SESSIONS: Color32 = DEVBOARD.sessions;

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
            self.colour_in(&DEVBOARD)
        }

        pub fn colour_in(self, t: &Palette) -> Color32 {
            match self {
                Tone::Plain => t.muted,
                Tone::Accent => t.blue,
                Tone::Good => t.green,
                Tone::Warn => t.amber,
                Tone::Bad => t.red,
                Tone::Vip => t.violet,
                Tone::Later => t.prwatch,
            }
        }

        /// The colour as a quiet fill behind words in it
        pub fn wash(self, how_much: f32) -> Color32 {
            self.colour().gamma_multiply(how_much)
        }
    }

    pub fn style(ctx: &Context) {
        super::install_board(ctx);
    }
}
