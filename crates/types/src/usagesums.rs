#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moves {
    pub up: f64,
    pub down: f64,
}

pub struct UsageSums;

impl UsageSums {
    pub fn height_at(path: &[[f64; 2]], x: f64) -> f64 {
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

    pub fn level(path: &[[f64; 2]], x: f64, after: bool) -> f64 {
        match path.iter().rev().find(|p| p[0] <= x) {
            Some(p) if after && (p[0] - x).abs() < f64::EPSILON => p[1],
            _ => Self::height_at(path, x),
        }
    }

    pub fn moves(path: &[[f64; 2]], a: f64, b: f64) -> Moves {
        if path.is_empty() || b <= a {
            return Moves::default();
        }
        let mut walk = vec![[a, Self::height_at(path, a)]];
        walk.extend(path.iter().filter(|p| p[0] >= a && p[0] < b));
        walk.push([b, Self::height_at(path, b)]);
        walk.windows(2).fold(Moves::default(), |acc, w| {
            let d = w[1][1] - w[0][1];
            Moves {
                up: acc.up + d.max(0.0),
                down: acc.down + (-d).max(0.0),
            }
        })
    }

    pub fn climb(path: &[[f64; 2]], a: f64, b: f64) -> f64 {
        Self::moves(path, a, b).up
    }

    pub fn gave_back(path: &[[f64; 2]], a: f64, b: f64) -> f64 {
        Self::moves(path, a, b).down
    }

    pub fn allowed_day(base: f64, from: f64, to: f64) -> f64 {
        (100.0 - base) * ((to - from) / (100.0 - from).max(1e-9)).min(1.0)
    }
}

#[cfg(test)]
#[path = "tests/usagesums.rs"]
mod tests;
