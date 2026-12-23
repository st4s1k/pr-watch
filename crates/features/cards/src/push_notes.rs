use prw_pr::engine::{CARRIED, CONFLICT_UNMERGED};
use prw_pr::pr::Pr;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RebasePart {
    pub state: String,
    pub text: String,
    pub at: String,
    pub detail: String,
    pub extra: Map<String, Value>,
}

impl RebasePart {
    pub fn json(&self) -> Value {
        let mut map = self.extra.clone();
        if !self.state.is_empty() {
            map.insert("state".into(), json!(self.state));
        }
        if !self.text.is_empty() {
            map.insert("text".into(), json!(self.text));
        }
        if !self.at.is_empty() {
            map.insert("at".into(), json!(self.at));
        }
        if !self.detail.is_empty() {
            map.insert("detail".into(), json!(self.detail));
        }
        Value::Object(map)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConflictPart {
    pub files: Vec<String>,
}

impl ConflictPart {
    pub fn json(&self) -> Value {
        json!({"files": self.files})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarriedReview {
    pub local: bool,
    pub from: Option<String>,
    pub base: Option<String>,
    pub main: Option<String>,
}

impl CarriedReview {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        if self.local {
            map.insert("local".into(), json!(true));
        }
        map.insert("from".into(), json!(self.from));
        map.insert("base".into(), json!(self.base));
        map.insert("main".into(), json!(self.main));
        Value::Object(map)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixPushLine {
    pub text: String,
    pub needs: bool,
    pub sha: Option<String>,
    pub ids: Vec<String>,
    pub has_ids: bool,
}

impl FixPushLine {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("text".into(), json!(self.text));
        map.insert("needs".into(), json!(self.needs));
        if let Some(sha) = &self.sha {
            map.insert("sha".into(), json!(sha));
            if self.has_ids {
                map.insert("ids".into(), json!(self.ids));
            } else {
                map.insert("ids".into(), Value::Null);
            }
            map.insert("others".into(), json!([]));
        }
        Value::Object(map)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixPushState {
    pub on: bool,
    pub holding: bool,
    pub says: Option<String>,
    pub line: Option<FixPushLine>,
}

impl FixPushState {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("on".into(), json!(self.on));
        if self.holding {
            map.insert("holding".into(), json!(true));
        }
        if let Some(says) = &self.says {
            map.insert("says".into(), json!(says));
        }
        if let Some(line) = &self.line {
            map.insert("line".into(), line.json());
        }
        Value::Object(map)
    }
}

pub struct PushNotes {
    pub auto: bool,
    pub pushed: Value,
    pub hold: String,
    pub lost: String,
    pub rebase: Value,
    conflict: Value,
    carried: Value,
}

impl PushNotes {
    pub(crate) fn of(conn: &Db, key: &str) -> Result<Self, Failure> {
        Ok(Self {
            auto: keep::Keep::on(conn)
                .switch(key, "auto_push")?
                .unwrap_or(false),
            pushed: keep::Keep::on(conn)
                .note_get("pushed", key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            hold: keep::Keep::on(conn)
                .note_get("pushhold", key)?
                .unwrap_or_default(),
            lost: keep::Keep::on(conn)
                .note_get("pushlost", key)?
                .unwrap_or_default(),
            rebase: keep::Keep::on(conn)
                .note_get("rebase-result", key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            conflict: keep::Keep::on(conn)
                .note_get(CONFLICT_UNMERGED, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            carried: keep::Keep::on(conn)
                .note_get(CARRIED, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
        })
    }

    pub fn conflict_typed(&self, head: &str) -> Option<ConflictPart> {
        let map = self.conflict.as_object()?;
        if map.get("head").and_then(Value::as_str) != Some(head) {
            return None;
        }
        let files = map.get("files")?.as_array()?;
        Some(ConflictPart {
            files: files
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
        })
    }

    pub fn conflict_part(&self, head: &str) -> Value {
        self.conflict_typed(head)
            .map_or(Value::Null, |part| part.json())
    }

    #[cfg(test)]
    pub fn line(&self, state: Pr, head: &str, held: bool) -> Value {
        self.line_typed(state, head, held).json()
    }

    pub fn line_typed(&self, state: Pr, head: &str, held: bool) -> FixPushState {
        let mut push = FixPushState {
            on: self.auto,
            ..FixPushState::default()
        };
        let hold = if state == Pr::Staged && held {
            Some("Fixes staged, waiting for you: Auto-push is off".to_string())
        } else if state == Pr::Pushing && !self.hold.is_empty() {
            Some(format!("Fixes staged, the push waits: {}", self.hold))
        } else {
            None
        };
        if let Some(says) = hold {
            push.holding = true;
            push.says = Some(says.clone());
            push.line = Some(FixPushLine {
                text: says,
                needs: true,
                ..FixPushLine::default()
            });
        } else if !self.lost.is_empty() && self.lost == head {
            push.line = Some(FixPushLine {
                text: "not pushed: pushed meanwhile".into(),
                needs: false,
                ..FixPushLine::default()
            });
        } else if let Some(sha) = self
            .pushed
            .as_object()
            .and_then(|map| map.get("sha"))
            .and_then(Value::as_str)
            .filter(|sha| *sha == head)
        {
            let ids_val = self.pushed.as_object().and_then(|map| map.get("ids"));
            let has_ids = ids_val.is_some_and(Value::is_array);
            let ids: Vec<String> = ids_val
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            push.line = Some(FixPushLine {
                text: format!("pushed {}", sha.chars().take(7).collect::<String>()),
                needs: false,
                sha: Some(sha.to_string()),
                ids,
                has_ids,
            });
        }
        push
    }

    pub fn carried_typed(&self, head: &str) -> Option<CarriedReview> {
        let last = self.carried.as_object()?;
        if last.get("to").and_then(Value::as_str) != Some(head) {
            return None;
        }
        let short = |name: &str| {
            last.get(name)
                .and_then(Value::as_str)
                .map(|sha| sha.chars().take(7).collect::<String>())
        };
        Some(CarriedReview {
            local: false,
            from: short("from"),
            base: last.get("base").and_then(Value::as_str).map(str::to_string),
            main: short("main"),
        })
    }

    pub fn rebase_typed(&self, head: &str) -> Option<RebasePart> {
        let last = self.rebase.as_object()?;
        let state = last.get("state").and_then(Value::as_str)?;
        let about = match state {
            "rebased" => last.get("newHead").and_then(Value::as_str) == Some(head),
            "skipped" => last.get("head").and_then(Value::as_str) == Some(head),
            _ => false,
        };
        if !about {
            return None;
        }
        let mut extra = last.clone();
        extra.retain(|name, _| !["head", "main", "newHead"].contains(&name.as_str()));
        let text = extra
            .remove("text")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        let at = extra
            .remove("at")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        let detail = extra
            .remove("detail")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        extra.remove("state");
        Some(RebasePart {
            state: state.to_string(),
            text,
            at,
            detail,
            extra,
        })
    }

    pub fn rebase_part(&self, head: &str) -> Value {
        self.rebase_typed(head)
            .map_or(Value::Null, |part| part.json())
    }
}

#[cfg(test)]
#[path = "tests/push_notes.rs"]
mod tests;
