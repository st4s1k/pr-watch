use super::falls::Falls;
use super::logs::Row;
use super::runners::Runners;
use super::series::Series;
use super::{World, WEEK};

pub struct Builds;

impl Builds {
    pub(super) fn now(w: &World, rows: &[Row], used: f64, week_reset: i64, now: i64) -> f64 {
        let (mine, _) = Runners::of(w, week_reset - WEEK).split(rows);
        let walk = Series::across(&mine, rows, &Falls::week_spans(w, used, week_reset, now));
        walk.last().map_or(0.0, |p| p.1)
    }
}
