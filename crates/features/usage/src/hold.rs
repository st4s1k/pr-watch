use num_traits::ToPrimitive;
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_core::{clock, notify};
use serde_json::json;

use crate::limits::{self, Limits};
use crate::reading::{Current, Reading};
use crate::share::{self, KindRow, Pass, Passes, Span};
use crate::store::Note;
use crate::words::UsageWords;

const LAST_HOURS: i64 = 12 * 3600;
const WAITS: &str = "usage-waits";
const WEEK_HELD: Note = Note {
    kind: "usage-held",
    key: "week",
};
const TOLD_DAY: Note = Note {
    kind: "usage-told",
    key: "day",
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub limit: &'static str,
    pub until: i64,
}

impl Held {
    pub fn refusal(&self, now: i64) -> String {
        UsageWords::waits_told(self, now)
    }
}

struct Period {
    plan: f64,
    use_: f64,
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
        .is_some_and(|reset| reset - now <= LAST_HOURS)
}

impl Held {
    fn periods(
        conn: &mut Connection,
        state_dir: &StateDir,
        now: i64,
        kind: &str,
        passes: &Passes,
    ) -> Result<Option<[Option<Period>; 2]>, Failure> {
        let Current::Read(found) = Current::now(conn, state_dir, now, passes)? else {
            return Ok(None);
        };
        let rows = passes.by_kind(now - Span::Week.length());
        let (owed, one) = (owed_units(passes, &rows), average(&rows, kind));
        let mut made = [None, None];
        for (slot, span) in made.iter_mut().zip(Span::ALL) {
            let (Some(plan), Some(per_point)) = (found.used(span), span.learned(conn)?) else {
                continue;
            };
            let start = span.start_of(&found);
            *slot = Some(Period {
                plan,
                use_: start.map_or(0.0, |start| passes.total(start) / per_point),
                running: owed / per_point,
                one: one / per_point,
                reset: found.reset(span),
                start,
            });
        }
        Ok(Some(made))
    }

    fn budget_hold(
        conn: &mut Connection,
        limits: &Limits,
        week: &Period,
        now: i64,
    ) -> Result<Option<Held>, Failure> {
        let was = Held::week(conn)?;
        let (Some(budget), Some(reset), Some(start)) = (limits.week, week.reset, week.start) else {
            WEEK_HELD.put(conn, &json!(false))?;
            return Ok(None);
        };
        if last_hours(Some(week), now) {
            WEEK_HELD.put(conn, &json!(false))?;
            return Ok(None);
        }
        let line = limits::budget_at(budget, start, reset, now);
        let need = if limits.resume {
            let gap = limits
                .gap
                .filter(|gap| *gap > 0.0)
                .unwrap_or_else(|| limits::default_gap(budget));
            let stopped = week.use_ >= line || (was && week.use_ >= line - gap);
            WEEK_HELD.put(conn, &json!(stopped))?;
            if !stopped {
                return Ok(None);
            }
            week.use_ + gap
        } else {
            WEEK_HELD.put(conn, &json!(false))?;
            if limits::fits(week.use_, week.running, week.one, line) {
                return Ok(None);
            }
            week.use_ + week.running + week.one
        };
        let until = limits::until_line(budget, start, reset, need).min(reset - LAST_HOURS);
        Ok(Some(Held {
            limit: "week budget",
            until,
        }))
    }

    fn decide(
        conn: &mut Connection,
        state_dir: &StateDir,
        kind: &str,
        now: i64,
        passes: &Passes,
    ) -> Result<Option<Held>, Failure> {
        if !Reading::on(state_dir) {
            return Ok(None);
        }
        let limits = Limits::of(&Settings::of(state_dir).setting("usage"));
        let Some([week, window]) = Held::periods(conn, state_dir, now, kind, passes)? else {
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
        if let Some(week) = &week {
            if let Some(held) = Held::budget_hold(conn, &limits, week, now)? {
                return Ok(Some(held));
            }
        }
        let capped = |window: &Period| {
            let (cap, reset) = (limits.window?, window.reset?);
            (!last_hours(week.as_ref(), now)
                && !limits::fits(window.use_, window.running, window.one, cap))
            .then_some(Held {
                limit: "5 h window",
                until: reset,
            })
        };
        Ok(window.as_ref().and_then(capped))
    }

    pub fn check(
        conn: &mut Connection,
        state_dir: &StateDir,
        kind: &str,
        now: i64,
        passes: &[Pass],
    ) -> Result<Option<Held>, Failure> {
        let waits = Note {
            kind: WAITS,
            key: kind,
        };
        if !Reading::on(state_dir) {
            waits.del(conn)?;
            return Ok(None);
        }
        let answer = Held::decide(conn, state_dir, kind, now, &Passes::of(passes))?;
        match &answer {
            Some(held) => {
                waits.put(conn, &json!({"limit": held.limit, "until": held.until}))?;
                held.tell(conn, state_dir, now)?;
            }
            None => waits.del(conn)?,
        }
        Ok(answer)
    }

    fn tell(&self, conn: &mut Connection, state_dir: &StateDir, now: i64) -> Result<(), Failure> {
        let day = clock::day(now);
        if TOLD_DAY.get(conn)? == json!(day) {
            return Ok(());
        }
        TOLD_DAY.put(conn, &json!(day))?;
        if Settings::of(state_dir).notifications_on() {
            notify::send("PR Watch", &UsageWords::waits_told(self, now), "");
        }
        Ok(())
    }

    pub fn week(conn: &Connection) -> Result<bool, Failure> {
        Ok(WEEK_HELD.get(conn)? == json!(true))
    }

    pub fn waits_line(conn: &Connection, now: i64) -> Result<String, Failure> {
        let mut soonest: Option<(String, i64)> = None;
        for (_, text) in prw_core::keep::Keep::on(conn).notes(WAITS)? {
            let one: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            if let (Some(limit), Some(until)) = (one["limit"].as_str(), one["until"].as_i64()) {
                if until > now && soonest.as_ref().is_none_or(|(_, best)| until < *best) {
                    soonest = Some((limit.to_string(), until));
                }
            }
        }
        Ok(soonest.map_or_else(String::new, |(limit, until)| {
            UsageWords::waits(&limit, until, now)
        }))
    }
}
