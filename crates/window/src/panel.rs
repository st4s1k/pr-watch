// The menu-bar panel's data: the wire types of `GET /api/panel` (the icon's look and count, the state in full, the four tiles
// with their first rows, the switches and the check interval's choices). `prw` works all of it out (`Panel` of prw-cards); the
// window draws it and works out nothing.
use crate::logrow::LogRow;
use crate::menuicon::IconLook;
use crate::myprs::null_default;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::borrow::Cow;
use std::time::Duration;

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
        Some(Duration::from_secs(wait as u64))
    }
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

impl AsRef<str> for PanelPreset {
    fn as_ref(&self) -> &str {
        &self.text
    }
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

/// The press that sets the interval a pause from before had: "Back to 5 min".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelBack {
    #[serde(deserialize_with = "null_default")]
    pub seconds: i64,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

/// The note under the top bar once a pause from before has become Manual.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelPauseNote {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub back: Option<PanelBack>,
}

/// The press a banner offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BannerButton {
    /// Open Settings.
    Settings,
    /// Run it from here: the watcher of another copy comes to this one.
    Take,
    #[default]
    #[serde(other)]
    None,
}

/// The one line under the top bar: a config with a typo, a watcher that runs from another copy, GitHub out of reach.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelBanner {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub detail: String,
    /// `red`, or `amber` for a trouble that goes by itself.
    #[serde(deserialize_with = "null_default")]
    pub tone: PanelTone,
    #[serde(deserialize_with = "null_default")]
    pub button: BannerButton,
}

/// A line of a check's step, amber when it needs a look.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PanelLine {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub amber: bool,
}

/// One step of the check: Read GitHub, Write the cards, Act on each PR, Read Jira.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelStep {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    /// `done`, `running`, `waiting`, `failed` or `skipped`.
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

/// The check the status chip opens: its head (title and times), its steps and its foot (when the next one is).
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

/// The whole `GET /api/panel` answer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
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
    /// The version this copy runs, "v1.261.17": the top bar's button.
    #[serde(deserialize_with = "null_default")]
    pub version: String,
    pub pause_note: Option<PanelPauseNote>,
    pub banner: Option<PanelBanner>,
    #[serde(deserialize_with = "null_default")]
    pub check: PanelCheck,
}

impl PanelAnswer {
    pub fn parse(body: &str) -> Result<PanelAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// "it" for the one review that runs, "them" for several.
    pub fn them(&self) -> &'static str {
        if self.running.len() == 1 {
            "it"
        } else {
            "them"
        }
    }

    pub fn every(&self) -> Cow<'_, str> {
        match self.presets.iter().find(|p| p.seconds == self.interval) {
            Some(preset) => Cow::Borrowed(&preset.text),
            None => Cow::Owned(format!("{} s", self.interval)),
        }
    }

    pub fn seconds_of(&self, words: &str) -> Option<i64> {
        self.presets
            .iter()
            .find(|preset| preset.text == words)
            .map(|preset| preset.seconds)
    }
}

/// A press of the panel that `prw` answers: Power on, Shut down, a check interval, a switch, or one of the notices under the top
/// bar. Check now is the window's own.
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
    /// The note of a pause from before is read: it goes (the page's `pause-note-seen`).
    PauseNoteSeen,
    /// The watcher of another copy comes to this one (the page's `take-watcher`).
    TakeWatcher,
}
