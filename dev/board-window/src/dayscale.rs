// The Day view's scale: where builds stop within the day as one path, a line cut to the day's height (from 0 to its
// top, so nothing runs into the hours' strip under 0), and the y axis's round steps. As the terminal board's
// dayscale.ts and chart.ts clipPath (both gone with the terminal board's chart model). Pure.
use crate::read::{list, num};
use serde_json::Value;

const EPS: f64 = 1e-9;

/// The Day view's scale
pub struct DayScale;

impl DayScale {
    /// Where builds stop within the day, as one path: across each step, up to the next at its end
    pub fn steps(d: &Value) -> Vec<[f64; 2]> {
        list(&d["keep"])
            .iter()
            .flat_map(|s| [[num(s, "from"), num(s, "y")], [num(s, "to"), num(s, "y")]])
            .collect()
    }

    /// A path cut to the day's height, from `floor` to `high`, in runs: a line never runs into the hours' strip under the
    /// floor (the calendar starts under it on a day the week was ahead of it), as the terminal board's clipPath
    pub fn runs(path: &[[f64; 2]], floor: f64, high: f64) -> Vec<Vec<[f64; 2]>> {
        let cross = |a: [f64; 2], b: [f64; 2], y: f64| {
            [a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]), y]
        };
        let mut all: Vec<Vec<[f64; 2]>> = vec![];
        for w in path.windows(2) {
            let (mut a, mut b) = (w[0], w[1]);
            let mut kept = true;
            for (bound, under) in [(floor, true), (high, false)] {
                let out = |y: f64| if under { y < bound } else { y > bound };
                match (out(a[1]), out(b[1])) {
                    (true, true) => kept = false,
                    (true, false) => a = cross(a, b, bound),
                    (false, true) => b = cross(a, b, bound),
                    (false, false) => {}
                }
            }
            if !kept {
                continue;
            }
            match all.last_mut() {
                Some(run) if run.last() == Some(&a) => run.push(b),
                _ => all.push(vec![a, b]),
            }
        }
        all
    }

    /// Where the 100 % line sits in the day: at its real height (100 less the week used at the day's start), only once the
    /// day's top reaches it
    pub fn hundred(base: f64, high: f64) -> Option<f64> {
        (high + EPS >= 100.0 - base).then_some(100.0 - base)
    }

    /// A number with at most `places` decimals, none that are zeros: "99", "97.6"; a whole number keeps its digits: "30"
    fn plain(v: f64, places: usize) -> String {
        let text = format!("{v:.places$}");
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text
        }
    }

    /// The chart's floor, in heights from the day's start: 0 on a day that stays at or over its start level; on a day with
    /// a fall, its lowest week % rounded down to a whole 10 % (the maintainer's picture of Thu 12 Nov 02:24: 30.01 % was no
    /// floor after a reset). `lowest`: the day's lowest height from its start level
    pub fn floor(base: f64, lowest: f64) -> f64 {
        if lowest >= -EPS {
            return 0.0;
        }
        ((base + lowest) / 10.0).floor() * 10.0 - base
    }

    /// The y axis's marks with their labels, as (height in the day, label): every label is the real week % at its height.
    /// The bottom edge (`floor`, 0 unless the day fell) reads the week used there; round week-% steps (the step's decimals) sit above it,
    /// one less than a step from the bottom or the 100 % line left out; the 100 % line's mark only once the day reaches it.
    /// Above the line the height is extra usage, not week %, so no round mark sits there
    pub fn y_marks(base: f64, floor: f64, high: f64) -> Vec<(f64, String)> {
        // the same axis counted from the floor, its heights moved back by it
        let (base, high) = (base + floor, high - floor);
        let s = Self::step(high);
        let places = (-s.log10()).ceil().max(0.0) as usize;
        let top = Self::hundred(base, high);
        // one decimal, but two when that would read as a round mark (97.95 is not 98)
        let one: f64 = Self::plain(base, 1).parse().unwrap_or(base);
        let reads_round = (one / s).fract().abs() < EPS && (base - one).abs() > EPS;
        let own = Self::plain(base, if reads_round { 2 } else { 1 });
        let round = ((base / s).floor() as i64 + 1..)
            .map(|k| (k as f64 * s, k as f64 * s - base))
            .take_while(|(_, v)| *v <= high + EPS)
            .filter(|(_, v)| *v + EPS >= s && top.is_none_or(|t| t - *v + EPS >= s))
            .filter(|(_, v)| top.is_none_or(|t| (t - *v).abs() > EPS))
            .map(|(w, v)| (v, format!("{} %", Self::plain(w, places))));
        [(0.0, format!("{own} %"))]
            .into_iter()
            .chain(round)
            .chain(top.map(|t| (t, "100 %".to_string())))
            .map(|(v, label)| (v + floor, label))
            .collect()
    }

    /// The y axis's step: a few round numbers up the day's height
    pub fn step(high: f64) -> f64 {
        match high {
            h if h > 90.0 => 20.0,
            h if h > 40.0 => 10.0,
            h if h > 16.0 => 5.0,
            h if h > 6.0 => 2.0,
            h if h > 2.0 => 1.0,
            _ => 0.5,
        }
    }
}

#[cfg(test)]
#[path = "tests/dayscale.rs"]
mod tests;
