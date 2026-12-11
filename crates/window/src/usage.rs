use crate::myprs::null_default;
use crate::prw::Prw;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UsageKind {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub facts: String,
    #[serde(deserialize_with = "null_default")]
    pub share: String,
}

pub const NO_LIMIT: &str = "No limit";
pub const STOP_OFF: &str = "Off";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageLimits {
    pub week: Option<f64>,
    pub window: Option<f64>,
    pub stop_week: Option<f64>,
    pub stop_window: Option<f64>,
    #[serde(deserialize_with = "null_default")]
    pub resume: bool,
    pub gap: Option<f64>,
    #[serde(deserialize_with = "null_default")]
    pub shares: Vec<u32>,
    #[serde(deserialize_with = "null_default")]
    pub stops: Vec<u32>,
    #[serde(skip)]
    pub share_words: Vec<String>,
    #[serde(skip)]
    pub stop_words: Vec<String>,
}

impl UsageLimits {
    fn words(none: &str, choices: &[u32]) -> Vec<String> {
        std::iter::once(none.to_string())
            .chain(choices.iter().map(|n| format!("{n} %")))
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageTick {
    pub x: f64,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageRing {
    pub x: f64,
    pub y: f64,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageMark {
    pub x: f64,
    pub y: Option<f64>,
    #[serde(deserialize_with = "null_default")]
    pub time: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageView {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    pub ymin: f64,
    pub ymax: f64,
    #[serde(deserialize_with = "null_default")]
    pub yticks: Vec<f64>,
    #[serde(deserialize_with = "null_default")]
    pub xticks: Vec<UsageTick>,
    #[serde(deserialize_with = "null_default")]
    pub budget: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub used: Vec<[f64; 2]>,
    pub resume: Option<Vec<[f64; 2]>>,
    pub zig: Option<Vec<[f64; 2]>>,
    pub now: Option<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub rings: Vec<UsageRing>,
    pub out: Option<UsageMark>,
    pub catch: Option<UsageMark>,
    #[serde(deserialize_with = "null_default")]
    pub texts: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageChart {
    pub week: UsageView,
    pub day: UsageView,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgyMeter {
    #[serde(deserialize_with = "null_default")]
    pub group: String,
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub window: String,
    pub remaining_percent: f64,
    pub used_percent: f64,
    #[serde(deserialize_with = "null_default")]
    pub reset_time: String,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UsageProviders {
    #[serde(rename = "hasClaude", default = "default_true")]
    pub claude: bool,
    #[serde(rename = "hasAgy", deserialize_with = "null_default")]
    pub agy: bool,
}

impl Default for UsageProviders {
    fn default() -> Self {
        Self {
            claude: true,
            agy: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageAnswer {
    #[serde(deserialize_with = "null_default")]
    pub ok: bool,
    #[serde(flatten)]
    pub providers: UsageProviders,
    #[serde(deserialize_with = "null_default")]
    pub message: String,
    #[serde(deserialize_with = "null_default")]
    pub read: bool,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub kinds: Vec<UsageKind>,
    pub failed: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub spend: String,
    #[serde(deserialize_with = "null_default")]
    pub limits: UsageLimits,
    #[serde(deserialize_with = "null_default")]
    pub head: String,
    #[serde(deserialize_with = "null_default")]
    pub waits: String,
    #[serde(rename = "agyLine", deserialize_with = "null_default")]
    pub agy_line: String,
    #[serde(rename = "agyMeters", deserialize_with = "null_default")]
    pub agy_meters: Vec<AgyMeter>,
    pub chart: Option<UsageChart>,
}

impl UsageAnswer {
    pub fn parse(body: &str) -> Result<UsageAnswer, serde_json::Error> {
        let mut answer: UsageAnswer = serde_json::from_str(body)?;
        let limits = &mut answer.limits;
        limits.share_words = UsageLimits::words(NO_LIMIT, &limits.shares);
        limits.stop_words = UsageLimits::words(STOP_OFF, &limits.stops);
        Ok(answer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsageKey {
    Read,
    Window,
    Week,
    StopWindow,
    StopWeek,
    Resume,
    Gap,
}

impl UsageKey {
    pub fn key(self) -> &'static str {
        match self {
            UsageKey::Read => "usage.read",
            UsageKey::Window => "usage.window",
            UsageKey::Week => "usage.week",
            UsageKey::StopWindow => "usage.stop_window",
            UsageKey::StopWeek => "usage.stop_week",
            UsageKey::Resume => "usage.resume",
            UsageKey::Gap => "usage.gap",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartView {
    #[default]
    Week,
    Day,
}

impl ChartView {
    pub const ALL: [ChartView; 2] = [ChartView::Week, ChartView::Day];

    pub fn word(self) -> &'static str {
        match self {
            ChartView::Week => "Week",
            ChartView::Day => "Day",
        }
    }
}

type Reading = Receiver<Result<UsageAnswer, String>>;
type Saving = Receiver<Result<String, String>>;

#[derive(Default)]
pub struct UsageState {
    pub answer: Option<UsageAnswer>,
    pub failed: Option<String>,
    pub view: ChartView,
    pub gap_draft: Option<String>,
    pub refusals: BTreeMap<UsageKey, String>,
    pending: BTreeMap<UsageKey, String>,
    saving: Vec<(UsageKey, Saving)>,
    reading: Option<Reading>,
    again: bool,
    was_shown: bool,
}

impl UsageState {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || !self.saving.is_empty()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.usage());
        }
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.ask(prw);
        }
        self.was_shown = shown;
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.again = true;
        self.ask(prw);
    }

    pub fn shown(&self, key: UsageKey) -> Option<&str> {
        self.pending.get(&key).map(String::as_str)
    }

    pub fn save(&mut self, key: UsageKey, value: String, prw: &dyn Prw) {
        if self.saving.iter().any(|(saving, _)| *saving == key) {
            return;
        }
        self.refusals.remove(&key);
        if key == UsageKey::Gap {
            self.gap_draft = None;
        }
        self.pending.insert(key, value.clone());
        self.saving
            .push((key, prw.set_setting(key.key().into(), value)));
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        let mut reread = false;
        for (key, receiver) in std::mem::take(&mut self.saving) {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    self.saving.push((key, receiver));
                    continue;
                }
                Err(TryRecvError::Disconnected) => Err("Saving ended without an answer".into()),
            };
            match result {
                Ok(_) => reread = true,
                Err(rule) => {
                    self.pending.remove(&key);
                    self.refusals.insert(key, rule);
                }
            }
        }
        if reread {
            self.reading = None;
            self.again = true;
        }
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Reading Usage ended without an answer".into()))
                }
            };
            if let Some(result) = result {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.failed = None;
                        self.answer = Some(answer);
                        if self.saving.is_empty() {
                            self.pending.clear();
                        }
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.again {
            self.ask(prw);
        }
    }
}
