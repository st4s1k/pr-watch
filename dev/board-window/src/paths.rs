use crate::gate::At;

pub struct Paths<'a>(pub &'a [At]);

impl Paths<'_> {
    pub fn height_at(&self, x: f64) -> f64 {
        let path = self.0;
        let Some(after) = path.iter().position(|p| p[0] >= x) else {
            return path.last().map_or(0.0, |p| p[1]);
        };
        if after == 0 {
            return path[0][1];
        }
        let ([x0, y0], [x1, y1]) = (path[after - 1], path[after]);
        if (x1 - x0).abs() < f64::EPSILON {
            y1
        } else {
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        }
    }

    pub fn cut(&self, a: f64, b: f64) -> Vec<At> {
        let path = self.0;
        let (Some(first), Some(last)) = (path.first(), path.last()) else {
            return vec![];
        };
        if last[0] < a || first[0] > b || a >= b {
            return vec![];
        }
        let (lo, hi) = (a.max(first[0]), b.min(last[0]));
        let mut cut = vec![[lo, self.height_at(lo)]];
        cut.extend(path.iter().filter(|p| p[0] > lo && p[0] < hi));
        cut.push([hi, self.height_at(hi)]);
        cut
    }

    pub fn in_day(&self, from: f64) -> Vec<At> {
        let points = self.0;
        let mut day = vec![];
        if points.first().is_some_and(|p| p[0] < from) {
            day.push([from, self.height_at(from)]);
        }
        day.extend(points.iter().filter(|p| p[0] >= from));
        day
    }

    pub fn up_to(&self, to: f64) -> Vec<At> {
        let path = self.0;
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
}
