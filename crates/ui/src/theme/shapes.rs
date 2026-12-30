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
