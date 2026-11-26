use super::falls::Falls;
use super::lines::{Line, Track, Walk};
use super::logs::Row;
use super::pause::Pause;
use super::pieces::Piece;
use super::runners::Runners;
use super::series::Series;
use super::workday::Workday;
use super::{World, HOUR, WEEK};
use crate::reader::gaterule::{Gate, Mode};

pub struct Builds<'a> {
    pub mode: Mode,
    pub own: f64,
    pub track: Track,
    pub g: &'a Gate,
    pub work: Option<Workday>,
    pub day_from: Option<f64>,
}

impl<'a> Builds<'a> {
    fn now(w: &World, rows: &[Row], used: f64, week_reset: i64, now: i64) -> (f64, Walk) {
        let (mine, _) = Runners::of(w, week_reset - WEEK).split(rows);
        let walk = Series::across(&mine, rows, &Falls::week_spans(w, used, week_reset, now));
        (walk.last().map_or(0.0, |p| p.1), walk)
    }

    pub fn opens(mode: Mode, week_reset: i64) -> i64 {
        if mode.is_auto() {
            week_reset
        } else {
            week_reset - Pause::FREE_HOURS * HOUR
        }
    }

    pub fn top(
        mode: Mode,
        g: &Gate,
        now: i64,
        reset: i64,
        work: Option<Workday>,
        tz: &jiff::tz::TimeZone,
    ) -> f64 {
        if mode == Mode::AutoDaily {
            100.0 - Workday::kept(g, mode, now, reset, work, tz)
        } else {
            100.0
        }
    }

    pub fn watch(
        w: &World,
        g: &'a Gate,
        rows: &[Row],
        used: f64,
        week_reset: i64,
        now: i64,
    ) -> Builds<'a> {
        let mode = g.mode;
        let (own, walk) = Builds::now(w, rows, used, week_reset, now);
        let start = week_reset - WEEK;
        let daily = mode == Mode::AutoDaily;
        let all: Vec<&Row> = rows.iter().collect();
        let week = if daily {
            Series::week_walk(&all, &Falls::week_spans(w, used, week_reset, now))
        } else {
            vec![]
        };
        let work = daily.then(|| Workday::now(w, now));
        let now_rate = g.from_now();
        let mut made: Vec<Piece> = vec![];
        if work.is_some() || now_rate {
            let file = w.state("gate-pieces.json");
            let saved = Piece::load(w, w.json(&file).as_ref(), week_reset);
            made = match work {
                Some(k) => Piece::update(g, &saved, &walk, &week, now, week_reset, k, &w.tz),
                None => Piece::from_now(&saved, g.rate, own, now),
            };
            if !Piece::same(&made, &saved) {
                w.put(&file, &Piece::text(week_reset, &made, &w.tz));
            }
        }
        let line_for = if now_rate {
            Piece::rate_line(&made)
        } else if daily {
            Piece::line_for(&made, week_reset, &w.tz)
        } else {
            Track::maker(mode, g, &walk, start, week_reset, &week, None, &w.tz)
        };
        let today = Line::day_start(now, week_reset, &w.tz);
        let day_from = made
            .iter()
            .filter(|_| !now_rate)
            .find(|p| p.at >= today)
            .map(|p| p.y0);
        Builds {
            mode,
            own,
            track: line_for(now),
            g,
            work,
            day_from,
        }
    }
}
