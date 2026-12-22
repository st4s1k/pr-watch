use prw_core::log::{self, OrLog};
use prw_store::{keep, store};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use serde_json::{Map, Value};

const KEY: &str = "update";

pub(crate) struct Saved<'a>(pub &'a StateDir);

impl Saved<'_> {
    pub(crate) fn read(&self) -> Value {
        Value::Object(self.kept().unwrap_or_default())
    }

    pub(crate) fn read_or_log(&self) -> Option<Value> {
        self.kept()
            .map(Value::Object)
            .map_err(|why| {
                log::action(&format!(
                    "update status: it cannot be read, nothing is written or installed: {why}"
                ));
            })
            .ok()
    }

    fn kept(&self) -> Result<Map<String, Value>, Failure> {
        let conn = store::open(&self.0.db()).map_err(usage)?;
        let text = keep::Keep::on(&conn).serve_get(KEY)?;
        Ok(text
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    pub(crate) fn write(&self, saved: &Value) {
        if let Ok(conn) = store::open(&self.0.db()) {
            keep::Keep::on(&conn)
                .serve_put(KEY, &saved.to_string())
                .or_log("update status");
        }
    }

    pub(crate) fn remember(&self, fields: Value) {
        if let Value::Object(fields) = fields {
            self.change(|saved| saved.extend(fields));
        }
    }

    pub(crate) fn forget(&self, key: &str) {
        self.change(|saved| {
            saved.remove(key);
        });
    }

    fn change(&self, change: impl FnOnce(&mut Map<String, Value>)) {
        let changed = self.kept().map(|mut saved| {
            change(&mut saved);
            self.write(&Value::Object(saved));
        });
        changed.or_log("update status");
    }
}

#[cfg(test)]
#[path = "tests/saved.rs"]
mod tests;
