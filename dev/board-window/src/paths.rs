// A path of points (x in % of the week's time, y in % of the week used), its height at an x, and the part of it between
// two x, with the Day view's cuts of a path (the terminal board's chart.ts and dayview.ts, gone with it).
use crate::gate::At;

/// A path's height at `x`, from the points around it (the first or the last one outside them)
pub fn height_at(path: &[At], x: f64) -> f64 {
    let Some(after) = path.iter().position(|p| p[0] >= x) else {
        return path.last().map_or(0.0, |p| p[1]);
    };
    if after == 0 {
        return path[0][1];
    }
    let ([x0, y0], [x1, y1]) = (path[after - 1], path[after]);
    if x1 == x0 {
        y1
    } else {
        y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    }
}

/// The part of a path from x `a` to x `b`: the points within them and the ends where it crosses them; none when it has
/// none there
pub fn cut_at(path: &[At], a: f64, b: f64) -> Vec<At> {
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return vec![];
    };
    if last[0] < a || first[0] > b || a >= b {
        return vec![];
    }
    let (lo, hi) = (a.max(first[0]), b.min(last[0]));
    let mut cut = vec![[lo, height_at(path, lo)]];
    cut.extend(path.iter().filter(|p| p[0] > lo && p[0] < hi));
    cut.push([hi, height_at(path, hi)]);
    cut
}

/// The points from `from` on, the first one where the day starts when they began before it
pub fn in_day(points: &[At], from: f64) -> Vec<At> {
    let mut day = vec![];
    if points.first().is_some_and(|p| p[0] < from) {
        day.push([from, height_at(points, from)]);
    }
    day.extend(points.iter().filter(|p| p[0] >= from));
    day
}

/// A path cut at `to`: its points up to there, and the point where it crosses it
pub fn up_to(path: &[At], to: f64) -> Vec<At> {
    let mut cut = vec![];
    for (i, p) in path.iter().enumerate() {
        if p[0] <= to {
            cut.push(*p);
        } else {
            if let Some(q) = i.checked_sub(1).map(|j| path[j]) {
                cut.push([to, q[1] + (p[1] - q[1]) * (to - q[0]) / (p[0] - q[0])]);
            }
            break;
        }
    }
    cut
}
