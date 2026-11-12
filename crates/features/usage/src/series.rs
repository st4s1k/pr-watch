//! PR Watch's use of the week, one point per 15 minutes, for the Usage chart: kept after each check, from the last
//! reading of the plan (its week) and the units a % costs. The current week's points only.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde_json::json;

use crate::share::{self, Pass, Passes, Span};
use crate::{reading, store};

const KIND: &str = "usage-series";
const KEY: &str = "week";
/// Seconds between two points.
const EVERY: i64 = 15 * 60;

/// The week's points in order, (when, % of the week PR Watch used).
pub fn read(conn: &Connection) -> Result<Vec<(i64, f64)>, Failure> {
    let kept = store::get(conn, KIND, KEY)?;
    Ok(kept.as_array().map_or_else(Vec::new, |points| {
        points
            .iter()
            .filter_map(|point| Some((point[0].as_i64()?, point[1].as_f64()?)))
            .collect()
    }))
}

/// The points of the week from `start` on; None while the last of them is under 15 minutes old at `now`.
fn of_week(points: Vec<(i64, f64)>, start: i64, now: i64) -> Option<Vec<(i64, f64)>> {
    let kept: Vec<(i64, f64)> = points.into_iter().filter(|(at, _)| *at >= start).collect();
    kept.last()
        .is_none_or(|(at, _)| now - at >= EVERY)
        .then_some(kept)
}

/// The check's hook: adds the point for `now` when the read is on, a reading and the units a % costs are known, and the
/// last point is 15 minutes old; drops the points of weeks gone.
pub fn keep(
    conn: &mut Connection,
    state_dir: &StateDir,
    now: i64,
    passes: &[Pass],
) -> Result<(), Failure> {
    let Some(last) = reading::last(conn, state_dir)? else {
        return Ok(());
    };
    let Some(per_point) = share::learned(conn, Span::Week)? else {
        return Ok(());
    };
    let mut reset = last.week_reset;
    while reset <= now {
        reset += Span::Week.length(); // the reading is older than its week
    }
    let start = reset - Span::Week.length();
    let Some(mut points) = of_week(read(conn)?, start, now) else {
        return Ok(());
    };
    let used = Passes::of(passes).total(start) / per_point;
    points.push((now, (used * 1000.0).round() / 1000.0));
    store::put(conn, KIND, KEY, &json!(points))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_kept_when_the_last_is_a_quarter_hour_old() {
        let points = vec![(1000, 1.0), (1900, 2.0)];
        assert_eq!(of_week(points.clone(), 0, 2799), None, "14 min 59 s");
        assert_eq!(of_week(points, 0, 2800).map(|kept| kept.len()), Some(2));
        assert_eq!(of_week(vec![], 0, 5).map(|kept| kept.len()), Some(0));
    }

    #[test]
    fn the_points_of_a_week_gone_are_dropped() {
        let points = vec![(100, 9.0), (999, 9.5), (1000, 0.1), (1500, 0.4)];
        let kept = of_week(points, 1000, 5000).unwrap();
        assert_eq!(kept, [(1000, 0.1), (1500, 0.4)]);
    }
}
