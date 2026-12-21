use prw_answers::tickets::Tickets;
use serde_json::{json, Map, Value};

use crate::groups::WAITING;

pub(crate) struct TabJson;

impl TabJson {
    pub(crate) fn of(tickets: &Tickets) -> Value {
        let mut answer = json!(tickets);
        let Some(top) = answer.as_object_mut() else {
            return answer;
        };
        top.remove("checking");
        for group in Self::list(top, "groups") {
            let Some(group) = group.as_object_mut() else {
                continue;
            };
            Self::rows(group);
            if group.get("id").and_then(Value::as_str) != Some(WAITING) {
                group.entry("sprints").or_insert(Value::Null);
            }
            for fold in Self::list(group, "sprints") {
                let Some(fold) = fold.as_object_mut() else {
                    continue;
                };
                Self::rows(fold);
                if fold
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| id.starts_with("status:"))
                {
                    for row in Self::list(fold, "rows").filter_map(Value::as_object_mut) {
                        row.entry("subtasks").or_insert(Value::Null);
                    }
                }
            }
        }
        answer
    }

    fn list<'a>(
        object: &'a mut Map<String, Value>,
        key: &str,
    ) -> impl Iterator<Item = &'a mut Value> {
        object
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
    }

    fn rows(group: &mut Map<String, Value>) {
        for row in Self::list(group, "rows").filter_map(Value::as_object_mut) {
            Self::row(row);
        }
    }

    fn row(row: &mut Map<String, Value>) {
        if let Some(steps) = row.get_mut("steps").and_then(Value::as_object_mut) {
            steps.entry("pr").or_insert(Value::Null);
        }
        for sub in Self::list(row, "subtasks").filter_map(Value::as_object_mut) {
            Self::row(sub);
        }
    }
}

#[cfg(test)]
#[path = "tests/tabjson.rs"]
mod tests;
