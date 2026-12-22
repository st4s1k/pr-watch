use serde_json::{Map, Value};

use crate::repos::RepoKey;

struct Row {
    key: Option<RepoKey>,
    value: Value,
}

pub struct Merge<'a> {
    before: &'a Value,
    form: &'a Value,
}

impl<'a> Merge<'a> {
    pub fn of(before: &'a Value, form: &'a Value) -> Self {
        Self { before, form }
    }

    pub fn onto(&self, fresh: &Value) -> Value {
        let mut merged = fresh.clone();
        Self::objects(self.before, self.form, &mut merged);
        if self.form.get("repos").is_some() && self.form.get("repos") != self.before.get("repos") {
            merged["repos"] = self.rows(fresh);
        }
        if let Some(references) = self.references(fresh) {
            merged["reference_repos"] = references;
        }
        merged
    }

    fn objects(before: &Value, form: &Value, at: &mut Value) {
        let (Some(form_map), Some(at_map)) = (form.as_object(), at.as_object_mut()) else {
            return;
        };
        let empty = Map::new();
        let before_map = before.as_object().unwrap_or(&empty);
        for key in before_map.keys().filter(|key| !form_map.contains_key(*key)) {
            at_map.remove(key);
        }
        for (key, value) in form_map {
            let was = before_map.get(key);
            if was == Some(value) {
                continue;
            }
            match at_map.get_mut(key) {
                Some(inner) if inner.is_object() && value.is_object() => {
                    Self::objects(was.unwrap_or(&Value::Null), value, inner);
                }
                Some(_) if was.is_none() => {}
                _ => {
                    at_map.insert(key.clone(), value.clone());
                }
            }
        }
    }

    fn keyed(config: &Value) -> Vec<Row> {
        config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| Row {
                key: RepoKey::of_entry(row, config),
                value: row.clone(),
            })
            .collect()
    }

    fn position(rows: &[Row], key: Option<&RepoKey>) -> Option<usize> {
        key?;
        rows.iter().position(|other| other.key.as_ref() == key)
    }

    fn rows(&self, fresh: &Value) -> Value {
        let (was, now, mut kept) = (
            Self::keyed(self.before),
            Self::keyed(self.form),
            Self::keyed(fresh),
        );
        for gone in &was {
            if Self::position(&now, gone.key.as_ref()).is_none() {
                if let Some(at) = Self::position(&kept, gone.key.as_ref()) {
                    kept.remove(at);
                }
            }
        }
        for row in now {
            let was_row = Self::position(&was, row.key.as_ref()).map(|at| &was[at].value);
            if was_row == Some(&row.value) {
                continue;
            }
            match Self::position(&kept, row.key.as_ref()) {
                Some(at) => Self::objects(
                    was_row.unwrap_or(&Value::Null),
                    &row.value,
                    &mut kept[at].value,
                ),
                None => kept.push(row),
            }
        }
        Value::Array(kept.into_iter().map(|row| row.value).collect())
    }

    fn references(&self, fresh: &Value) -> Option<Value> {
        let listed = |config: &'a Value| config.get("reference_repos").and_then(Value::as_array);
        let was = listed(self.before).map_or(&[][..], Vec::as_slice);
        let now = listed(self.form)?;
        let file = fresh.get("reference_repos")?.as_array()?;
        if file == was || now == was {
            return None;
        }
        let kept = file
            .iter()
            .filter(|entry| now.contains(entry) || !was.contains(entry));
        let added = now
            .iter()
            .filter(|entry| !was.contains(entry) && !file.contains(entry));
        Some(kept.chain(added).cloned().collect())
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
