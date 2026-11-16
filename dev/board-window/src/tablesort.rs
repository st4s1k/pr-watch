// How a table's rows sort: by a column's words, as numbers when both are numbers; a click on a column's name sorts by
// it, again the other way, a third time off (queue order); a click on "#" takes the sort off.
use crate::tables::Row;
use std::collections::HashMap;
use std::ops::Deref;

/// Each table's sort by its key: the column and whether it goes up
#[derive(Default)]
pub struct Sorts(HashMap<String, (usize, bool)>);

impl Deref for Sorts {
    type Target = HashMap<String, (usize, bool)>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Sorts {
    /// The rows in the table's sort, or as given when it is not sorted
    pub fn sorted(&self, key: &str, mut rows: Vec<Row>) -> Vec<Row> {
        if let Some(&(col, up)) = self.0.get(key) {
            let cell = |r: &Row| r.cells.get(col).cloned().unwrap_or_default();
            rows.sort_by(|a, b| {
                let (x, y) = (cell(a), cell(b));
                let by = match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                    (Ok(p), Ok(q)) => p.total_cmp(&q),
                    _ => x.cmp(&y),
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

    /// A click on column `col`'s name of table `key`
    pub fn click(&mut self, key: &str, col: usize) {
        match self.0.get(key) {
            Some(&(c, false)) if c == col => self.0.remove(key), // the third click: queue order
            Some(&(c, true)) if c == col => self.0.insert(key.into(), (col, false)),
            _ => self.0.insert(key.into(), (col, true)),
        };
    }

    /// Back to queue order
    pub fn off(&mut self, key: &str) {
        self.0.remove(key);
    }
}
