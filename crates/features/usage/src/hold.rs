use num_traits::ToPrimitive;
use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::errorreport::ErrorReporter;
use prw_core::notifier::Notifier;
use prw_core::notify::Notice;
use prw_store::store::Db;
use prw_types::clock::{self, DAY};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::agy::{AgyPoolReading, AgyUsage, SourceId};
use crate::held::Held;
use crate::lane::{DirectDb, UsageLane};
use crate::limits::{self, Limits, Mode};
use crate::reading::{Current, Reading};
use crate::series::Series;
use crate::share::{self, KindRow, Pass, Passes, Span};
use crate::store::Note;
use crate::words::UsageWords;

const TOLD_DAY: Note = Note {
    kind: "usage-told",
    key: "day",
};
const WEEK_SECS: f64 = 7.0 * 86_400.0;

pub struct Hold<'a> {
    state_dir: &'a StateDir,
    link: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    agy: Option<&'a dyn AgyUsage>,
    errors: &'a dyn ErrorReporter,
}

struct Period {
    plan: f64,
    running: f64,
    one: f64,
    reset: Option<i64>,
    start: Option<i64>,
}

type Rows = [(String, KindRow)];

fn mean<'a>(rows: impl Iterator<Item = &'a (String, KindRow)>) -> f64 {
    let (passes, units) = rows.fold((0, 0.0), |(passes, units), (_, row)| {
        (passes + row.passes, units + row.units)
    });
    if passes == 0 {
        0.0
    } else {
        units / passes.to_f64().unwrap_or_default()
    }
}

pub fn average_all(rows: &Rows) -> f64 {
    mean(rows.iter())
}

pub fn average(rows: &Rows, kind: &str) -> f64 {
    let key = share::kind_key(kind);
    if rows.iter().any(|(name, _)| name == key) {
        mean(rows.iter().filter(|(name, _)| name == key))
    } else {
        average_all(rows)
    }
}

pub fn owed_units(passes: &Passes, rows: &Rows) -> f64 {
    passes
        .open()
        .map(|pass| (average(rows, &pass.kind) - passes.units_of(pass)).max(0.0))
        .sum()
}

impl Period {
    fn stop_hold(&self, stop: Option<f64>, name: &'static str) -> Option<Held> {
        let (stop, until) = (stop?, self.reset?);
        (self.plan + self.running + self.one >= stop).then_some(Held { limit: name, until })
    }
}

fn last_hours(week: Option<&Period>, now: i64) -> bool {
    week.and_then(|week| week.reset)
        .is_some_and(|reset| reset - now <= i64::from(limits::LAST_HOURS) * 3600)
}

impl<'a> Hold<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        link: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        errors: &'a dyn ErrorReporter,
    ) -> Self {
        Self {
            state_dir,
            link,
            notifier,
            agy: None,
            errors,
        }
    }

    #[must_use]
    pub fn with_agy(mut self, agy: &'a dyn AgyUsage) -> Self {
        self.agy = Some(agy);
        self
    }

    fn periods_for_in(
        &self,
        lane: &impl UsageLane,
        source: SourceId,
        now: i64,
        kind: &str,
        passes: &[Pass],
    ) -> Result<Option<[Option<Period>; 2]>, Failure> {
        if source != SourceId::Claude {
            let Some(agy) = self.agy else {
                return Ok(None);
            };
            let pools = AgyPoolReading::cached_in(lane, self.state_dir, agy, now)?;
            let Some(reading) = pools.into_iter().find(|pool| pool.source == source) else {
                return Ok(None);
            };
            let week = Some(Period {
                plan: reading.week,
                running: 0.0,
                one: 0.0,
                reset: Some(reading.week_reset),
                start: Some(reading.week_reset - Span::Week.length()),
            });
            let window = reading.window.map(|used| Period {
                plan: used,
                running: 0.0,
                one: 0.0,
                reset: reading.window_reset,
                start: reading
                    .window_reset
                    .map(|reset| reset - Span::Window.length()),
            });
            return Ok(Some([week, window]));
        }
        let since = now - Span::Week.length();
        let claude_passes = Passes::of_since(passes, since);
        let Current::Read(found) = Current::now_in(
            lane,
            self.state_dir,
            self.link,
            now,
            &claude_passes,
            self.errors,
        )?
        else {
            return Ok(None);
        };
        let rows = claude_passes.by_kind(since);
        let (owed, one) = (owed_units(&claude_passes, &rows), average(&rows, kind));
        let per_points = lane.read(|conn| {
            Ok::<_, Failure>([Span::Week.learned(conn)?, Span::Window.learned(conn)?])
        })??;
        let mut made = [None, None];
        for ((slot, span), per_point) in made.iter_mut().zip(Span::ALL).zip(per_points) {
            let Some(plan) = found.used(span) else {
                continue;
            };
            let start = span.start_of(&found);
            let (running, one_cost) = match per_point {
                Some(per_point) => (owed / per_point, one / per_point),
                None => (0.0, 0.0),
            };
            *slot = Some(Period {
                plan,
                running,
                one: one_cost,
                reset: found.reset(span),
                start,
            });
        }
        Ok(Some(made))
    }

    fn follow_anchor(
        conn: &Db,
        source: SourceId,
        start: i64,
        reset: i64,
        now: i64,
        plan: f64,
    ) -> Result<Option<[f64; 2]>, Failure> {
        let snaps = Series::read_snaps(conn, source)?;
        let offset = clock::local_offset(now);
        let midnight = (now + offset).div_euclid(DAY) * DAY - offset;
        let anchor = snaps
            .iter()
            .rev()
            .find(|s| s.at >= start && s.at <= midnight)
            .or_else(|| snaps.iter().find(|s| s.at >= start && s.at >= midnight));
        let cal_of = |at: i64| {
            ((at - start).to_f64().unwrap_or_default()
                / (reset - start).max(1).to_f64().unwrap_or(WEEK_SECS))
                * 100.0
        };
        Ok(Some(match anchor {
            Some(s) => [cal_of(s.at), s.total],
            None => [cal_of(now), plan],
        }))
    }

    fn set_source_week_in(
        lane: &impl UsageLane,
        source: SourceId,
        on: bool,
        dry_run: bool,
    ) -> Result<(), Failure> {
        if !dry_run {
            lane.write(move |conn| Held::set_source_week(conn, source, on))??;
        }
        Ok(())
    }

    fn calendar_hold_in(
        lane: &impl UsageLane,
        source: SourceId,
        limits: &Limits,
        week: &Period,
        now: i64,
        dry_run: bool,
    ) -> Result<Option<Held>, Failure> {
        let (Some(reset), Some(start)) = (week.reset, week.start) else {
            Self::set_source_week_in(lane, source, false, dry_run)?;
            return Ok(None);
        };
        let follow = limits.follow_line;
        let plan = week.plan;
        let (was, anchor) = lane.read(|conn| {
            let was = Held::source_week(conn, source)?;
            let anchor = if follow {
                Self::follow_anchor(conn, source, start, reset, now, plan)?
            } else {
                None
            };
            Ok::<_, Failure>((was, anchor))
        })??;
        let cal_now = ((now - start).to_f64().unwrap_or_default()
            / (reset - start).max(1).to_f64().unwrap_or(WEEK_SECS))
            * 100.0;
        let pause_line = limits.pause_cal(cal_now, now, anchor, 0.0);
        let need = if limits.resume {
            let gap = limits.pace_gap();
            let stopped = week.plan >= pause_line || (was && week.plan >= pause_line - gap);
            Self::set_source_week_in(lane, source, stopped, dry_run)?;
            if !stopped {
                return Ok(None);
            }
            week.plan + gap
        } else {
            Self::set_source_week_in(lane, source, false, dry_run)?;
            if limits::fits(week.plan, week.running, week.one, pause_line) {
                return Ok(None);
            }
            week.plan + week.running + week.one
        };
        let until = limits.until_pause(start, reset, need, now, anchor, 0.0);
        Ok(Some(Held {
            limit: "pace gate",
            until,
        }))
    }

    fn decide_for_in(
        &self,
        lane: &impl UsageLane,
        source: SourceId,
        kind: &str,
        now: i64,
        passes: &[Pass],
        dry_run: bool,
    ) -> Result<Option<Held>, Failure> {
        if kind == "mine" {
            return Ok(None);
        }
        if source == SourceId::Claude && !Reading::on(self.state_dir) {
            return Ok(None);
        }
        let limits = Limits::of(&Settings::of(self.state_dir).setting("usage"));
        let Some([week, window]) = self.periods_for_in(lane, source, now, kind, passes)? else {
            return Ok(None);
        };
        if let Some(held) = week
            .as_ref()
            .and_then(|week| week.stop_hold(limits.stop_week, "week stop"))
        {
            return Ok(Some(held));
        }
        if let Some(held) = window
            .as_ref()
            .and_then(|window| window.stop_hold(limits.stop_window, "5 h stop"))
        {
            return Ok(Some(held));
        }
        if last_hours(week.as_ref(), now) {
            Self::set_source_week_in(lane, source, false, dry_run)?;
            return Ok(None);
        }
        if let Some(week_p) = &week {
            match limits.mode {
                Mode::Whole => {
                    Self::set_source_week_in(lane, source, false, dry_run)?;
                }
                Mode::Workdays => {
                    Self::set_source_week_in(lane, source, false, dry_run)?;
                    if let Some(reset) = week_p.reset {
                        let cap = (100.0 - limits.workdays_kept(now, reset)).max(0.0);
                        let need = week_p.plan + week_p.running + week_p.one;
                        if need > cap {
                            return Ok(Some(Held {
                                limit: "workday reserve",
                                until: limits.until_workday_room(now, reset, need),
                            }));
                        }
                    }
                }
                Mode::Calendar => {
                    if let Some(held) =
                        Self::calendar_hold_in(lane, source, &limits, week_p, now, dry_run)?
                    {
                        return Ok(Some(held));
                    }
                }
            }
        }
        Ok(None)
    }

    pub fn peek_for(
        &self,
        conn: &mut Db,
        source: SourceId,
        kind: &str,
        now: i64,
        passes: &[Pass],
    ) -> Result<Option<Held>, Failure> {
        self.peek_for_in(&DirectDb::on(conn), source, kind, now, passes)
    }

    pub fn peek_for_in(
        &self,
        lane: &impl UsageLane,
        source: SourceId,
        kind: &str,
        now: i64,
        passes: &[Pass],
    ) -> Result<Option<Held>, Failure> {
        if kind == "mine" || (source == SourceId::Claude && !Reading::on(self.state_dir)) {
            return Ok(None);
        }
        self.decide_for_in(lane, source, kind, now, passes, true)
    }

    pub fn check_for(
        &self,
        conn: &mut Db,
        source: SourceId,
        kind: &str,
        now: i64,
        passes: &[Pass],
    ) -> Result<Option<Held>, Failure> {
        self.check_for_in(&DirectDb::on(conn), source, kind, now, passes)
    }

    pub fn check_for_in(
        &self,
        lane: &impl UsageLane,
        source: SourceId,
        kind: &str,
        now: i64,
        passes: &[Pass],
    ) -> Result<Option<Held>, Failure> {
        let kind_s = kind.to_string();
        if kind == "mine" || (source == SourceId::Claude && !Reading::on(self.state_dir)) {
            lane.write(move |conn| Held::del_wait(conn, source, &kind_s))??;
            return Ok(None);
        }
        let answer = self.decide_for_in(lane, source, kind, now, passes, false)?;
        let held_c = answer.clone();
        let kind_s = kind.to_string();
        lane.write(move |conn| match &held_c {
            Some(held) => Held::put_wait(conn, source, &kind_s, held.limit, held.until),
            None => Held::del_wait(conn, source, &kind_s),
        })??;
        if let Some(held) = &answer {
            self.tell_in(lane, held, now)?;
        }
        Ok(answer)
    }

    pub fn check(
        &self,
        conn: &mut Db,
        kind: &str,
        now: i64,
        passes: &[Pass],
    ) -> Result<Option<Held>, Failure> {
        self.check_for(conn, SourceId::Claude, kind, now, passes)
    }

    #[cfg(test)]
    fn tell(&self, conn: &mut Db, held: &Held, now: i64) -> Result<(), Failure> {
        self.tell_in(&DirectDb::on(conn), held, now)
    }

    fn tell_in(&self, lane: &impl UsageLane, held: &Held, now: i64) -> Result<(), Failure> {
        let day = clock::day(now);
        let should_tell = lane.write(move |conn| {
            if TOLD_DAY.get(conn)? == json!(day) {
                return Ok::<_, Failure>(false);
            }
            TOLD_DAY.put(conn, &json!(day))?;
            Ok(true)
        })??;
        if should_tell && Settings::of(self.state_dir).notifications_on() {
            let notice = Notice {
                message: UsageWords::waits_told(held, now),
                ..Notice::default()
            };
            self.notifier.send("PR Watch", &notice);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/hold.rs"]
mod tests;
