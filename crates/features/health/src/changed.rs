use serde_json::{json, Value};

pub(crate) struct Changed;

impl Changed {
    pub(crate) fn between(before: &Value, after: &Value) -> Vec<Value> {
        let (was, now) = (Self::checks(before), Self::checks(after));
        let colour = |checks: &[Value], id: &Value| {
            checks
                .iter()
                .find(|check| check["id"] == *id)
                .map(|check| check["level"].clone())
        };
        let moved = now
            .iter()
            .filter(|check| colour(was, &check["id"]).as_ref() != Some(&check["level"]));
        let gone = was
            .iter()
            .filter(|check| colour(now, &check["id"]).is_none());
        moved
            .chain(gone)
            .map(|check| json!({"id": check["id"], "name": check["name"]}))
            .collect()
    }

    fn checks(answer: &Value) -> &[Value] {
        answer["checks"].as_array().map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
#[path = "tests/changed.rs"]
mod tests;
