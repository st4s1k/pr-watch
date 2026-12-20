use prw_answers::health::{Check, Moved};
#[cfg(test)]
use serde_json::{json, Value};

pub(crate) struct Changed;

impl Changed {
    fn level_of<'a>(checks: &'a [Check], id: &str) -> Option<&'a str> {
        checks
            .iter()
            .find(|check| check.id == id)
            .map(|check| check.level.as_str())
    }

    pub(crate) fn between_checks(before: &[Check], after: &[Check]) -> Vec<Moved> {
        let moved = after
            .iter()
            .filter(|check| Self::level_of(before, &check.id) != Some(check.level.as_str()));
        let gone = before
            .iter()
            .filter(|check| Self::level_of(after, &check.id).is_none());
        moved
            .chain(gone)
            .map(|check| Moved {
                id: check.id.clone(),
                name: check.name.clone(),
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn between(before: &Value, after: &Value) -> Vec<Value> {
        let parse = |val: &Value| -> Vec<Check> {
            val["checks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| serde_json::from_value(row.clone()).ok())
                .collect()
        };
        Self::between_checks(&parse(before), &parse(after))
            .into_iter()
            .map(|m| json!({"id": m.id, "name": m.name}))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/changed.rs"]
mod tests;
