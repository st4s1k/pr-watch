use crate::reader::gaterule::Gate;
use crate::reader::usage::Usage;

pub const WEEK_MS: f64 = 168.0 * 3600.0 * 1000.0;
pub const HOUR: f64 = 100.0 / 168.0;

pub const DAY_END: f64 = 18.0;

#[derive(Clone, Copy)]
pub struct Shape {
    pub pause_start: f64,
    pub corner: f64,
    pub points: f64,
    pub follow: Option<[f64; 2]>,
}

pub fn shape_of(g: &Gate, now: i64) -> Shape {
    Shape {
        pause_start: g.pause_start,
        corner: g.corner,
        points: crate::spend::effective_points(g, now),
        follow: None,
    }
}

pub fn shape_in(u: &Usage) -> Shape {
    Shape {
        follow: u.follow,
        ..shape_of(
            &u.gate,
            crate::gate::now_ms(u, &jiff::tz::TimeZone::system()),
        )
    }
}

pub(crate) fn softmax(a: f64, b: f64, r: f64) -> f64 {
    if r <= 0.0 {
        return a.max(b);
    }
    let m = a.max(b);
    m + r * (((a - m) / r).exp() + ((b - m) / r).exp()).ln()
}

pub(crate) fn softmin(a: f64, b: f64, r: f64) -> f64 {
    -softmax(-a, -b, r)
}

pub fn cal_at(from: f64, x: f64) -> f64 {
    (x - from) / (100.0 - from) * 100.0
}

pub fn line_y(from: [f64; 2], cal: f64) -> f64 {
    let [x0, y0] = from;
    if x0 >= 100.0 {
        return y0;
    }
    (y0 + (100.0 - y0).max(0.0) * (cal - x0) / (100.0 - x0)).min(100.0)
}

pub fn pause_cal(sh: &Shape, cal: f64, drop: f64) -> f64 {
    if let Some(anchor) = sh.follow {
        return (line_y(anchor, cal) - drop).max(0.0);
    }
    (softmin(sh.pause_start * cal, cal + sh.points, sh.corner) - drop).max(0.0)
}

pub fn pause_y(sh: &Shape, from: f64, x: f64, drop: f64) -> f64 {
    pause_cal(sh, cal_at(from, x), drop)
}

pub fn first_x(test: impl Fn(f64) -> bool, lo: f64, hi: f64) -> Option<f64> {
    if test(lo) {
        return Some(lo);
    }
    let mut x = lo;
    while x < hi {
        let a = x;
        x = hi.min(x + 0.1);
        if test(x) {
            let (mut low, mut high) = (a, x);
            while high - low > 1e-12 {
                let mid = f64::midpoint(low, high);
                if test(mid) {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            return Some((high * 1e9).round() / 1e9);
        }
    }
    None
}
