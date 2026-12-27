use egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Frame, Id, Shadow, Stroke, Style,
    TextStyle, Theme,
};
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadLine {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickedRow {
    Fill,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopBarStrip {
    None,
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelHead {
    Plain,
    AccentTop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChosenMark {
    None,
    TopLine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioInk {
    Text,
    Brand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipStyle {
    Tinted,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchKnob {
    Contrast,
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shapes {
    pub picked_row: PickedRow,
    pub head_line: HeadLine,
    pub head_bump: u8,
    pub bold_buttons: bool,
    pub top_strip: TopBarStrip,
    pub panel_head: PanelHead,
    pub chosen_mark: ChosenMark,
    pub radio_ink: RadioInk,
    pub dot_halo: bool,
    pub chip_style: ChipStyle,
    pub switch_knob: SwitchKnob,
    pub line_parted: bool,
}

impl Shapes {
    pub const DEFAULT: Self = Self {
        picked_row: PickedRow::Fill,
        head_line: HeadLine::Top,
        head_bump: 0,
        bold_buttons: false,
        top_strip: TopBarStrip::None,
        panel_head: PanelHead::Plain,
        chosen_mark: ChosenMark::None,
        radio_ink: RadioInk::Text,
        dot_halo: true,
        chip_style: ChipStyle::Tinted,
        switch_knob: SwitchKnob::Contrast,
        line_parted: false,
    };
}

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
    selected: Color32::from_rgb(0x2d, 0x3e, 0x2f),
    hover: Color32::from_rgb(0x26, 0x2b, 0x2f),
    text: Color32::from_rgb(0xe8, 0xed, 0xed),
    muted: Color32::from_rgb(0xad, 0xb8, 0xbb),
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
    on_chrome_muted: Color32::from_rgb(0xad, 0xb8, 0xbb),
    chrome_hover: Color32::from_rgb(0x26, 0x2b, 0x2f),
    chrome_active: Color32::from_rgb(0x2b, 0x32, 0x37),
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
    rail_ink: Color32::from_rgb(0xad, 0xb8, 0xbb),
    shapes: Shapes::DEFAULT,
};

pub const DAY_HOVER_WASH: f32 = 0.08;
pub const QUIET_BAND_WASH: f32 = 0.04;

pub const INHERITED: Color32 = Color32::PLACEHOLDER;

impl Palette {
    pub fn named(&self) -> Vec<(&'static str, Color32)> {
        let mut out = self.named_base();
        out.extend_from_slice(&self.named_marks());
        out.extend_from_slice(&self.named_controls());
        out
    }

    fn named_base(&self) -> Vec<(&'static str, Color32)> {
        vec![
            ("chrome", self.chrome),
            ("side", self.side),
            ("bg", self.bg),
            ("head", self.head),
            ("story_band", self.story_band),
            ("stripe", self.stripe),
            ("panel", self.panel),
            ("raised", self.raised),
            ("code_bg", self.code_bg),
            ("well", self.well),
            ("edge", self.edge),
            ("hair", self.hair),
            ("raised_edge", self.raised_edge),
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
            ("green_wash", self.green_wash),
            ("green_edge", self.green_edge),
            ("blue_wash", self.blue_wash),
            ("blue_edge", self.blue_edge),
            ("red_wash", self.red_wash),
            ("red_edge", self.red_edge),
            ("hovered_fill", self.hovered_fill),
            ("active_fill", self.active_fill),
            ("knob", self.knob),
            ("on_chrome", self.on_chrome),
            ("on_chrome_muted", self.on_chrome_muted),
            ("chrome_hover", self.chrome_hover),
            ("chrome_active", self.chrome_active),
            ("guide", self.guide),
        ]
    }

    fn named_marks(&self) -> [(&'static str, Color32); 9] {
        [
            ("band_hover", self.band_hover),
            ("picked", self.picked),
            ("blue_mark", self.blue_mark),
            ("amber_mark", self.amber_mark),
            ("green_mark", self.green_mark),
            ("red_mark", self.red_mark),
            ("violet_mark", self.violet_mark),
            ("prwatch_mark", self.prwatch_mark),
            ("sessions_mark", self.sessions_mark),
        ]
    }

    fn named_controls(&self) -> [(&'static str, Color32); 16] {
        [
            ("brand", self.brand),
            ("brand_edge", self.brand_edge),
            ("focus", self.focus),
            ("bar_line", self.bar_line),
            ("top_strip", self.top_strip),
            ("foot", self.foot),
            ("card", self.card),
            ("pane_head", self.pane_head),
            ("face", self.face),
            ("main_fill", self.main_fill),
            ("main_ink", self.main_ink),
            ("main_hover", self.main_hover),
            ("power_fill", self.power_fill),
            ("power_edge", self.power_edge),
            ("chip_fill", self.chip_fill),
            ("rail_ink", self.rail_ink),
        ]
    }
}

#[derive(Clone, Copy)]
pub struct Roles {
    pub chrome: Color32,
    pub side: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub line: Color32,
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

#[derive(Clone, Copy)]
pub struct Marks {
    pub blue: Color32,
    pub amber: Color32,
    pub green: Color32,
    pub red: Color32,
    pub violet: Color32,
    pub teal: Color32,
    pub orange: Color32,
}

pub const fn hex(v: u32) -> Color32 {
    let [_, r, g, b] = v.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

const LINEAR_MILLIONTHS: [u32; 256] = [
    0, 304, 607, 911, 1214, 1518, 1821, 2125, 2428, 2732, 3035, 3347, 3677, 4025, 4391, 4777, 5182,
    5605, 6049, 6512, 6995, 7499, 8023, 8568, 9134, 9721, 10330, 10960, 11612, 12286, 12983, 13702,
    14444, 15209, 15996, 16807, 17642, 18500, 19382, 20289, 21219, 22174, 23153, 24158, 25187,
    26241, 27321, 28426, 29557, 30713, 31896, 33105, 34340, 35601, 36889, 38204, 39546, 40915,
    42311, 43735, 45186, 46665, 48172, 49707, 51269, 52861, 54480, 56128, 57805, 59511, 61246,
    63010, 64803, 66626, 68478, 70360, 72272, 74214, 76185, 78187, 80220, 82283, 84376, 86500,
    88656, 90842, 93059, 95307, 97587, 99899, 102242, 104616, 107023, 109462, 111932, 114435,
    116971, 119538, 122139, 124772, 127438, 130136, 132868, 135633, 138432, 141263, 144128, 147027,
    149960, 152926, 155926, 158961, 162029, 165132, 168269, 171441, 174647, 177888, 181164, 184475,
    187821, 191202, 194618, 198069, 201556, 205079, 208637, 212231, 215861, 219526, 223228, 226966,
    230740, 234551, 238398, 242281, 246201, 250158, 254152, 258183, 262251, 266356, 270498, 274677,
    278894, 283149, 287441, 291771, 296138, 300544, 304987, 309469, 313989, 318547, 323143, 327778,
    332452, 337164, 341914, 346704, 351533, 356400, 361307, 366253, 371238, 376262, 381326, 386429,
    391572, 396755, 401978, 407240, 412543, 417885, 423268, 428690, 434154, 439657, 445201, 450786,
    456411, 462077, 467784, 473531, 479320, 485150, 491021, 496933, 502886, 508881, 514918, 520996,
    527115, 533276, 539479, 545724, 552011, 558340, 564712, 571125, 577580, 584078, 590619, 597202,
    603827, 610496, 617207, 623960, 630757, 637597, 644480, 651406, 658375, 665387, 672443, 679542,
    686685, 693872, 701102, 708376, 715694, 723055, 730461, 737910, 745404, 752942, 760525, 768151,
    775822, 783538, 791298, 799103, 806952, 814847, 822786, 830770, 838799, 846873, 854993, 863157,
    871367, 879622, 887923, 896269, 904661, 913099, 921582, 930111, 938686, 947307, 955973, 964686,
    973445, 982251, 991102, 1000000,
];

const fn lum_millionths(c: Color32) -> u64 {
    (2126 * LINEAR_MILLIONTHS[c.r() as usize] as u64
        + 7152 * LINEAR_MILLIONTHS[c.g() as usize] as u64
        + 722 * LINEAR_MILLIONTHS[c.b() as usize] as u64)
        / 10_000
}

const fn contrast_at_least(a: Color32, b: Color32, min_hundredths: u64) -> bool {
    let la = lum_millionths(a);
    let lb = lum_millionths(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    100 * (hi + 50_000) >= min_hundredths * (lo + 50_000)
}

const fn on_const(fill: Color32) -> Color32 {
    let dark = hex(0x0b_14_1d);
    let light = hex(0xff_ff_ff);
    let lf = lum_millionths(fill);
    let ld = lum_millionths(dark);
    let ll = lum_millionths(light);
    let (hi_d, lo_d) = if lf >= ld { (lf, ld) } else { (ld, lf) };
    let (hi_l, lo_l) = if ll >= lf { (ll, lf) } else { (lf, ll) };
    if (hi_d + 50_000) * (lo_l + 50_000) >= (hi_l + 50_000) * (lo_d + 50_000) {
        dark
    } else {
        light
    }
}

const fn derive_raised_edge(
    line: Color32,
    text: Color32,
    bg: Color32,
    panel: Color32,
    side: Color32,
    raised: Color32,
    selected: Color32,
) -> Color32 {
    let mut step = 1;
    while step <= 20 {
        let cand = mix(line, text, step * 5);
        if contrast_at_least(cand, bg, 305)
            && contrast_at_least(cand, panel, 305)
            && contrast_at_least(cand, side, 305)
            && contrast_at_least(cand, raised, 305)
            && contrast_at_least(cand, selected, 305)
        {
            return cand;
        }
        step += 1;
    }
    text
}

const fn derive_light_raised_edge(
    line: Color32,
    text: Color32,
    bg: Color32,
    panel: Color32,
    card: Color32,
) -> Color32 {
    let mut pct = 1;
    while pct <= 100 {
        let cand = mix(line, text, pct);
        if contrast_at_least(cand, bg, 305)
            && contrast_at_least(cand, panel, 305)
            && contrast_at_least(cand, card, 305)
        {
            return cand;
        }
        pct += 1;
    }
    text
}

const fn derive_light_red_edge(
    panel: Color32,
    bg: Color32,
    chrome: Color32,
    red: Color32,
) -> Color32 {
    let light_chrome = luma(chrome) >= 128_000;
    let mut pct = 50;
    while pct <= 100 {
        let cand = mix(panel, red, pct);
        if contrast_at_least(cand, panel, 305)
            && contrast_at_least(cand, bg, 305)
            && (!light_chrome || contrast_at_least(cand, chrome, 305))
        {
            return cand;
        }
        pct += 1;
    }
    red
}

pub fn contrast(a: Color32, b: Color32) -> f32 {
    let la = lum_millionths(a).to_f64().unwrap_or(1_000_000.0) / 1_000_000.0;
    let lb = lum_millionths(b).to_f64().unwrap_or(1_000_000.0) / 1_000_000.0;
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    ((hi + 0.05) / (lo + 0.05)).to_f32().unwrap_or(1.0)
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

pub fn ink_on(bg: Color32) -> Color32 {
    on_const(bg)
}

pub const OFF_INK_PCT: u32 = 76;

pub fn off_ink(p: &Palette) -> Color32 {
    mix(p.stripe, p.text, OFF_INK_PCT)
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

impl Palette {
    const fn chrome_tokens(r: Roles, inverted_chrome: bool) -> [Color32; 4] {
        let on_chrome = if inverted_chrome {
            hex(0xff_ff_ff)
        } else {
            r.text
        };
        let on_chrome_muted = if inverted_chrome {
            hex(0xf0_f7_fb)
        } else {
            r.muted
        };
        let chrome_hover = if inverted_chrome {
            mix(r.chrome, hex(0x00_00_00), 10)
        } else {
            mix(r.chrome, r.text, 6)
        };
        let chrome_active = if inverted_chrome {
            mix(r.chrome, hex(0x00_00_00), 18)
        } else {
            mix(r.chrome, r.text, 12)
        };
        [on_chrome, on_chrome_muted, chrome_hover, chrome_active]
    }

    const fn from_roles_controls(mut p: Palette, r: Roles) -> Palette {
        p.brand = r.green;
        p.brand_edge = r.green;
        p.focus = r.green;
        p.bar_line = r.chrome;
        p.top_strip = r.chrome;
        p.foot = r.chrome;
        p.card = p.head;
        p.pane_head = p.head;
        p.face = r.raised;
        p.main_fill = r.green;
        p.main_ink = on_const(r.green);
        p.main_hover = mix(r.green, r.text, 20);
        p.power_fill = p.red_wash;
        p.power_edge = p.red_edge;
        p.chip_fill = r.raised;
        p.rail_ink = r.muted;
        p.shapes = Shapes::DEFAULT;
        p
    }

    pub const fn from_roles(r: Roles) -> Palette {
        let dark = luma(r.bg) < 128_000;
        let inverted_chrome = !dark && luma(r.chrome) < 128_000;
        let fill = mix(r.raised, r.text, if dark { 6 } else { 10 });
        let press = mix(r.raised, r.text, if dark { 11 } else { 16 });
        let [on_chrome, on_chrome_muted, chrome_hover, chrome_active] =
            Self::chrome_tokens(r, inverted_chrome);
        let mut p = SPRING_NIGHT;
        p.chrome = r.chrome;
        p.side = r.side;
        p.bg = r.bg;
        p.head = mix(r.bg, r.text, if dark { 5 } else { 9 });
        p.story_band = mix(r.bg, r.text, if dark { 8 } else { 13 });
        p.stripe = mix(r.bg, r.text, 3);
        p.panel = r.panel;
        p.raised = r.raised;
        p.code_bg = mix(
            r.bg,
            if dark { hex(0x00_00_00) } else { r.text },
            if dark { 28 } else { 14 },
        );
        p.well = mix(
            r.bg,
            if dark { hex(0x00_00_00) } else { r.text },
            if dark { 14 } else { 7 },
        );
        p.edge = r.line;
        p.hair = r.line;
        p.raised_edge =
            derive_raised_edge(r.line, r.text, r.bg, r.panel, r.side, r.raised, r.selected);
        p.selected = r.selected;
        p.hover = fill;
        p.text = r.text;
        p.muted = r.muted;
        p.faint = r.faint;
        p.dim = mix(r.bg, r.text, 35);
        p.blue = r.blue;
        p.amber = r.amber;
        p.green = r.green;
        p.red = r.red;
        p.violet = r.violet;
        p.builds = r.blue;
        p.prwatch = r.teal;
        p.sessions = r.orange;
        p.green_wash = mix(r.bg, r.green, 16);
        p.green_edge = mix(r.bg, r.green, 42);
        p.blue_wash = mix(r.bg, r.blue, 16);
        p.blue_edge = mix(r.bg, r.blue, 42);
        p.red_wash = mix(r.bg, r.red, 16);
        p.red_edge = mix(r.bg, r.red, 42);
        p.hovered_fill = fill;
        p.active_fill = press;
        p.knob = hex(0xff_ff_ff);
        p.on_chrome = on_chrome;
        p.on_chrome_muted = on_chrome_muted;
        p.chrome_hover = chrome_hover;
        p.chrome_active = chrome_active;
        p.guide = mix(r.line, r.faint, if dark { 60 } else { 62 });
        p.band_hover = fill;
        p.picked = r.raised;
        p.blue_mark = r.blue;
        p.amber_mark = r.amber;
        p.green_mark = r.green;
        p.red_mark = r.red;
        p.violet_mark = r.violet;
        p.prwatch_mark = r.teal;
        p.sessions_mark = r.orange;
        Self::from_roles_controls(p, r)
    }

    pub const fn on_light(r: Roles, m: Marks) -> Palette {
        let mut p = Palette::from_roles(r);
        let hover = mix(r.bg, r.line, 34);
        let press = mix(r.bg, r.line, 70);
        p.head = r.side;
        p.story_band = mix(r.side, r.line, 18);
        p.stripe = mix(r.bg, r.side, 50);
        p.well = r.side;
        p.code_bg = mix(r.side, r.line, 18);
        p.hover = hover;
        p.hovered_fill = hover;
        p.active_fill = press;
        p.band_hover = mix(r.bg, r.line, 50);
        p.picked = press;
        if luma(r.chrome) >= 128_000 {
            p.chrome_hover = mix(r.chrome, r.line, 30);
            p.chrome_active = mix(r.chrome, r.line, 60);
        }
        p.green_wash = mix(r.panel, m.green, 14);
        p.blue_wash = mix(r.panel, m.blue, 14);
        p.red_wash = mix(r.panel, m.red, 12);
        p.green_edge = mix(r.panel, m.green, 55);
        p.blue_edge = mix(r.panel, m.blue, 45);
        p.red_edge = derive_light_red_edge(r.panel, r.bg, r.chrome, r.red);
        p.raised_edge = derive_light_raised_edge(r.line, r.text, r.bg, r.panel, r.side);
        p.guide = mix(r.line, r.faint, 30);
        p.blue_mark = m.blue;
        p.amber_mark = m.amber;
        p.green_mark = m.green;
        p.red_mark = m.red;
        p.violet_mark = m.violet;
        p.prwatch_mark = m.teal;
        p.sessions_mark = m.orange;
        p.focus = r.text;
        p.power_fill = p.red_wash;
        p.power_edge = p.red_edge;
        p.card = p.head;
        p.pane_head = p.head;
        p
    }

    pub const fn spring_d2() -> Palette {
        let white = hex(0xffffff);
        let line = hex(0xd9e9e9);
        let second = hex(0xf4f8fa);
        let third = hex(0xebf2f2);
        let mut p = SPRING_NIGHT;
        p.chrome = white;
        p.side = white;
        p.bg = white;
        p.panel = white;
        p.head = white;
        p.story_band = white;
        p.pane_head = white;
        p.face = white;
        p.raised = second;
        p.card = second;
        p.foot = third;
        p.code_bg = third;
        p.well = hex(0xf8fbfc);
        p.stripe = hex(0xfafcfd);
        p.selected = hex(0xf1f6f9);
        p.picked = p.selected;
        p.hover = hex(0xf7fafb);
        p.band_hover = p.hover;
        p.hovered_fill = third;
        p.active_fill = line;
        p.edge = line;
        p.hair = line;
        p.bar_line = line;
        p.text = hex(0x191e1e);
        p.raised_edge = derive_light_raised_edge(line, p.text, p.bg, p.panel, p.card);
        p.guide = hex(0xa3b3b1);
        p.rail_ink = hex(0x191e1e);
        p.muted = hex(0x5a6865);
        p.faint = hex(0x5f6d6a);
        p.on_chrome = p.text;
        p.on_chrome_muted = p.muted;
        p.dim = mix(hex(0xf6f9f9), p.text, 35);
        p.blue = hex(0x086dc3);
        p.builds = p.blue;
        p.amber = hex(0x9a5a06);
        p.green = hex(0x2f7a17);
        p.red = hex(0xb42318);
        p.violet = hex(0x733fcd);
        p.prwatch = hex(0x07727e);
        p.sessions = hex(0xad3d0d);
        Self::spring_d2_controls(p)
    }

    const fn spring_d2_controls(mut p: Palette) -> Palette {
        let white = hex(0xffffff);
        p.blue_mark = hex(0x4090e2);
        p.amber_mark = hex(0xd17300);
        p.green_mark = hex(0x53981e);
        p.red_mark = hex(0xe75746);
        p.violet_mark = hex(0x9a6bfc);
        p.prwatch_mark = hex(0x0096a6);
        p.sessions_mark = hex(0xd9653c);
        p.green_wash = mix(white, p.green_mark, 14);
        p.green_edge = mix(white, p.green_mark, 55);
        p.blue_wash = mix(white, p.blue_mark, 12);
        p.blue_edge = mix(white, p.blue_mark, 45);
        p.red_wash = mix(white, p.red_mark, 12);
        p.red_edge = mix(white, p.red_mark, 50);
        p.chrome_hover = hex(0xe4eded);
        p.chrome_active = hex(0xdfebeb);
        p.brand = hex(0x6db33f);
        p.brand_edge = hex(0x4f941c);
        p.focus = hex(0x3f8a1f);
        p.top_strip = hex(0x6db33f);
        p.chip_fill = hex(0x80ea6e);
        p.main_fill = p.text;
        p.main_ink = white;
        p.main_hover = hex(0x3b4545);
        p.power_fill = white;
        p.power_edge = p.red;
        p.knob = white;
        p.shapes = Shapes {
            picked_row: PickedRow::Bar,
            head_line: HeadLine::Bottom,
            head_bump: 2,
            bold_buttons: true,
            top_strip: TopBarStrip::Accent,
            panel_head: PanelHead::AccentTop,
            chosen_mark: ChosenMark::TopLine,
            radio_ink: RadioInk::Brand,
            dot_halo: false,
            chip_style: ChipStyle::Solid,
            switch_knob: SwitchKnob::White,
            line_parted: true,
        };
        p
    }

    pub fn pill_ground(&self, ink: Color32, wash: f32) -> Color32 {
        self.panel.lerp_to_gamma(self.mark(ink), wash)
    }

    pub fn mark(&self, ink: Color32) -> Color32 {
        if ink == self.builds {
            return if is_dark(self) {
                self.builds
            } else {
                self.blue_mark
            };
        }
        [
            (self.blue, self.blue_mark),
            (self.amber, self.amber_mark),
            (self.green, self.green_mark),
            (self.red, self.red_mark),
            (self.violet, self.violet_mark),
            (self.prwatch, self.prwatch_mark),
            (self.sessions, self.sessions_mark),
        ]
        .into_iter()
        .find(|(from, _)| *from == ink)
        .map_or(ink, |(_, to)| to)
    }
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
