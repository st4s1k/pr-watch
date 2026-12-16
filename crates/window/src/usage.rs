use crate::myprs::null_default;
use crate::prw::Prw;
use eframe::egui::Color32;
use prw_ui::usage::{Figure, Swatch};
use prw_ui::weekchart::WeekPlot;
use serde::Deserialize;
use std::cell::RefCell;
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

fn default_mode() -> String {
    "whole".into()
}

fn default_keep_day() -> f64 {
    8.0
}

fn default_pause_start() -> f64 {
    2.0
}

fn default_corner() -> f64 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsageLimits {
    pub week: Option<f64>,
    pub window: Option<f64>,
    pub stop_week: Option<f64>,
    pub stop_window: Option<f64>,
    #[serde(deserialize_with = "null_default")]
    pub resume: bool,
    pub gap: Option<f64>,
    #[serde(default = "default_mode", deserialize_with = "null_default")]
    pub mode: String,
    #[serde(deserialize_with = "null_default")]
    pub follow_line: bool,
    #[serde(deserialize_with = "null_default")]
    pub points: f64,
    #[serde(default = "default_keep_day")]
    pub keep_day: f64,
    #[serde(default = "default_pause_start")]
    pub pause_start: f64,
    #[serde(default = "default_corner")]
    pub corner: f64,
    #[serde(deserialize_with = "null_default")]
    pub spend: f64,
    pub spend_at: Option<i64>,
    pub spend_end: Option<i64>,
    #[serde(deserialize_with = "null_default")]
    pub shares: Vec<u32>,
    #[serde(deserialize_with = "null_default")]
    pub stops: Vec<u32>,
    #[serde(skip)]
    pub share_words: Vec<String>,
    #[serde(skip)]
    pub stop_words: Vec<String>,
}

impl Default for UsageLimits {
    fn default() -> Self {
        Self {
            week: None,
            window: None,
            stop_week: None,
            stop_window: None,
            resume: false,
            gap: None,
            mode: default_mode(),
            follow_line: false,
            points: 0.0,
            keep_day: default_keep_day(),
            pause_start: default_pause_start(),
            corner: default_corner(),
            spend: 0.0,
            spend_at: None,
            spend_end: None,
            shares: Vec::new(),
            stops: Vec::new(),
            share_words: Vec::new(),
            stop_words: Vec::new(),
        }
    }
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
#[serde(default, rename_all = "camelCase")]
pub struct KpiFiveHour {
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiWeek {
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
    #[serde(deserialize_with = "null_default")]
    pub pace: String,
    #[serde(deserialize_with = "null_default")]
    pub pace_tone: String,
    pub held: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub held_tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiCalendar {
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiRunsOut {
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SourceKpis {
    pub five_hour: Option<KpiFiveHour>,
    pub week: KpiWeek,
    pub calendar: KpiCalendar,
    pub runs_out: KpiRunsOut,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SpendEndRow {
    pub x: f64,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SpendBandRow {
    #[serde(deserialize_with = "null_default")]
    pub base: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub top: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    pub end: Option<SpendEndRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RunOutRow {
    pub x: f64,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AxisTagRow {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    pub y: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WeekSeries {
    pub top: f64,
    #[serde(deserialize_with = "null_default")]
    pub week_tone: String,
    pub week_start: i64,
    pub week_reset: i64,
    #[serde(deserialize_with = "null_default")]
    pub day_marks: Vec<(f64, String)>,
    #[serde(deserialize_with = "null_default")]
    pub total: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub prwatch: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub sessions: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub pause: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub go_on: Vec<[f64; 2]>,
    pub spend: Option<SpendBandRow>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub week_line: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub zig: Vec<[f64; 2]>,
    pub quiet_from: f64,
    pub run_out: Option<RunOutRow>,
    #[serde(deserialize_with = "null_default")]
    pub tags: Vec<AxisTagRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DayHourRow {
    pub hour: u8,
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DayTotalsRow {
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
    pub max_total: f64,
    pub max_prwatch: f64,
    pub max_sessions: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DaySeries {
    pub start: i64,
    pub end: i64,
    pub start_hour: u8,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub short: String,
    #[serde(deserialize_with = "null_default")]
    pub today: bool,
    pub from: f64,
    pub to: f64,
    pub base: f64,
    pub floor: f64,
    pub high: f64,
    #[serde(deserialize_with = "null_default")]
    pub used: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub prwatch: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub calendar: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub allowed: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub pause: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub go_on: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub hours: Vec<DayHourRow>,
    pub totals: DayTotalsRow,
    #[serde(deserialize_with = "null_default")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FiveHourSeries {
    pub start: i64,
    pub end: i64,
    pub now_h: f64,
    pub used: f64,
    pub pace_now: f64,
    #[serde(deserialize_with = "null_default")]
    pub start_hm: String,
    #[serde(deserialize_with = "null_default")]
    pub reset_hm: String,
    #[serde(deserialize_with = "null_default")]
    pub ticks: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub used_pts: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub prwatch_pts: Vec<[f64; 2]>,
    #[serde(deserialize_with = "null_default")]
    pub has_split: bool,
    pub prwatch_pct: f64,
    pub sessions_pct: f64,
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UsageSource {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub plan: String,
    pub read_at: i64,
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    pub kpis: SourceKpis,
    pub week: WeekSeries,
    #[serde(deserialize_with = "null_default")]
    pub days: Vec<DaySeries>,
    pub five_hour: Option<FiveHourSeries>,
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
    #[serde(deserialize_with = "null_default")]
    pub sources: Vec<UsageSource>,
}

impl UsageAnswer {
    pub fn parse(body: &str) -> Result<UsageAnswer, serde_json::Error> {
        let mut answer: UsageAnswer = serde_json::from_str(body)?;
        let limits = &mut answer.limits;
        if limits.mode.is_empty() {
            limits.mode = default_mode();
        }
        limits.share_words = UsageLimits::words(NO_LIMIT, &limits.shares);
        limits.stop_words = UsageLimits::words(STOP_OFF, &limits.stops);
        Ok(answer)
    }

    pub fn active_source(&self, chosen: Option<&str>) -> Option<&UsageSource> {
        chosen
            .and_then(|id| self.sources.iter().find(|s| s.id == id))
            .or_else(|| self.sources.first())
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
    Mode,
    FollowLine,
    Points,
    KeepDay,
    PauseStart,
    Corner,
    Spend,
    SpendAt,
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
            UsageKey::Mode => "usage.mode",
            UsageKey::FollowLine => "usage.follow_line",
            UsageKey::Points => "usage.points",
            UsageKey::KeepDay => "usage.keep_day",
            UsageKey::PauseStart => "usage.pause_start",
            UsageKey::Corner => "usage.corner",
            UsageKey::Spend => "usage.spend",
            UsageKey::SpendAt => "usage.spend_at",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartView {
    #[default]
    Week,
    Day,
    FiveHour,
}

impl ChartView {
    pub const ALL: [ChartView; 3] = [ChartView::Week, ChartView::Day, ChartView::FiveHour];

    pub fn word(self) -> &'static str {
        match self {
            ChartView::Week => "Week",
            ChartView::Day => "Day",
            ChartView::FiveHour => "5h",
        }
    }

    pub fn from_word(word: &str) -> Option<ChartView> {
        match word {
            "Week" => Some(ChartView::Week),
            "Day" => Some(ChartView::Day),
            "5h" => Some(ChartView::FiveHour),
            _ => None,
        }
    }
}

type Reading = Receiver<Result<UsageAnswer, String>>;
type Saving = Receiver<Result<String, String>>;

pub(crate) struct CachedWeek {
    pub(crate) source_id: String,
    pub(crate) week_start: i64,
    pub(crate) read_at: i64,
    pub(crate) theme_bg: Color32,
    pub(crate) plot: WeekPlot,
}

pub(crate) struct CachedKpis {
    pub(crate) source_id: String,
    pub(crate) read_at: i64,
    pub(crate) figures: Vec<Figure>,
}

pub(crate) struct CachedLegend {
    pub(crate) source_id: String,
    pub(crate) read_at: i64,
    pub(crate) theme_bg: Color32,
    pub(crate) swatches: Vec<Swatch>,
}

#[derive(Default)]
pub struct UsageDrawCache {
    pub(crate) week: Option<CachedWeek>,
    pub(crate) kpis: Option<CachedKpis>,
    pub(crate) legend: Option<CachedLegend>,
}

impl UsageDrawCache {
    pub(crate) fn clear(&mut self) {
        self.week = None;
        self.kpis = None;
        self.legend = None;
    }
}

#[derive(Default)]
pub struct UsageState {
    pub answer: Option<UsageAnswer>,
    pub failed: Option<String>,
    pub view: ChartView,
    pub source: Option<String>,
    pub day_start: Option<i64>,
    pub lit_line: Option<String>,
    pub gap_draft: Option<String>,
    pub refusals: BTreeMap<UsageKey, String>,
    pub(crate) cache: RefCell<UsageDrawCache>,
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
                        self.cache.borrow_mut().clear();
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
