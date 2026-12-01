use crate::clock::Clock;
use crate::curve::WEEK_MS;
use crate::gate::{day_end_of, keep_line};
use crate::reader::gaterule::Mode;
use crate::reader::usage::{Usage, KEEP_DAY};
use crate::whole::Whole;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

pub struct Step {
    pub from: f64,
    pub to: f64,
    pub y: f64,
}

impl Step {
    pub fn json(&self) -> Value {
        json!({ "from": self.from, "to": self.to, "y": self.y })
    }
}

pub fn keep_steps(u: &Usage, tz: &TimeZone) -> Option<Vec<Step>> {
    let flat = keep_line(u)?;
    let whole = || {
        Some(vec![Step {
            from: 0.0,
            to: 100.0,
            y: flat,
        }])
    };
    let mode = u.gate.mode;
    let start = u.series().and_then(|s| Clock::iso(&s.start, tz));
    let reset = u.pace_line.as_ref().and_then(|l| Clock::iso(&l.to, tz));
    let (Some(start), Some(reset)) = (start, reset) else {
        return whole();
    };
    if mode != Mode::Workdays && mode != Mode::AutoDaily {
        return whole();
    }
    let daily = mode == Mode::AutoDaily;
    let (day, weekend) = if daily {
        (
            u.auto_day.unwrap_or(KEEP_DAY),
            Some(u.auto_weekend.unwrap_or(KEEP_DAY)),
        )
    } else {
        (u.gate.keep_day, None)
    };
    let end = day_end_of(u);
    let most = if daily { 100.0 - u.gate.floor } else { 100.0 };
    let first = Clock::date_of(start, tz)?;
    let mut breaks = vec![start];
    for d in 0..=7 {
        let day = Clock::at(first, d, Whole::of((end * 3600.0).ceil()), tz)?;
        let work = (1..=5).contains(&Clock::weekday(day, tz)?);
        if (work || daily) && day > start && day.to_f64()? < start.to_f64()? + WEEK_MS {
            breaks.push(day);
        }
    }
    let x = |t: i64| (t - start).to_f64().unwrap_or_default() / WEEK_MS * 100.0;
    let mut steps: Vec<Step> = vec![];
    for (i, &t) in breaks.iter().enumerate() {
        let y = 100.0 - Clock::kept_left(t, reset, end, day, weekend, most, tz)?;
        let to = breaks.get(i + 1).map_or(100.0, |&next| x(next));
        match steps.last_mut() {
            Some(last) if last.y == y => last.to = to,
            _ => steps.push(Step {
                from: if i == 0 { 0.0 } else { x(t) },
                to,
                y,
            }),
        }
    }
    Some(steps)
}

pub fn steps_in(steps: &[Step], from: f64, to: f64) -> Vec<Step> {
    steps
        .iter()
        .filter(|st| st.to > from && st.from < to)
        .map(|st| Step {
            from: st.from.max(from),
            to: st.to.min(to),
            y: st.y,
        })
        .collect()
}
