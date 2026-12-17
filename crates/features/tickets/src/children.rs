use std::collections::HashMap;

use serde_json::Value;

pub struct Children<'a> {
    subs: HashMap<&'a str, Vec<&'a Value>>,
    rows: HashMap<&'a str, &'a Value>,
}

impl<'a> Children<'a> {
    pub fn of(rows: &[&'a Value]) -> Self {
        #[cfg(test)]
        crate::looks::Looks::row_scan();
        let mut subs: HashMap<&str, Vec<&Value>> = HashMap::new();
        let mut keyed = HashMap::new();
        for row in rows.iter().copied() {
            if let Some(parent) = row["parent"]["key"].as_str() {
                subs.entry(parent).or_default().push(row);
            }
            if let Some(key) = row["key"].as_str() {
                keyed.entry(key).or_insert(row);
            }
        }
        Self { subs, rows: keyed }
    }

    pub fn under(&self, story: &str) -> &[&'a Value] {
        self.subs.get(story).map_or(&[], Vec::as_slice)
    }

    pub fn row(&self, key: &str) -> Option<&'a Value> {
        self.rows.get(key).copied()
    }
}
