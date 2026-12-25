use crate::prw::Prw;
use crate::reading::Reading;
use crate::savequeue::SaveQueue;
use crate::usagepane::UsageGo;
use eframe::egui::Color32;
pub use prw_answers::usage::{
    AgyMeter, AxisTagRow, DayHourRow, DaySeries, DayTotalsRow, FiveHourSeries, KpiCalendar,
    KpiFiveHour, KpiRunsOut, KpiWeek, RunOutRow, SourceKpis, SpendBandRow, SpendEndRow,
    UsageAnswer, UsageKind, UsageLimits, UsageProviders, UsageSource, WeekSeries, NO_LIMIT,
    STOP_OFF,
};
use prw_ui::usage::{Figure, Swatch};
use prw_ui::weekchart::WeekPlot;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub const USAGE_EVERY: f64 = 60.0;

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

pub use prw_ui::usagepanel::UsageChartView as ChartView;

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
    pub view: ChartView,
    pub source: Option<String>,
    pub day_start: Option<i64>,
    pub lit_line: Option<String>,
    pub refusals: BTreeMap<UsageKey, String>,
    pub(crate) cache: RefCell<UsageDrawCache>,
    pending: BTreeMap<UsageKey, String>,
    saving: SaveQueue<UsageKey>,
    reading: Reading<UsageAnswer>,
    was_shown: bool,
    next: f64,
}

impl UsageState {
    pub fn answer(&self) -> Option<&UsageAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<UsageAnswer>) {
        self.reading.set_answer(answer);
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_reading() || !self.saving.is_empty()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if !self.reading.is_reading() {
            self.reading.replace_as("Reading Usage", prw.usage());
        }
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.ask(prw);
        }
        self.was_shown = shown;
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.reading.mark_again();
        self.ask(prw);
    }

    pub fn shown(&self, key: UsageKey) -> Option<&str> {
        self.pending.get(&key).map(String::as_str)
    }

    pub fn save(&mut self, key: UsageKey, value: String, prw: &dyn Prw) {
        self.refusals.remove(&key);
        self.pending.insert(key, value.clone());
        self.saving
            .send(key, value, |k, v| prw.set_setting(k.key().into(), v));
    }

    pub fn go(&mut self, go: UsageGo, prw: &dyn Prw) -> bool {
        match go {
            UsageGo::Models => return true,
            UsageGo::Refresh => self.refresh(prw),
            UsageGo::Save(key, value) => self.save(key, value, prw),
            UsageGo::View(view) => {
                if view != ChartView::Day {
                    self.day_start = None;
                }
                self.view = view;
            }
            UsageGo::Source(id) => {
                self.source = Some(id);
                self.day_start = None;
            }
            UsageGo::Day(start) => {
                self.day_start = Some(start);
                self.view = ChartView::Day;
            }
            UsageGo::HoverLine(line) => self.lit_line = line,
        }
        false
    }

    pub fn poll_pane(&mut self, prw: &dyn Prw, now: f64, shown: bool) {
        self.opened(prw, shown);
        let was_reading = self.reading.is_reading();
        self.poll(prw);
        if was_reading && !self.reading.is_reading() {
            self.next = now + USAGE_EVERY;
        }
        if shown && !self.reading.is_reading() && now >= self.next {
            self.ask(prw);
        }
    }

    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        shown.then(|| {
            if self.reading.is_reading() {
                USAGE_EVERY
            } else {
                (self.next - now).max(0.0)
            }
        })
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        let mut reread = false;
        for landed in self.saving.poll(|k, v| prw.set_setting(k.key().into(), v)) {
            match landed.result {
                Ok(_) => reread = true,
                Err(rule) if !landed.has_next => {
                    self.pending.remove(&landed.key);
                    self.refusals.insert(landed.key, rule);
                }
                Err(_) => {}
            }
        }
        if reread {
            self.reading.cancel();
            self.reading.mark_again();
        }
        if self.reading.poll_once().is_some() {
            self.cache.borrow_mut().clear();
            if self.saving.is_empty() {
                self.pending.clear();
            }
        }
        self.reading.retry_if_again(|| prw.usage());
    }
}
