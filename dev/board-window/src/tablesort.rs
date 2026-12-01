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

impl Sorts {
    pub fn sorted(&self, key: &str, mut rows: Vec<Row>) -> Vec<Row> {
        if let Some(&(col, up)) = self.0.get(key) {
            let cell = |r: &Row| r.cells.get(col).cloned().unwrap_or_default();
            rows.sort_by(|a, b| {
                let (x, y) = (cell(a), cell(b));
                let levels = (Priority::of_label(&x), Priority::of_label(&y));
                let by = match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                    (Ok(p), Ok(q)) => p.total_cmp(&q),
                    _ => match levels {
                        (Some(p), Some(q)) => p.cmp(&q),
                        _ => x.cmp(&y),
                    },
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
