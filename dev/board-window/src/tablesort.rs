// How a table's rows sort: by a column's words, as numbers when both are numbers; a click on a column's name sorts by
// it, again the other way.
use crate::tables::Row;
use crate::Board;

/// The rows in the table's sort, or as given when it is not sorted
pub fn sorted(b: &Board, key: &str, mut rows: Vec<Row>) -> Vec<Row> {
    if let Some(&(col, up)) = b.sorts.get(key) {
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

pub fn sort_by(b: &mut Board, key: &str, col: usize) {
    let up = !matches!(b.sorts.get(key), Some(&(c, true)) if c == col);
    b.sorts.insert(key.into(), (col, up));
}
