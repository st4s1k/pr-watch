use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::agy::{AgyPoolReading, AgyUsage, SourceId};
use crate::reading::Reading;
use crate::share::{Pass, Passes, Span};
use crate::store::Note;

const KIND: &str = "usage-series";
const WEEK: Note = Note {
    kind: KIND,
    key: "week",
};
const EVERY: i64 = 15 * 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub at: i64,
    pub total: f64,
    pub prwatch: f64,
}

#[derive(Debug, PartialEq)]
pub struct Series(Vec<(i64, f64)>);

impl std::ops::Deref for Series {
    type Target = [(i64, f64)];

    fn deref(&self) -> &[(i64, f64)] {
        &self.0
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

impl Series {
    pub fn read(conn: &Db) -> Result<Series, Failure> {
        let kept = WEEK.get(conn)?;
        Ok(Series(kept.as_array().map_or_else(Vec::new, |points| {
            points
                .iter()
                .filter_map(|point| Some((point[0].as_i64()?, point[1].as_f64()?)))
                .collect()
        })))
    }

    fn read_own_snaps(conn: &Db, source: SourceId) -> Result<Vec<Snap>, Failure> {
        let note = Note {
            kind: KIND,
            key: source.note_key(),
        };
        let kept = note.get(conn)?;
        Ok(kept.as_array().map_or_else(Vec::new, |raw| {
            raw.iter()
                .filter_map(|point| {
                    let at = point[0].as_i64()?;
                    let total = point[1].as_f64()?;
                    let prwatch = point.get(2).and_then(Value::as_f64).unwrap_or(total);
                    Some(Snap { at, total, prwatch })
                })
                .collect()
        }))
    }

    pub fn read_snaps(conn: &Db, source: SourceId) -> Result<Vec<Snap>, Failure> {
        let own = Self::read_own_snaps(conn, source)?;
        if !own.is_empty() || source != SourceId::Claude {
            return Ok(own);
        }
        let raw = WEEK.get(conn)?.as_array().cloned().unwrap_or_default();
        Ok(raw
            .iter()
            .filter_map(|point| {
                let at = point[0].as_i64()?;
                let total = point[1].as_f64()?;
                let prwatch = point.get(2).and_then(Value::as_f64).unwrap_or(total);
                Some(Snap { at, total, prwatch })
            })
            .collect())
    }

    pub fn append_snap(
        existing: &[Snap],
        start: i64,
        now: i64,
        total: f64,
        prwatch: f64,
    ) -> Option<Vec<Snap>> {
        let mut kept: Vec<Snap> = existing
            .iter()
            .copied()
            .filter(|snap| snap.at >= start)
            .collect();
        if kept.last().is_some_and(|last| now - last.at < EVERY) {
            return None;
        }
        let prev_total = kept.last().map_or(0.0, |snap| snap.total);
        let prev_prwatch = kept.last().map_or(0.0, |snap| snap.prwatch);
        let clamped_total = round3(total.max(prev_total).clamp(0.0, 100.0));
        let clamped_prwatch = round3(prwatch.max(prev_prwatch).clamp(0.0, clamped_total));
        kept.push(Snap {
            at: now,
            total: clamped_total,
            prwatch: clamped_prwatch,
        });
        Some(kept)
    }

    pub fn keep_source(
        conn: &mut Db,
        source: SourceId,
        start: i64,
        now: i64,
        total: f64,
        prwatch: f64,
    ) -> Result<(), Failure> {
        let existing = Self::read_own_snaps(conn, source)?;
        let Some(next) = Self::append_snap(&existing, start, now, total, prwatch) else {
            return Ok(());
        };
        let encoded: Vec<Value> = next
            .into_iter()
            .map(|snap| json!([snap.at, snap.total, snap.prwatch]))
            .collect();
        let note = Note {
            kind: KIND,
            key: source.note_key(),
        };
        note.put(conn, &Value::Array(encoded))
    }

    fn of_week(self, start: i64, now: i64) -> Option<Series> {
        let kept: Vec<(i64, f64)> = self.0.into_iter().filter(|(at, _)| *at >= start).collect();
        kept.last()
            .is_none_or(|(at, _)| now - at >= EVERY)
            .then_some(Series(kept))
    }

    fn keep_week(conn: &mut Db, start: i64, now: i64, used: f64) -> Result<(), Failure> {
        let Some(Series(mut points)) = Series::read(conn)?.of_week(start, now) else {
            return Ok(());
        };
        points.push((now, round3(used)));
        WEEK.put(conn, &json!(points))
    }

    pub fn keep(
        conn: &mut Db,
        state_dir: &StateDir,
        now: i64,
        passes: &[Pass],
    ) -> Result<(), Failure> {
        let Some(last) = Reading::last(conn, state_dir)? else {
            return Ok(());
        };
        let Some(per_point) = Span::Week.learned(conn)? else {
            return Ok(());
        };
        let mut reset = last.week_reset;
        while reset <= now {
            reset += Span::Week.length();
        }
        let start = reset - Span::Week.length();
        let used = Passes::of_since(passes, start).total(start) / per_point;
        Self::keep_week(conn, start, now, used)
    }

    pub fn keep_all(
        conn: &mut Db,
        state_dir: &StateDir,
        agy: &dyn AgyUsage,
        now: i64,
        passes: &[Pass],
    ) -> Result<(), Failure> {
        if let Some(last) = Reading::last(conn, state_dir)? {
            let mut reset = last.week_reset;
            while reset <= now {
                reset += Span::Week.length();
            }
            let start = reset - Span::Week.length();
            let per_point = Span::Week.learned(conn)?;
            let prwatch = per_point.map_or(0.0, |per_point| {
                Passes::of_since(passes, start).total(start) / per_point
            });
            let total = if last.week_reset <= now {
                prwatch
            } else {
                last.week
            };
            Self::keep_source(conn, SourceId::Claude, start, now, total, prwatch)?;
            if per_point.is_some() {
                Self::keep_week(conn, start, now, prwatch)?;
            }
        }
        if Providers::new(state_dir).used_clis().contains(&Cli::Agy) {
            let pools = AgyPoolReading::cached(conn, state_dir, agy, now)?;
            for pool in pools {
                let start = pool.week_reset - Span::Week.length();
                let prwatch = 0.0;
                Self::keep_source(conn, pool.source, start, now, pool.week, prwatch)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/series.rs"]
mod tests;
