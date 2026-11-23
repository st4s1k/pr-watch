// The menu-bar panel's data: the wire types of `GET /api/panel` (the icon's look and count, the state in full, the four tiles
// with their first rows, the switches and the check interval's choices). `prw` works all of it out (`Panel` of prw-cards); the
// window draws it and works out nothing.
use crate::menuicon::IconLook;
use crate::myprs::null_default;
use prw_ui::theme::Tone;
use serde::Deserialize;

/// The colour `prw` gives a word of the panel: a state, a row's right-hand words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelTone {
    Grey,
    Blue,
    Green,
    Amber,
    Red,
    /// No colour of its own, which is how `prw` says none.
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

/// The state in full, as the panel's second line says it: "2 min ago", "Checking", "Shut down since 21:50".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelChip {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub since: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub tone: PanelTone,
    #[serde(deserialize_with = "null_default")]
    pub off: bool,
}

/// The right-hand words of a row and their colour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelRight {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: PanelTone,
}

/// One line of a tile's list: the repo, the title, how it stands and the PR's address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelRow {
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: u32,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub right: PanelRight,
}

/// One of the four tiles: `me`, `reviewing`, `queued` or `mine`. `more` is how many rows past the first five there are.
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

/// One switch of the panel's menu: `id` is the page's word without `-on` or `-off`.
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

/// One choice of the check interval: "manual", "1 min", "5 min".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelPreset {
    #[serde(deserialize_with = "null_default")]
    pub seconds: i64,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

/// The open errors the menu's Errors row counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelErrors {
    #[serde(deserialize_with = "null_default")]
    pub open: usize,
    pub worst: Option<String>,
}

/// A release that waits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelUpdate {
    #[serde(deserialize_with = "null_default")]
    pub version: String,
}

/// The whole `GET /api/panel` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelAnswer {
    #[serde(deserialize_with = "null_default")]
    pub configured: bool,
    #[serde(deserialize_with = "null_default")]
    pub your_turn: usize,
    #[serde(deserialize_with = "null_default")]
    pub needs_you: usize,
    /// The number after the icon: your turn and what needs your call.
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub look: IconLook,
    /// The icon's hover.
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    /// "2 need your call · 1 PR: your turn", or why there is none.
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "null_default")]
    pub state: PanelChip,
    #[serde(deserialize_with = "null_default")]
    pub off: bool,
    #[serde(deserialize_with = "null_default")]
    pub manual: bool,
    #[serde(deserialize_with = "null_default")]
    pub interval: i64,
    #[serde(deserialize_with = "null_default")]
    pub presets: Vec<PanelPreset>,
    #[serde(deserialize_with = "null_default")]
    pub tiles: Vec<PanelTile>,
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<PanelSwitch>,
    #[serde(deserialize_with = "null_default")]
    pub errors: PanelErrors,
    /// The review passes this Mac runs, "api #209": Quit and Shut down name them first.
    #[serde(deserialize_with = "null_default")]
    pub running: Vec<String>,
    pub update: Option<PanelUpdate>,
}

impl PanelAnswer {
    pub fn parse(body: &str) -> Result<PanelAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// The words of the interval in force: its preset's, else the seconds.
    pub fn every(&self) -> String {
        match self.presets.iter().find(|p| p.seconds == self.interval) {
            Some(preset) => preset.text.clone(),
            None => format!("{} s", self.interval),
        }
    }
}

/// A press of the panel that `prw` answers: Power on, Shut down, a check interval or a switch. Check now is the window's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelPress {
    PowerOn,
    /// Shut down; `review` is what a review that runs does (`finish` or `stop`), none when none runs.
    Shutdown {
        review: Option<String>,
    },
    Interval {
        seconds: i64,
    },
    Switch {
        id: String,
        on: bool,
    },
}
