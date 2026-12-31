mod contrast;
mod roles;
mod shapes;

use egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Frame, Id, Shadow, Stroke, Style,
    TextStyle, Theme,
};
use num_traits::ToPrimitive;

pub use contrast::{apca_lc, contrast, ink_on, off_ink, OFF_INK_PCT};
pub use roles::{Marks, Roles};
pub use shapes::{
    ChipStyle, ChosenMark, HeadLine, PanelHead, PickedRow, RadioInk, Shapes, SwitchKnob,
    TopBarStrip,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub chrome: Color32,
    pub side: Color32,
    pub bg: Color32,
    pub head: Color32,
    pub story_band: Color32,
    pub stripe: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub code_bg: Color32,
    pub well: Color32,
    pub edge: Color32,
    pub hair: Color32,
    pub raised_edge: Color32,
    pub selected: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub dim: Color32,
    pub blue: Color32,
    pub amber: Color32,
    pub green: Color32,
    pub red: Color32,
    pub violet: Color32,
    pub builds: Color32,
    pub prwatch: Color32,
    pub sessions: Color32,
    pub green_wash: Color32,
    pub green_edge: Color32,
    pub blue_wash: Color32,
    pub blue_edge: Color32,
    pub red_wash: Color32,
    pub red_edge: Color32,
    pub hovered_fill: Color32,
    pub active_fill: Color32,
    pub knob: Color32,
    pub on_chrome: Color32,
    pub on_chrome_muted: Color32,
    pub chrome_hover: Color32,
    pub chrome_active: Color32,
    pub chrome_edge: Color32,
    pub guide: Color32,
    pub band_hover: Color32,
    pub picked: Color32,
    pub blue_mark: Color32,
    pub amber_mark: Color32,
    pub green_mark: Color32,
    pub red_mark: Color32,
    pub violet_mark: Color32,
    pub prwatch_mark: Color32,
    pub sessions_mark: Color32,
    pub brand: Color32,
    pub brand_edge: Color32,
    pub focus: Color32,
    pub bar_line: Color32,
    pub top_strip: Color32,
    pub foot: Color32,
    pub card: Color32,
    pub pane_head: Color32,
    pub face: Color32,
    pub main_fill: Color32,
    pub main_ink: Color32,
    pub main_hover: Color32,
    pub power_fill: Color32,
    pub power_edge: Color32,
    pub chip_fill: Color32,
    pub rail_ink: Color32,
    pub shapes: Shapes,
}

pub const SPRING_NIGHT: Palette = Palette {
    chrome: Color32::from_rgb(0x12, 0x14, 0x17),
    side: Color32::from_rgb(0x16, 0x19, 0x1d),
    bg: Color32::from_rgb(0x1b, 0x1f, 0x23),
    head: Color32::from_rgb(0x21, 0x26, 0x2a),
    story_band: Color32::from_rgb(0x27, 0x2d, 0x32),
    stripe: Color32::from_rgb(0x1e, 0x23, 0x27),
    panel: Color32::from_rgb(0x23, 0x29, 0x2d),
    raised: Color32::from_rgb(0x2b, 0x32, 0x37),
    code_bg: Color32::from_rgb(0x13, 0x16, 0x19),
    well: Color32::from_rgb(0x16, 0x1a, 0x1e),
    edge: Color32::from_rgb(0x2c, 0x33, 0x37),
    hair: Color32::from_rgb(0x30, 0x38, 0x3c),
    raised_edge: Color32::from_rgb(0x7c, 0x87, 0x8c),
    selected: Color32::from_rgb(0x2c, 0x33, 0x3a),
    hover: Color32::from_rgb(0x26, 0x2b, 0x2f),
    text: Color32::from_rgb(0xe8, 0xed, 0xed),
    muted: Color32::from_rgb(0xaf, 0xba, 0xbd),
    faint: Color32::from_rgb(0xa2, 0xad, 0xaf),
    dim: Color32::from_rgb(0x5e, 0x67, 0x6a),
    blue: Color32::from_rgb(0x6c, 0xb8, 0xff),
    amber: Color32::from_rgb(0xf0, 0xb9, 0x5a),
    green: Color32::from_rgb(0x86, 0xd6, 0x6a),
    red: Color32::from_rgb(0xff, 0x8a, 0x80),
    violet: Color32::from_rgb(0xb4, 0x9a, 0xff),
    builds: Color32::from_rgb(0x6c, 0xa9, 0xf8),
    prwatch: Color32::from_rgb(0x46, 0xc4, 0xd8),
    sessions: Color32::from_rgb(0xf0, 0x89, 0x61),
    green_wash: Color32::from_rgb(0x28, 0x3d, 0x2a),
    green_edge: Color32::from_rgb(0x3a, 0x5a, 0x3a),
    blue_wash: Color32::from_rgb(0x1f, 0x33, 0x45),
    blue_edge: Color32::from_rgb(0x2f, 0x52, 0x72),
    red_wash: Color32::from_rgb(0x3b, 0x1c, 0x1b),
    red_edge: Color32::from_rgb(0x8a, 0x4a, 0x47),
    hovered_fill: Color32::from_rgb(0x34, 0x3c, 0x42),
    active_fill: Color32::from_rgb(0x3c, 0x45, 0x4b),
    knob: Color32::from_rgb(0xff, 0xff, 0xff),
    on_chrome: Color32::from_rgb(0xe8, 0xed, 0xed),
    on_chrome_muted: Color32::from_rgb(0xaf, 0xba, 0xbd),
    chrome_hover: Color32::from_rgb(0x26, 0x2b, 0x2f),
    chrome_active: Color32::from_rgb(0x2b, 0x32, 0x37),
    chrome_edge: contrast::derive_chrome_edge(
        Color32::from_rgb(0x12, 0x14, 0x17),
        Color32::from_rgb(0xe8, 0xed, 0xed),
    ),
    guide: Color32::from_rgb(0x75, 0x7f, 0x81),
    band_hover: Color32::from_rgb(0x34, 0x3c, 0x42),
    picked: Color32::from_rgb(0x2b, 0x32, 0x37),
    blue_mark: Color32::from_rgb(0x6c, 0xb8, 0xff),
    amber_mark: Color32::from_rgb(0xf0, 0xb9, 0x5a),
    green_mark: Color32::from_rgb(0x86, 0xd6, 0x6a),
    red_mark: Color32::from_rgb(0xff, 0x8a, 0x80),
    violet_mark: Color32::from_rgb(0xb4, 0x9a, 0xff),
    prwatch_mark: Color32::from_rgb(0x46, 0xc4, 0xd8),
    sessions_mark: Color32::from_rgb(0xf0, 0x89, 0x61),
    brand: Color32::from_rgb(0x86, 0xd6, 0x6a),
    brand_edge: Color32::from_rgb(0x86, 0xd6, 0x6a),
    focus: Color32::from_rgb(0x86, 0xd6, 0x6a),
    bar_line: Color32::from_rgb(0x12, 0x14, 0x17),
    top_strip: Color32::from_rgb(0x12, 0x14, 0x17),
    foot: Color32::from_rgb(0x12, 0x14, 0x17),
    card: Color32::from_rgb(0x21, 0x26, 0x2a),
    pane_head: Color32::from_rgb(0x21, 0x26, 0x2a),
    face: Color32::from_rgb(0x2b, 0x32, 0x37),
    main_fill: Color32::from_rgb(0x86, 0xd6, 0x6a),
    main_ink: Color32::from_rgb(0x0d, 0x1a, 0x08),
    main_hover: Color32::from_rgb(0x9a, 0xdb, 0x84),
    power_fill: Color32::from_rgb(0x3b, 0x1c, 0x1b),
    power_edge: Color32::from_rgb(0x8a, 0x4a, 0x47),
    chip_fill: Color32::from_rgb(0x2b, 0x32, 0x37),
    rail_ink: Color32::from_rgb(0xaf, 0xba, 0xbd),
    shapes: Shapes::DEFAULT,
};

pub const DAY_HOVER_WASH: f32 = 0.08;
pub const QUIET_BAND_WASH: f32 = 0.04;

pub const INHERITED: Color32 = Color32::PLACEHOLDER;

pub const fn hex(v: u32) -> Color32 {
    let [_, r, g, b] = v.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub fn over(fg: Color32, bg: Color32) -> Color32 {
    if fg.a() == 255 {
        return fg;
    }
    if fg.a() == 0 {
        return bg;
    }
    let inv = 1.0 - f32::from(fg.a()) / 255.0;
    let blend = |f: u8, b: u8| {
        (f32::from(f) + f32::from(b) * inv)
            .round()
            .clamp(0.0, 255.0)
            .to_u8()
            .unwrap_or(b)
    };
    Color32::from_rgb(
        blend(fg.r(), bg.r()),
        blend(fg.g(), bg.g()),
        blend(fg.b(), bg.b()),
    )
}

const fn mix(a: Color32, b: Color32, pct: u32) -> Color32 {
    Color32::from_rgb(
        part(a.r(), b.r(), pct),
        part(a.g(), b.g(), pct),
        part(a.b(), b.b(), pct),
    )
}

const fn part(x: u8, y: u8, pct: u32) -> u8 {
    let [.., low] = ((x as u32 * (100 - pct) + y as u32 * pct + 50) / 100).to_be_bytes();
    low
}

const fn luma(c: Color32) -> u32 {
    c.r() as u32 * 299 + c.g() as u32 * 587 + c.b() as u32 * 114
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermHue {
    Text,
    Ground,
    Ansi(u8),
    Rgb(u8, u8, u8),
}

impl Palette {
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

pub const ROW: f32 = 22.0;
pub const CARD_ROW: f32 = ROW * 2.0;
pub const REVIEW_ROW: f32 = 52.0;
pub const RULE_COL_REPO: f32 = 112.0;
pub const RULE_COL_AUTHOR: f32 = 100.0;
pub const RULE_AUTHOR_FIELD: f32 = 80.0;
pub const RULE_COL_REVIEW: f32 = 144.0;
pub const RULE_COL_APPROVAL: f32 = 72.0;
pub const RULE_COL_CONFLICTS: f32 = 72.0;
pub const RULE_COL_CHECKS: f32 = 70.0;
pub const RULE_COL_TAG: f32 = 84.0;
pub const RULE_COL_ORDER: f32 = 56.0;
pub const RULE_COL_DROP: f32 = 28.0;
pub const RULE_BAR_INDENT: f32 = 8.0;
pub const CARD_EDGE: f32 = 3.0;
pub const PICKED_BAR: f32 = 4.0;
pub const TOP_STRIP: f32 = 4.0;
pub const CHOSEN_LINE: f32 = 3.0;
pub const MARK_FULL_R: f32 = 5.0;
pub const MARK_HOLLOW_R: f32 = 4.4;
pub const HEAD_ROW: f32 = 24.0;
pub const PILL_WASH: f32 = 0.14;
pub const PILL_HOVER_WASH: f32 = PILL_WASH;
pub const STORY_HEAD: f32 = 28.0;
pub const GROUP_ROW: f32 = 22.0;
pub const GROUP_TEXT: f32 = 12.0;
pub const TICKET_ROW: f32 = 26.0;
pub const TICKET_TITLE_MIN: f32 = 120.0;
pub const SUB_ROW: f32 = 22.0;
pub const SUB_TEXT: f32 = 12.0;
pub const SUB_DOT_RADIUS: f32 = 3.5;
pub const ROW_PAD: f32 = 2.0;
pub const BAR: f32 = 34.0;
pub const STATUS: f32 = 24.0;
pub const STATUS_TEXT: f32 = 12.0;
pub const STATUS_DOT_BOX: f32 = 8.0;
pub const DOT_BOX: egui::Vec2 = egui::vec2(8.0, 10.0);
pub const STATUS_DOT_GAP: f32 = 5.0;
pub const ACTS: f32 = 40.0;
pub const SIDE_LEFT: f32 = 220.0;
pub const SIDE_RIGHT: f32 = 380.0;
pub const SIDE_MIN: f32 = 180.0;
pub const CENTER_MIN: f32 = 320.0;
pub const RAIL_FOLD: f32 = 1100.0;
pub const BOTTOM_HEIGHT: f32 = 250.0;
pub const BOTTOM_MIN: f32 = 140.0;
pub const BOTTOM_HALF: f32 = 600.0;
pub const TOOL_BUTTON: f32 = 30.0;
pub const TOOL_ICON: f32 = 17.0;
pub const RAIL_FOLD_HEIGHT: f32 = 24.0;
pub const RAIL_FOLD_HIT_PAD_Y: f32 = 1.0;
pub const RAIL_FOLD_ICON: f32 = 13.0;
pub const RAIL_FOLD_TEXT: f32 = MAP_SMALL;
pub const BAR_PAD_X: i8 = 10;
pub const BAR_PAD_Y: i8 = 0;
pub const ICON_BAR_PAD_X: i8 = 5;
pub const ICON_BAR_PAD_Y: i8 = 6;
pub const BADGE_SIDE: f32 = 13.0;
pub const BADGE_PAD_X: f32 = 6.0;
pub const BADGE_INSET_X: f32 = -12.0;
pub const BADGE_INSET_Y: f32 = -3.0;
pub const STATUS_GAP: f32 = 14.0;
pub const ICON_BAR_GAP: f32 = 4.0;
pub const STRIPE_LABEL_LEFT: f32 = 14.0;
pub const STRIPE_LABEL_RIGHT: f32 = 10.0;
pub const POWER_ICON: f32 = 14.0;
pub const BADGE_TEXT: f32 = 11.0;
pub const RADIUS: u8 = 3;
pub const BODY: f32 = 13.0;
pub const SMALL: f32 = BODY;
pub const LANE: f32 = BODY;
pub const TITLE: f32 = 15.0;
pub const HEADING: f32 = 15.0;
pub const PAGE_TITLE: f32 = 18.0;
pub const ICON: f32 = 15.0;
pub const CLOSE_MARK: f32 = 14.0;
pub const CARET: f32 = 16.0;
pub const ARROW_ICON: f32 = 10.0;
pub const ARROW_CORNER: u8 = 2;
pub const PAD: f32 = 8.0;
pub const SIDEBAR_INDENT: f32 = 30.0;
pub const SIDEBAR_DOT_BOX: egui::Vec2 = egui::vec2(20.0, ROW);
pub const NO_GAP: f32 = 0.0;
pub const NO_MARGIN: i8 = 0;
pub const PANE_PAD: i8 = 12;
pub const CARD_PAD_X: i8 = PANE_PAD;
pub const CARD_PAD_Y: i8 = 10;
pub const CARD_PAD: egui::Margin = egui::Margin::symmetric(CARD_PAD_X, CARD_PAD_Y);
pub const PANE_TIGHT_PAD: egui::Margin = egui::Margin::symmetric(PANE_PAD, TIGHT_MARGIN);
pub const PANE_TEXT_PAD: egui::Margin = egui::Margin::symmetric(PANE_PAD, NO_MARGIN);
pub const PAD_MARGIN: i8 = 8;
pub const SMALL_MARGIN: i8 = 6;
pub const ROW_MARGIN: i8 = 4;
pub const TIGHT_MARGIN: i8 = 2;
pub const TIGHT_GAP: f32 = 2.0;
pub const SMALL_GAP: f32 = 6.0;
pub const WIDE_GAP: f32 = 12.0;
pub const TREE_STEP: f32 = CARET + TIGHT_GAP;
pub const HEAD_TEXT: f32 = PAD + TREE_STEP;
pub const HEAD_TEXT_MARGIN: i8 = 26;
pub const TREE_CORNER: f32 = 5.0;
pub const SPINNER_SMALL: f32 = 12.0;
pub const CODE_SIZE: f32 = 12.0;
pub const INLINE_CODE_SIZE: f32 = 11.0;
pub const INLINE_CODE_LINE_EXTRA: f32 = 3.0;
pub const CODE_PAD_X: f32 = 3.5;
pub const CODE_GAP_X: f32 = 1.5;
pub const CODE_INSET_Y: f32 = 1.5;
pub const CODE_WASH_DARK: f32 = 0.11;
pub const CODE_WASH_LIGHT: f32 = 0.08;
pub const CODE_HANG: i8 = 4;
pub const CODE_CORNER: u8 = 3;
pub const INLINE_LINE_GAP: f32 = 3.0;
pub const RUN_GAP: f32 = 4.0;
pub const SENDER_GAP: f32 = 14.0;
pub const LIST_MARK: f32 = 14.0;
pub const SECTION_GAP: f32 = 8.0;
pub const SECTION_BREAK: f32 = 14.0;
pub const ROW_GAP: f32 = 4.0;
pub const BAR_GAP: f32 = 10.0;
pub const LABEL_HOVER_PAD: egui::Vec2 = egui::vec2(2.0, 1.0);
pub const KIT_INLINE_WIDTH: f32 = 240.0;
pub const GAP: egui::Vec2 = egui::vec2(6.0, 3.0);
pub const MARK_BOX: f32 = 16.0;
pub const ICON_BOX: f32 = 16.0;
pub const QUEUE_MARK: f32 = 18.0;
pub const TAB_DOT: f32 = 1.5;
pub const TAB_DOT_GAP: f32 = 4.0;
pub const TAB_STRIKE: f32 = 4.0;
pub const TAB_EDGE: f32 = 1.0;
pub const TAB_LIST_WIDTH: f32 = 188.0;
pub const TAB_NEWS_INSET: f32 = 4.0;
pub const TAB_RAIL_WIDTH: f32 = 156.0;
pub const TAB_RAIL_MIN: f32 = 120.0;
pub const TAB_RAIL_MAX: f32 = 260.0;
pub const TAB_RAIL_ROW: f32 = 26.0;
pub const CHAT_THREAD_MIN: f32 = 200.0;
pub const CHAT_VERTICAL_MIN: f32 = 360.0;
pub const UNREAD_DOT: f32 = 3.0;
pub const CARD_CORNER: u8 = 4;
pub const CONTROL_CORNER: u8 = 3;
pub const PILL_CORNER: u8 = 3;
pub const CONTROL_HIGH: f32 = 22.0;
pub const STEP_BAR_HIGH: f32 = 4.0;
pub const STEP_BAR_GAP: f32 = 2.0;
pub const STEP_BAR_CORNER: u8 = 1;
pub const COMPACT: f32 = 360.0;
pub const MEDIUM: f32 = 560.0;
pub const ROW_BREAK: f32 = MEDIUM;
pub const SWITCH_WIDTH: f32 = 28.0;
pub const MENU_MIN: f32 = 120.0;
pub const MIN_DIALOG_WIDTH: f32 = 160.0;
pub const MIN_FILTER_WIDTH: f32 = 80.0;
pub const TIMELINE_WIDTH: f32 = 120.0;
pub const ASK_WIDTH: f32 = 380.0;
pub const DIALOG_WIDTH: f32 = 420.0;
pub const DIALOG_LIST: f32 = 264.0;
pub const UPDATE_WIDTH: f32 = 360.0;
pub const SEARCH_WIDTH: f32 = 560.0;
pub const SEARCH_TOP: f32 = 72.0;
pub const PANEL_WIDTH: f32 = 300.0;
pub const PANEL_GAP: f32 = 6.0;
pub const PANEL_EDGE: f32 = 8.0;
pub const MODAL_EDGE: f32 = 24.0;
pub const DIALOG_PAD: i8 = 18;
pub const SCROLL_BAR: f32 = 8.0;
pub const SCROLL_BAR_THIN: f32 = 4.0;
pub const SCROLL_BAR_INNER: f32 = 4.0;
pub const SCROLL_BAR_OUTER: f32 = 2.0;
pub const SCROLL_HANDLE_REST: f32 = 0.6;
pub const SCROLL_HANDLE_ACTIVE: f32 = 0.72;
pub const SCROLL_HANDLE_DRAG: f32 = 0.85;
pub const SETTINGS_MODAL: egui::Vec2 = egui::vec2(980.0, 680.0);
pub const WELCOME_MODAL: egui::Vec2 = egui::vec2(640.0, 520.0);
pub const UI_KIT_WINDOW: egui::Vec2 = egui::vec2(1040.0, 760.0);
pub const STANDALONE_MIN: egui::Vec2 = egui::vec2(480.0, 360.0);

pub const SETTINGS_NARROW: f32 = 700.0;
pub const INDEX_WIDTH: f32 = 180.0;
pub const INDEX_MIN: f32 = 140.0;
pub const INDEX_MAX: f32 = 280.0;
pub const INDEX_MAX_SHARE: f32 = 0.4;
pub const KEY_LABEL_WIDTH: f32 = 140.0;
pub const KEY_FACE_WIDTH: f32 = 120.0;
pub const SWATCH: egui::Vec2 = egui::vec2(88.0, 22.0);
pub const SWATCH_DOT: f32 = 4.0;
pub const LOG_FILTER_WIDTH: f32 = 280.0;
pub const STEP_NAME_MIN: f32 = 56.0;
pub const STEP_NAME_MAX: f32 = 160.0;
pub const KIT_PREVIEW_MIN: f32 = 220.0;
pub const KIT_FIELD_WIDTH: f32 = 160.0;
pub const KIT_FIELDS_MIN: f32 = 260.0;
pub const KIT_ICON_SAMPLE: egui::Vec2 = egui::vec2(24.0, 24.0);
pub const KIT_CHIP_SIZE: egui::Vec2 = egui::vec2(72.0, 22.0);
pub const KIT_BADGE_SIZE: egui::Vec2 = egui::vec2(28.0, 18.0);
pub const TABLE_ROW_BAR: f32 = 2.0;
pub const TABLE_ROW_BAR_GAP: f32 = PAD;
pub const TABLE_INSET: egui::Margin = egui::Margin::symmetric(PAD_MARGIN, NO_MARGIN);
pub const ICON_BUTTON: egui::Vec2 = egui::vec2(28.0, 24.0);
pub const COMPOSER_BUTTON: egui::Vec2 = egui::vec2(32.0, 32.0);
pub const COMPOSER_PAD: i8 = 14;
pub const COMPOSER_ROWS: usize = 3;
pub const COMPOSER_MAX_ROWS: f32 = 10.0;
pub const ATTACHED_TEXT_MIN_ROWS: f32 = 2.0;
pub const ATTACHED_TEXT_MAX_ROWS: f32 = 8.0;
pub const ATTACHED_TEXT_MAX_SHARE: f32 = 0.25;
pub const KIT_MARK_SIZE: egui::Vec2 = egui::vec2(24.0, 22.0);
pub const KIT_SPINNER: f32 = 14.0;
pub const KIT_TABLE_COL: f32 = 110.0;
pub const KIT_PLOT_WIDTH: f32 = 340.0;
pub const KIT_PLOT_HEIGHT: f32 = 110.0;
pub const KIT_CUT_WIDTH: f32 = 160.0;
pub const PR_TITLE_MIN: f32 = 160.0;
pub const KIT_SCROLL_ROWS: usize = 12;
pub const KIT_SURFACE: egui::Vec2 = egui::vec2(120.0, 74.0);
pub const KIT_SURFACE_PAD: egui::Vec2 = egui::vec2(12.0, 10.0);
pub const KIT_STROKE: f32 = 1.0;
pub const DROP_ZONE: f32 = 0.25;
pub const TOOL_GAP_DASH: f32 = 4.0;
pub const TOOL_GAP_SPACE: f32 = 3.0;
pub const TOOL_GLIDE: f32 = 0.2;
pub const TERM_WASH: f32 = 0.18;
pub const TERM_MIX: f32 = 0.45;
pub const TERM_DIM: f32 = 0.6;
pub const SCREEN_SHARE: f32 = 0.8;
pub const THUMB: f32 = 40.0;
pub const THUMB_SENT: f32 = 120.0;
pub const PIC_CARD_WIDTH: f32 = 136.0;
pub const PIC_PREVIEW_HEIGHT: f32 = 78.0;
pub const PIC_FOOTER_HEIGHT: f32 = 24.0;
pub const PIC_CARD_HEIGHT: f32 = PIC_PREVIEW_HEIGHT + 1.0 + PIC_FOOTER_HEIGHT;
pub const PIC_HOVER_STROKE: f32 = 1.5;
pub const PIC_CHIP_HEIGHT: f32 = 24.0;
pub const PIC_CARD_PAD: f32 = 6.0;
pub const PIC_CHIP_PAD: f32 = 8.0;
pub const STAGES_SHARE: f32 = 0.92;
pub const STAGES_LIST: f32 = 300.0;
pub const CHIP_TEXT: f32 = 12.0;
pub const CAPTION: f32 = 12.0;
pub const MAP_TITLE: f32 = 15.0;
pub const MAP_SMALL: f32 = 11.5;
pub const MAP_GROUP: f32 = 13.0;
pub const MAP_KEY: f32 = 11.5;
pub const MAP_LINE: f32 = 1.6;
pub const MAP_TAKEN: f32 = 2.2;
pub const MAP_NOW: f32 = 3.0;
pub const MAP_CORNER: f32 = 10.0;
pub const MAP_HEAD: f32 = 9.0;
pub const MAP_DASH: f32 = 5.0;
pub const MAP_GAP: f32 = 4.0;
pub const MAP_PAD: f32 = 12.0;
pub const MAP_OFF: f32 = 0.22;
pub const MAP_ARROW_OFF: f32 = 0.14;
pub const MAP_WASH: f32 = 0.18;
pub const MAP_DONE_WASH: f32 = 0.12;
pub const ZOOM_MAX: f32 = 4.0;
pub const ZOOM_STEP: f32 = 1.25;
pub const BUSY_OPACITY: f32 = 0.5;
pub const LIT_WASH: f32 = 0.18;

pub const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

static SEMIBOLD_FAMILY: std::sync::LazyLock<FontFamily> =
    std::sync::LazyLock::new(|| FontFamily::Name(SEMIBOLD.into()));

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, SEMIBOLD_FAMILY.clone())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Muted,
    Blue,
    Amber,
    Green,
    Red,
    Violet,
    Teal,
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
            Tone::Violet => t.violet,
            Tone::Teal => t.prwatch,
        }
    }
}

impl Palette {
    pub fn head_size(&self) -> f32 {
        BODY + f32::from(self.shapes.head_bump)
    }

    pub fn on_chrome_tone(&self, tone: Tone) -> Color32 {
        if self.on_chrome == self.text {
            return tone.colour(self);
        }
        match tone {
            Tone::Plain => hex(0xff_ff_ff),
            Tone::Muted => hex(0xf0_f7_fb),
            Tone::Blue => hex(0xe8_f6_ff),
            Tone::Green => hex(0xd4_ff_de),
            Tone::Amber => hex(0xff_f5_cc),
            Tone::Red => hex(0xff_f0_f0),
            Tone::Violet => hex(0xee_e6_ff),
            Tone::Teal => hex(0xd6_fb_ff),
        }
    }
}

pub fn corner() -> CornerRadius {
    CornerRadius::same(RADIUS)
}

fn palette_id() -> Id {
    Id::unique("prw palette")
}

fn forced_hover_id() -> Id {
    Id::unique("prw forced hover")
}

fn reduced_motion_id() -> Id {
    Id::unique("prw reduced motion")
}

pub fn reduced_motion(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(reduced_motion_id()))
        .unwrap_or(false)
}

pub fn set_reduced_motion(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(reduced_motion_id(), on));
    let anim = if on { 0.0 } else { 0.1 };
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |s| s.animation_time = anim);
    }
}

pub fn forced_hover(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(forced_hover_id()))
        .unwrap_or(false)
}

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

pub fn tokens(ctx: &Context) -> &'static Palette {
    ctx.data(|d| d.get_temp::<&'static Palette>(palette_id()))
        .unwrap_or(&SPRING_NIGHT)
}

pub fn window_focused(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().focused).unwrap_or(true)
}

pub fn selected_fill(ctx: &Context) -> Color32 {
    let t = tokens(ctx);
    if window_focused(ctx) {
        t.selected
    } else {
        t.inactive_selected()
    }
}

pub fn brand_fill(ctx: &Context) -> Color32 {
    let t = tokens(ctx);
    if window_focused(ctx) {
        t.brand
    } else {
        t.inactive_brand()
    }
}

pub fn dialog_frame(style: &Style) -> Frame {
    Frame::popup(style)
        .inner_margin(DIALOG_PAD)
        .shadow(Shadow::NONE)
}

pub fn is_dark(palette: &Palette) -> bool {
    luma(palette.bg) < 128_000
}

pub fn code_wash(p: &Palette) -> Color32 {
    let wash = if is_dark(p) {
        CODE_WASH_DARK
    } else {
        CODE_WASH_LIGHT
    };
    p.text.gamma_multiply(wash)
}

pub fn day_hover(p: &Palette) -> Color32 {
    p.text.gamma_multiply(DAY_HOVER_WASH)
}

pub fn quiet_band(p: &Palette) -> Color32 {
    p.text.gamma_multiply(QUIET_BAND_WASH)
}

pub fn install(ctx: &Context, palette: &'static Palette) {
    let p = palette;
    let dark = is_dark(p);
    let theme = if dark { Theme::Dark } else { Theme::Light };
    ctx.data_mut(|d| d.insert_temp(palette_id(), palette));
    let reduced = reduced_motion(ctx);
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |s| {
        s.text_styles = [
            (TextStyle::Small, regular(BODY)),
            (TextStyle::Body, regular(BODY)),
            (
                TextStyle::Button,
                if p.shapes.bold_buttons {
                    semibold(BODY)
                } else {
                    regular(BODY)
                },
            ),
            (TextStyle::Monospace, FontId::monospace(12.0)),
            (TextStyle::Heading, semibold(TITLE)),
        ]
        .into();
        s.animation_time = if reduced { 0.0 } else { 0.1 };
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = GAP;
        s.spacing.button_padding = egui::vec2(8.0, 2.0);
        s.spacing.interact_size = egui::vec2(ROW, ROW);
        s.spacing.menu_margin = egui::Margin::same(4);
        s.spacing.scroll = egui::style::ScrollStyle {
            bar_width: SCROLL_BAR,
            floating_width: SCROLL_BAR_THIN,
            bar_inner_margin: SCROLL_BAR_INNER,
            bar_outer_margin: SCROLL_BAR_OUTER,
            floating_allocated_width: SCROLL_BAR + SCROLL_BAR_INNER + SCROLL_BAR_OUTER,
            foreground_color: true,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.25,
            interact_background_opacity: 0.45,
            dormant_handle_opacity: SCROLL_HANDLE_REST,
            active_handle_opacity: SCROLL_HANDLE_ACTIVE,
            interact_handle_opacity: SCROLL_HANDLE_DRAG,
            ..egui::style::ScrollStyle::floating()
        };
        s.spacing.scroll.kinetic.rubber_band = false;

        let v = &mut s.visuals;
        *v = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = p.bg;
        v.window_fill = p.panel;
        v.extreme_bg_color = p.well;
        v.text_edit_bg_color = Some(p.panel);
        v.faint_bg_color = p.head;
        v.code_bg_color = p.code_bg;
        v.window_stroke = Stroke::new(1.0, p.hair);
        v.menu_corner_radius = corner();
        v.window_corner_radius = corner();
        v.hyperlink_color = p.blue;
        v.override_text_color = Some(p.text);
        v.weak_text_color = Some(p.muted);
        v.selection.bg_fill = if dark {
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 60)
        } else {
            p.selected
        };
        v.selection.stroke = Stroke::new(1.0, p.text);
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
        w.inactive = state(p.face, p.raised_edge);
        w.hovered = state(p.hovered_fill, p.muted);
        w.active = state(p.active_fill, p.raised_edge);
        w.open = state(p.face, p.raised_edge);
    });
}
