use crate::snapshot::Snapshot;
use crate::whole::Whole;
use num_traits::ToPrimitive;
use serde_json::Value;

const EPS: f64 = 1e-9;

pub struct DayScale;

impl DayScale {
    pub fn steps(d: &Value) -> Vec<[f64; 2]> {
        Snapshot::list(&d["keep"])
            .iter()
            .flat_map(|s| {
                [
                    [Snapshot::num(s, "from"), Snapshot::num(s, "y")],
                    [Snapshot::num(s, "to"), Snapshot::num(s, "y")],
                ]
            })
            .collect()
    }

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

    pub fn hundred(base: f64, high: f64) -> Option<f64> {
        (high + EPS >= 100.0 - base).then_some(100.0 - base)
    }

    fn plain(v: f64, places: usize) -> String {
        let text = format!("{v:.places$}");
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text
        }
    }

    pub fn floor(base: f64, lowest: f64) -> f64 {
        if lowest >= -EPS {
            return 0.0;
        }
        ((base + lowest) / 10.0).floor() * 10.0 - base
    }

    pub fn y_marks(base: f64, floor: f64, high: f64) -> Vec<(f64, String)> {
        let (base, high) = (base + floor, high - floor);
        let s = Self::step(high);
        let places = Whole::count((-s.log10()).ceil());
        let top = Self::hundred(base, high);
        let one: f64 = Self::plain(base, 1).parse().unwrap_or(base);
        let reads_round = (one / s).fract().abs() < EPS && (base - one).abs() > EPS;
        let own = Self::plain(base, if reads_round { 2 } else { 1 });
        let round = (Whole::of((base / s).floor()) + 1..)
            .map(|k| {
                let whole = k.to_f64().unwrap_or_default() * s;
                (whole, whole - base)
            })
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
