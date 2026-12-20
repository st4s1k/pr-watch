use prw_answers::logs::LogLine;
pub use prw_answers::panel::{
    Badge, BannerButton, IconLook, PanelAfterHours, PanelAnswer, PanelBack, PanelBanner,
    PanelCheck, PanelChip, PanelCliSource, PanelErrors, PanelHours, PanelLine, PanelPauseNote,
    PanelPreset, PanelPress, PanelProviderNote, PanelRight, PanelRow, PanelSpan, PanelStep,
    PanelSwitch, PanelTile, PanelTone, PanelUpdate,
};
use prw_ui::theme::Tone;

pub trait PanelToneUi {
    fn tone(self) -> Tone;
}

impl PanelToneUi for PanelTone {
    fn tone(self) -> Tone {
        match self {
            PanelTone::Plain => Tone::Plain,
            PanelTone::Grey => Tone::Muted,
            PanelTone::Blue => Tone::Blue,
            PanelTone::Green => Tone::Green,
            PanelTone::Amber => Tone::Amber,
            PanelTone::Red => Tone::Red,
        }
    }
}

pub trait PanelChipUi {
    fn words(&self, now: i64) -> String;
}

impl PanelChipUi for PanelChip {
    fn words(&self, now: i64) -> String {
        self.at
            .map_or_else(|| self.text.clone(), |at| LogLine::ago(at, now))
    }
}
