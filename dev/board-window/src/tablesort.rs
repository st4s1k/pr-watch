use crate::reader::items::Priority;
use crate::tables::Row;
use std::collections::HashMap;
use std::ops::Deref;

#[derive(Default)]
pub struct Sorts(HashMap<String, (usize, bool)>);

impl Deref for Sorts {
    type Target = HashMap<String, (usize, bool)>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

fn parse_cost(text: &str) -> Option<(u8, f64)> {
    let s = text.trim().trim_start_matches('~').trim();
    if s == "<0.1 %" {
        return Some((0, 0.05));
    }
    if let Some(n) = s
        .strip_suffix('%')
        .and_then(|n| n.trim().parse::<f64>().ok())
    {
        return Some((0, n));
    }
    if let Some(n) = s
        .strip_prefix('$')
        .and_then(|n| n.trim().parse::<f64>().ok())
    {
        return Some((1, n));
    }
    if let Some(rest) = s.strip_suffix(" tokens") {
        let rest = rest.trim();
        let (num, mult) = if let Some(n) = rest.strip_suffix('M') {
            (n, 1_000_000.0)
        } else if let Some(n) = rest.strip_suffix('k') {
            (n, 1_000.0)
        } else {
            (rest, 1.0)
        };
        return num.trim().parse::<f64>().ok().map(|v| (2, v * mult));
    }
    None
}

impl Sorts {
    pub fn sorted(&self, key: &str, mut rows: Vec<Row>) -> Vec<Row> {
        if let Some(&(col, up)) = self.0.get(key) {
            let cell = |r: &Row| r.cells.get(col).cloned().unwrap_or_default();
            rows.sort_by(|a, b| {
                let (x, y) = (cell(a), cell(b));
                let (xu, yu) = (x == "unknown", y == "unknown");
                if xu || yu {
                    return xu.cmp(&yu);
                }
                let by = if let (Some((u1, v1)), Some((u2, v2))) = (parse_cost(&x), parse_cost(&y))
                {
                    u1.cmp(&u2).then_with(|| v1.total_cmp(&v2))
                } else {
                    let levels = (Priority::of_label(&x), Priority::of_label(&y));
                    match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                        (Ok(p), Ok(q)) => p.total_cmp(&q),
                        _ => match levels {
                            (Some(p), Some(q)) => p.cmp(&q),
                            _ => x.cmp(&y),
                        },
                    }
                };
                if up {
                    by
                } else {
                    by.reverse()
                }
            });
        }
        rows
    }

    pub fn click(&mut self, key: &str, col: usize) {
        match self.0.get(key) {
            Some(&(c, false)) if c == col => self.0.remove(key),
            Some(&(c, true)) if c == col => self.0.insert(key.into(), (col, false)),
            _ => self.0.insert(key.into(), (col, true)),
        };
    }

    pub fn off(&mut self, key: &str) {
        self.0.remove(key);
    }
}
