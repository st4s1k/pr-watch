use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::wire::{NullDefault, WireNumber};

pub const NO_LIMIT: &str = "No limit";
pub const STOP_OFF: &str = "Off";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageKind {
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub facts: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub share: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageMode {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageLimits {
    #[serde(serialize_with = "WireNumber::serialize_opt")]
    pub week: Option<f64>,
    #[serde(serialize_with = "WireNumber::serialize_opt")]
    pub window: Option<f64>,
    #[serde(serialize_with = "WireNumber::serialize_opt")]
    pub stop_week: Option<f64>,
    #[serde(serialize_with = "WireNumber::serialize_opt")]
    pub stop_window: Option<f64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub resume: bool,
    #[serde(serialize_with = "WireNumber::serialize_opt")]
    pub gap: Option<f64>,
    #[serde(rename = "resumeAt", serialize_with = "WireNumber::serialize_opt")]
    pub resume_at: Option<f64>,
    #[serde(
        default = "UsageLimits::default_mode",
        deserialize_with = "NullDefault::read"
    )]
    pub mode: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub follow_line: bool,
    #[serde(
        deserialize_with = "NullDefault::read",
        serialize_with = "WireNumber::serialize"
    )]
    pub points: f64,
    #[serde(
        default = "UsageLimits::default_keep_day",
        serialize_with = "WireNumber::serialize"
    )]
    pub keep_day: f64,
    #[serde(
        default = "UsageLimits::default_pause_start",
        serialize_with = "WireNumber::serialize"
    )]
    pub pause_start: f64,
    #[serde(
        default = "UsageLimits::default_corner",
        serialize_with = "WireNumber::serialize"
    )]
    pub corner: f64,
    #[serde(
        deserialize_with = "NullDefault::read",
        serialize_with = "WireNumber::serialize"
    )]
    pub spend: f64,
    pub spend_at: Option<i64>,
    pub spend_end: Option<i64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub modes: Vec<UsageMode>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub shares: Vec<u32>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stops: Vec<u32>,
    #[serde(
        deserialize_with = "NullDefault::read",
        serialize_with = "WireNumber::serialize_map"
    )]
    pub gaps: BTreeMap<String, f64>,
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
            resume_at: None,
            mode: Self::default_mode(),
            follow_line: false,
            points: 0.0,
            keep_day: Self::default_keep_day(),
            pause_start: Self::default_pause_start(),
            corner: Self::default_corner(),
            spend: 0.0,
            spend_at: None,
            spend_end: None,
            modes: Vec::new(),
            shares: Vec::new(),
            stops: Vec::new(),
            gaps: BTreeMap::new(),
            share_words: Vec::new(),
            stop_words: Vec::new(),
        }
    }
}

impl UsageLimits {
    pub const DEFAULT_GAP: f64 = 5.0;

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

    pub fn words(none: &str, choices: &[u32]) -> Vec<String> {
        std::iter::once(none.to_string())
            .chain(choices.iter().map(|n| format!("{n} %")))
            .collect()
    }

    pub fn fill_words(&mut self) {
        if self.mode.is_empty() {
            self.mode = Self::default_mode();
        }
        self.share_words = Self::words(NO_LIMIT, &self.shares);
        self.stop_words = Self::words(STOP_OFF, &self.stops);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgyMeter {
    #[serde(deserialize_with = "NullDefault::read")]
    pub group: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub window: String,
    pub remaining_percent: f64,
    pub used_percent: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub reset_time: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageProviders {
    #[serde(
        rename = "hasClaude",
        default = "NullDefault::default_true",
        deserialize_with = "NullDefault::read_true"
    )]
    pub claude: bool,
    #[serde(rename = "hasAgy", deserialize_with = "NullDefault::read")]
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiFiveHour {
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiWeek {
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pace: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pace_tone: String,
    pub held: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub held_tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiCalendar {
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KpiRunsOut {
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SourceKpis {
    pub five_hour: Option<KpiFiveHour>,
    pub week: KpiWeek,
    pub calendar: KpiCalendar,
    pub runs_out: KpiRunsOut,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpendEndRow {
    pub x: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpendBandRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub base: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub top: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    pub end: Option<SpendEndRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunOutRow {
    pub x: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxisTagRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    pub y: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WeekSeries {
    pub top: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub week_tone: String,
    pub week_start: i64,
    pub week_reset: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub day_marks: Vec<(f64, String)>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub total: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prwatch: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sessions: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pause: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub go_on: Vec<[f64; 2]>,
    pub spend: Option<SpendBandRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub week_line: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub zig: Vec<[f64; 2]>,
    pub quiet_from: f64,
    pub run_out: Option<RunOutRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tags: Vec<AxisTagRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayHourRow {
    pub hour: u8,
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DayTotalsRow {
    pub total: f64,
    pub prwatch: f64,
    pub sessions: f64,
    pub max_total: f64,
    pub max_prwatch: f64,
    pub max_sessions: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DaySeries {
    pub start: i64,
    pub end: i64,
    pub start_hour: u8,
    pub start_min: u8,
    #[serde(deserialize_with = "NullDefault::read")]
    pub end_day: String,
    pub end_hour: u8,
    pub end_min: u8,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub short: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub today: bool,
    pub from: f64,
    pub to: f64,
    pub base: f64,
    pub floor: f64,
    pub high: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub used: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prwatch: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub calendar: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub allowed: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pause: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub go_on: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hours: Vec<DayHourRow>,
    pub totals: DayTotalsRow,
    #[serde(deserialize_with = "NullDefault::read")]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FiveHourSeries {
    pub start: i64,
    pub end: i64,
    pub now_h: f64,
    pub used: f64,
    pub pace_now: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub start_hm: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub reset_hm: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ticks: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub used_pts: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prwatch_pts: Vec<[f64; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub has_split: bool,
    pub prwatch_pct: f64,
    pub sessions_pct: f64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UsageSource {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub plan: String,
    pub read_at: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    pub kpis: SourceKpis,
    pub week: WeekSeries,
    #[serde(deserialize_with = "NullDefault::read")]
    pub days: Vec<DaySeries>,
    pub five_hour: Option<FiveHourSeries>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(flatten)]
    pub providers: UsageProviders,
    #[serde(
        default,
        skip_serializing_if = "String::is_empty",
        deserialize_with = "NullDefault::read"
    )]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub read: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kinds: Vec<UsageKind>,
    pub failed: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub spend: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub limits: UsageLimits,
    #[serde(deserialize_with = "NullDefault::read")]
    pub head: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub waits: String,
    #[serde(rename = "agyLine", deserialize_with = "NullDefault::read")]
    pub agy_line: String,
    #[serde(rename = "agyMeters", deserialize_with = "NullDefault::read")]
    pub agy_meters: Vec<AgyMeter>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sources: Vec<UsageSource>,
}

impl UsageAnswer {
    pub fn parse(body: &str) -> Result<UsageAnswer, serde_json::Error> {
        let mut answer: UsageAnswer = serde_json::from_str(body)?;
        answer.limits.fill_words();
        Ok(answer)
    }

    pub fn active_source(&self, chosen: Option<&str>) -> Option<&UsageSource> {
        chosen
            .and_then(|id| self.sources.iter().find(|s| s.id == id))
            .or_else(|| self.sources.first())
    }
}
