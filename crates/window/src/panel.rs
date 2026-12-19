use crate::logrow::LogRow;
use crate::menuicon::IconLook;
use crate::myprs::null_default;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::borrow::Cow;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelTone {
    Grey,
    Blue,
    Green,
    Amber,
    Red,
    #[default]
    #[serde(other)]
    Plain,
}

impl PanelTone {
    pub fn tone(self) -> Tone {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelChip {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub since: Option<String>,
    pub at: Option<i64>,
    #[serde(deserialize_with = "null_default")]
    pub tone: PanelTone,
    #[serde(deserialize_with = "null_default")]
    pub off: bool,
}

impl PanelChip {
    pub fn words(&self, now: i64) -> String {
        self.at
            .map_or_else(|| self.text.clone(), |at| LogRow::ago(at, now))
    }

    pub fn next_change(&self, now: i64) -> Option<Duration> {
        let age = now - self.at?;
        let wait = if age < 60 { 1 } else { 60 - (age + 30) % 60 };
        Some(Duration::from_secs(wait.cast_unsigned()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelRight {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: PanelTone,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelRow {
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub right: PanelRight,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelTile {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub caption: String,
    #[serde(deserialize_with = "null_default")]
    pub more: usize,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<PanelRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelSwitch {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
}

impl PanelSwitch {
    pub fn label_parts(&self) -> (&str, Option<&str>) {
        match self.name.find(" \u{b7} ") {
            Some(at) => (&self.name[..at], Some(&self.name[at..])),
            None => (&self.name, None),
        }
    }

    pub fn accessible_name(&self) -> &str {
        self.label_parts().0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelPreset {
    #[serde(deserialize_with = "null_default")]
    pub seconds: i64,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

impl AsRef<str> for PanelPreset {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelErrors {
    #[serde(deserialize_with = "null_default")]
    pub open: usize,
    pub worst: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelUpdate {
    #[serde(deserialize_with = "null_default")]
    pub version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelBack {
    #[serde(deserialize_with = "null_default")]
    pub seconds: i64,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelPauseNote {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub back: Option<PanelBack>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelProviderNote {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelCliSource {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub hover: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BannerButton {
    Settings,
    Take,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelBanner {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub detail: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: PanelTone,
    #[serde(deserialize_with = "null_default")]
    pub button: BannerButton,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PanelSpan {
    pub from: f32,
    pub to: f32,
    #[serde(deserialize_with = "null_default")]
    pub slow: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PanelLine {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub amber: bool,
    pub bar: Option<PanelSpan>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelStep {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    #[serde(deserialize_with = "null_default")]
    pub seconds: f64,
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    pub at_once: Option<u32>,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<PanelLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PanelCheck {
    #[serde(deserialize_with = "null_default")]
    pub head: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<PanelStep>,
    #[serde(deserialize_with = "null_default")]
    pub foot: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelAfterHours {
    #[serde(deserialize_with = "null_default")]
    pub every: i64,
    #[serde(deserialize_with = "null_default")]
    pub next: String,
    #[serde(deserialize_with = "null_default")]
    pub from: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelHours {
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub from: String,
    #[serde(deserialize_with = "null_default")]
    pub to: String,
    #[serde(deserialize_with = "null_default")]
    pub after_every: i64,
}

impl PanelHours {
    pub fn switch_label(&self) -> String {
        format!("Working hours \u{b7} {}\u{2013}{}", self.from, self.to)
    }
}

impl Default for PanelHours {
    fn default() -> Self {
        Self {
            on: false,
            from: "08:00".into(),
            to: "19:00".into(),
            after_every: 3600,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelAnswer {
    #[serde(deserialize_with = "null_default")]
    pub configured: bool,
    #[serde(deserialize_with = "null_default")]
    pub your_turn: usize,
    #[serde(deserialize_with = "null_default")]
    pub needs_you: usize,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub look: IconLook,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub panel_line: String,
    #[serde(deserialize_with = "null_default")]
    pub state: PanelChip,
    #[serde(deserialize_with = "null_default")]
    pub off: bool,
    #[serde(deserialize_with = "null_default")]
    pub manual: bool,
    #[serde(deserialize_with = "null_default")]
    pub interval: i64,
    pub after_hours: Option<PanelAfterHours>,
    #[serde(deserialize_with = "null_default")]
    pub hours: PanelHours,
    #[serde(deserialize_with = "null_default")]
    pub presets: Vec<PanelPreset>,
    #[serde(deserialize_with = "null_default")]
    pub tiles: Vec<PanelTile>,
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<PanelSwitch>,
    #[serde(deserialize_with = "null_default")]
    pub errors: PanelErrors,
    #[serde(deserialize_with = "null_default")]
    pub running: Vec<String>,
    pub update: Option<PanelUpdate>,
    pub plus_migration: Option<bool>,
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    #[serde(deserialize_with = "null_default")]
    pub cli_source: PanelCliSource,
    pub pause_note: Option<PanelPauseNote>,
    pub provider_note: Option<PanelProviderNote>,
    pub banner: Option<PanelBanner>,
    #[serde(deserialize_with = "null_default")]
    pub check: PanelCheck,
}

impl PanelAnswer {
    pub fn pick_every(&mut self, after: bool, seconds: i64) {
        if !after {
            self.interval = seconds;
            if self.after_hours.is_none() {
                self.manual = seconds == 0;
            }
            return;
        }
        self.hours.after_every = seconds;
        if let Some(night) = &mut self.after_hours {
            night.every = seconds;
            self.manual = seconds == 0;
            if seconds == 0 {
                night.next.clear();
            }
        }
    }

    pub fn parse(body: &str) -> Result<PanelAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn them(&self) -> &'static str {
        if self.running.len() == 1 {
            "it"
        } else {
            "them"
        }
    }

    pub fn interval_label(&self, seconds: i64) -> Cow<'_, str> {
        match self.presets.iter().find(|p| p.seconds == seconds) {
            Some(preset) => Cow::Borrowed(&preset.text),
            None => Cow::Owned(format!("{seconds} s")),
        }
    }

    pub fn every(&self) -> Cow<'_, str> {
        self.interval_label(self.interval)
    }

    pub fn after_every(&self) -> i64 {
        self.after_hours
            .as_ref()
            .map_or(self.hours.after_every, |after| after.every)
    }

    pub fn popover_interval_label(&self) -> String {
        if let Some(after) = &self.after_hours {
            if !after.from.is_empty() {
                return format!("until {}", after.from);
            }
            return self.interval_label(after.every).into_owned();
        }
        self.every().into_owned()
    }

    pub fn interval_pill(&self) -> String {
        if let Some(after) = &self.after_hours {
            format!("After hours \u{b7} {}", self.interval_label(after.every))
        } else if self.hours.on {
            fn short(time: &str) -> &str {
                time.strip_suffix(":00").unwrap_or(time)
            }
            format!(
                "{} \u{b7} {}\u{2013}{}",
                self.every(),
                short(&self.hours.from),
                short(&self.hours.to)
            )
        } else {
            self.every().into_owned()
        }
    }

    pub fn interval_tip(&self) -> String {
        if let Some(after) = &self.after_hours {
            if after.from.is_empty() {
                "Outside working hours".into()
            } else {
                format!("Outside working hours until {}", after.from)
            }
        } else {
            "How often PR Watch checks GitHub".into()
        }
    }

    pub fn seconds_of(&self, words: &str) -> Option<i64> {
        self.presets
            .iter()
            .find(|preset| preset.text == words)
            .map(|preset| preset.seconds)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelPress {
    PowerOn,
    Shutdown {
        review: Option<String>,
    },
    Interval {
        after: bool,
        seconds: i64,
    },
    Hours {
        from: String,
        to: String,
        on: Option<bool>,
    },
    Switch {
        id: String,
        on: bool,
    },
    PauseNoteSeen,
    ProviderNoteSeen,
    DismissPlusMigration,
    TakeWatcher,
}
