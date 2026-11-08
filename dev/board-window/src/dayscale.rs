// The Day view's scale: where builds stop within the day as one path, a line cut to the day's height (from 0 to its
// top, so nothing runs into the hours' strip under 0), and the y axis's round steps. As the terminal board's
// dayscale.ts and chart.ts clipPath (both gone with the terminal board's chart model). Pure.
use crate::read::{list, num};
use serde_json::Value;

/// Where builds stop within the day, as one path: across each step, up to the next at its end
pub fn steps(d: &Value) -> Vec<[f64; 2]> {
    list(&d["keep"])
        .iter()
        .flat_map(|s| [[num(s, "from"), num(s, "y")], [num(s, "to"), num(s, "y")]])
        .collect()
}

/// A path cut to the day's height, from 0 to `high`, in runs: a line never runs into the hours' strip under 0 (the
/// calendar starts under it on a day the week was ahead of it), as the terminal board's clipPath
pub fn runs(path: &[[f64; 2]], high: f64) -> Vec<Vec<[f64; 2]>> {
    let cross =
        |a: [f64; 2], b: [f64; 2], y: f64| [a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]), y];
    let mut all: Vec<Vec<[f64; 2]>> = vec![];
    for w in path.windows(2) {
        let (mut a, mut b) = (w[0], w[1]);
        let mut kept = true;
        for (bound, under) in [(0.0, true), (high, false)] {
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

/// Where the 100 % line sits in the day: at its real height (100 less the week used at the day's start) once the day's top
/// reaches it, else at the chart's top edge, so the day's curve keeps the whole height
pub fn hundred(base: f64, high: f64) -> f64 {
    if high >= 100.0 - base { 100.0 - base } else { high * 1.04 }
}

/// The y axis's step: a few round numbers up the day's height
pub fn step(high: f64) -> f64 {
    match high {
        h if h > 16.0 => 5.0,
        h if h > 6.0 => 2.0,
        h if h > 2.0 => 1.0,
        _ => 0.5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cut_to_the_day_s_height() {
        // the calendar from under 0 (the week ahead of it at the day's start) up past the top
        let cut = runs(&[[0.0, -2.0], [2.0, 2.0], [4.0, 6.0]], 4.0);
        assert_eq!(cut, vec![vec![[1.0, 0.0], [2.0, 2.0], [3.0, 4.0]]]);
        assert!(runs(&[[0.0, -2.0], [1.0, -1.0]], 4.0).is_empty());
    }

    #[test]
    fn the_height_steps_in_round_numbers() {
        assert_eq!(step(18.1), 5.0);
        assert_eq!(step(13.9), 2.0);
        assert_eq!(step(4.0), 1.0);
        assert_eq!(step(1.0), 0.5);
    }
}
