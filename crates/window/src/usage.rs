// The Usage pane's data: the wire types of `GET /api/usage` (your plan's numbers, what PR Watch used of them, the limits that
// hold its passes and the chart of the week and the day) and the state that reads it and saves a limit. `prw` words every
// line, works out every curve and says what a limit may be; the window draws them and works out nothing.
use crate::myprs::null_default;
use crate::prw::Prw;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// One row of the sessions table: a kind of session, its passes and its share of the week.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UsageKind {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    /// "1 pass · Opus".
    #[serde(deserialize_with = "null_default")]
    pub facts: String,
    /// "12 %".
    #[serde(deserialize_with = "null_default")]
    pub share: String,
}

pub const NO_LIMIT: &str = "No limit";
pub const STOP_OFF: &str = "Off";

/// The limits of Settings as set, and what `prw` offers for each.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageLimits {
    /// What PR Watch may use of the week, of the 5-hour window, in %: none when no limit is set.
    pub week: Option<f64>,
    pub window: Option<f64>,
    /// Where it stops itself, counting everything you use.
    pub stop_week: Option<f64>,
    pub stop_window: Option<f64>,
    /// Passes stop at the budget line and go on once the use is the gap under it.
    #[serde(deserialize_with = "null_default")]
    pub resume: bool,
    /// The gap in % of the week: the one set, else the default of the budget.
    pub gap: Option<f64>,
    /// The choices of the budget lists and of the stop lists, in %.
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

/// A time or a number on the chart's axis: where it stands across the view, 0 to 100, and its words.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageTick {
    pub x: f64,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
}

/// A ring where passes pause ("pause") or go on ("go on").
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageRing {
    pub x: f64,
    pub y: f64,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
}

/// Where the week runs out, or where the budget line catches up with the use: a place and its time, said.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageMark {
    pub x: f64,
    /// Where it stands up the % axis (the catch-up's only).
    pub y: Option<f64>,
    #[serde(deserialize_with = "null_default")]
    pub time: String,
}

/// One view of the chart, the week or the day: its lines drawn 0 to 100 across it, y in % of the week used.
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
    /// The budget line.
    #[serde(deserialize_with = "null_default")]
    pub budget: Vec<[f64; 2]>,
    /// The use so far.
    #[serde(deserialize_with = "null_default")]
    pub used: Vec<[f64; 2]>,
    /// The go-on line, with the resume row on.
    pub resume: Option<Vec<[f64; 2]>>,
    /// The path from now at PR Watch's usual pace.
    pub zig: Option<Vec<[f64; 2]>>,
    pub now: Option<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub rings: Vec<UsageRing>,
    pub out: Option<UsageMark>,
    pub catch: Option<UsageMark>,
    /// The words under the picture, "runs out · Sat 12:40 · …" first when the week does.
    #[serde(deserialize_with = "null_default")]
    pub texts: Vec<String>,
}

/// The chart's two views.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageChart {
    pub week: UsageView,
    pub day: UsageView,
}

/// The whole `GET /api/usage` answer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageAnswer {
    /// False with `message` when `prw` could not work it out.
    #[serde(deserialize_with = "null_default")]
    pub ok: bool,
    #[serde(deserialize_with = "null_default")]
    pub message: String,
    /// The switch "Read my plan's usage".
    #[serde(deserialize_with = "null_default")]
    pub read: bool,
    /// What to say, the first one the lead: PR Watch's share, then the plan's head.
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub kinds: Vec<UsageKind>,
    /// Why the plan cannot be read.
    pub failed: Option<String>,
    /// "Spend less: Sonnet costs about 0.6 of Opus".
    #[serde(deserialize_with = "null_default")]
    pub spend: String,
    #[serde(deserialize_with = "null_default")]
    pub limits: UsageLimits,
    /// PR Watch's use against its limits.
    #[serde(deserialize_with = "null_default")]
    pub head: String,
    /// What holds a pass now.
    #[serde(deserialize_with = "null_default")]
    pub waits: String,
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

/// A limit's key, as `POST /api/settings/set` names it.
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

/// The chart's picture: the whole week, or the day from this Mac's midnight.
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

/// What the window keeps of Usage: the last answer, why a read failed, the read in flight, the limit being saved with the
/// value it will show until `prw` answers, the rule a refused save broke, the gap as typed and which view of the chart
/// shows. Nothing here is saved by the window: the limits are `prw`'s, in config.json.
#[derive(Default)]
pub struct UsageState {
    pub answer: Option<UsageAnswer>,
    pub failed: Option<String>,
    pub view: ChartView,
    /// What the gap field holds while it is typed in.
    pub gap_draft: Option<String>,
    pub refusals: BTreeMap<UsageKey, String>,
    pending: BTreeMap<UsageKey, String>,
    saving: Vec<(UsageKey, Saving)>,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in.
    again: bool,
    /// The pane was on screen at the last look.
    was_shown: bool,
}

impl UsageState {
    /// Whether a read is in flight.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || !self.saving.is_empty()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.usage());
        }
    }

    /// Reads once as the pane comes on screen, and not again while it stays.
    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.ask(prw);
        }
        self.was_shown = shown;
    }

    /// The refresh icon: reads again. While a read runs, it reads once that one is in.
    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.again = true;
        self.ask(prw);
    }

    /// What a limit's control shows: the value being saved, else the one `prw` gave.
    pub fn shown(&self, key: UsageKey) -> Option<&str> {
        self.pending.get(&key).map(String::as_str)
    }

    /// Saves one limit (`value` empty clears it): the control shows it until `prw` answers. A key already being saved
    /// waits for its answer.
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

    /// Takes the answers that have come: a saved limit is read again, a refused one keeps its rule and shows the old
    /// value, a failed read keeps the last answer.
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
            // the read in flight left before this limit was saved: its answer is let go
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
