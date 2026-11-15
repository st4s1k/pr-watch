//! PR Watch's use of the week, one point per 15 minutes, for the Usage chart: kept after each check, from the last
//! reading of the plan (its week) and the units a % costs. The current week's points only.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde_json::json;

use crate::reading::Reading;
use crate::share::{Pass, Passes, Span};
use crate::store::Note;

const WEEK: Note = Note {
    kind: "usage-series",
    key: "week",
};
/// Seconds between two points.
const EVERY: i64 = 15 * 60;

/// The week's points in order, (when, % of the week PR Watch used).
#[derive(Debug, PartialEq)]
pub struct Series(Vec<(i64, f64)>);

impl std::ops::Deref for Series {
    type Target = [(i64, f64)];

    fn deref(&self) -> &[(i64, f64)] {
        &self.0
    }
}

impl Series {
    pub fn read(conn: &Connection) -> Result<Series, Failure> {
        let kept = WEEK.get(conn)?;
        Ok(Series(kept.as_array().map_or_else(Vec::new, |points| {
            points
                .iter()
                .filter_map(|point| Some((point[0].as_i64()?, point[1].as_f64()?)))
                .collect()
        })))
    }

    /// The points of the week from `start` on; None while the last of them is under 15 minutes old at `now`.
    fn of_week(self, start: i64, now: i64) -> Option<Series> {
        let kept: Vec<(i64, f64)> = self.0.into_iter().filter(|(at, _)| *at >= start).collect();
        kept.last()
            .is_none_or(|(at, _)| now - at >= EVERY)
            .then_some(Series(kept))
    }

    /// The check's hook: adds the point for `now` when the read is on, a reading and the units a % costs are known,
    /// and the last point is 15 minutes old; drops the points of weeks gone.
    pub fn keep(
        conn: &mut Connection,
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
            reset += Span::Week.length(); // the reading is older than its week
        }
        let start = reset - Span::Week.length();
        let Some(Series(mut points)) = Series::read(conn)?.of_week(start, now) else {
            return Ok(());
        };
        let used = Passes::of(passes).total(start) / per_point;
        points.push((now, (used * 1000.0).round() / 1000.0));
        WEEK.put(conn, &json!(points))
    }
}

#[cfg(test)]
#[path = "tests/series.rs"]
mod tests;
