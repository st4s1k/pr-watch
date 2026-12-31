use egui::Color32;

use super::contrast::{
    derive_chrome_edge, derive_light_raised_edge, derive_light_red_edge, derive_raised_edge,
    on_const,
};
use super::{
    hex, is_dark, luma, mix, ChipStyle, ChosenMark, HeadLine, Palette, PanelHead, PickedRow,
    RadioInk, Shapes, SwitchKnob, TopBarStrip, SPRING_NIGHT,
};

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
            ("chrome_edge", self.chrome_edge),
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
        p.chrome_edge = derive_chrome_edge(r.chrome, on_chrome);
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
        p.selected = hex(0xebf1f4);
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
        p.chrome_edge = derive_chrome_edge(p.chrome, p.on_chrome);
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

    pub fn inactive_selected(&self) -> Color32 {
        if is_dark(self) {
            self.raised
        } else {
            mix(self.bg, self.edge, 55)
        }
    }

    pub fn inactive_picked(&self) -> Color32 {
        if is_dark(self) {
            mix(self.bg, self.raised, 65)
        } else {
            mix(self.bg, self.edge, 40)
        }
    }

    pub fn inactive_brand(&self) -> Color32 {
        self.raised_edge
    }

    pub fn inactive_main_fill(&self) -> Color32 {
        if super::contrast(super::ink_on(self.muted), self.muted) >= 4.5
            && super::contrast(self.muted, self.bg) >= 3.0
            && super::contrast(self.muted, self.panel) >= 3.0
        {
            return self.muted;
        }
        for pct in (10..=100).step_by(10) {
            let cand = mix(self.muted, self.text, pct);
            if super::contrast(super::ink_on(cand), cand) >= 4.5
                && super::contrast(cand, self.bg) >= 3.0
                && super::contrast(cand, self.panel) >= 3.0
            {
                return cand;
            }
        }
        self.raised_edge
    }

    pub fn inactive_main_ink(&self) -> Color32 {
        super::ink_on(self.inactive_main_fill())
    }

    pub fn inactive_main_hover(&self) -> Color32 {
        mix(self.inactive_main_fill(), self.text, 20)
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

    pub fn text_ink(&self, colour: Color32) -> Color32 {
        [
            (self.blue_mark, self.blue),
            (self.amber_mark, self.amber),
            (self.green_mark, self.green),
            (self.red_mark, self.red),
            (self.violet_mark, self.violet),
            (self.prwatch_mark, self.prwatch),
            (self.sessions_mark, self.sessions),
        ]
        .into_iter()
        .find(|(from, _)| *from == colour)
        .map_or(colour, |(_, to)| to)
    }
}
