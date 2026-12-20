use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    BadInput,
    Forbidden,
    NotFound,
    Conflict,
    Failed,
    Upstream,
}

impl RefusalKind {
    pub fn code(self) -> u16 {
        match self {
            RefusalKind::BadInput => 400,
            RefusalKind::Forbidden => 403,
            RefusalKind::NotFound => 404,
            RefusalKind::Conflict => 409,
            RefusalKind::Failed => 500,
            RefusalKind::Upstream => 502,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{words}")]
pub struct Refusal {
    pub kind: RefusalKind,
    pub words: String,
}

impl Refusal {
    pub fn new(kind: RefusalKind, words: impl Into<String>) -> Self {
        Self {
            kind,
            words: words.into(),
        }
    }

    pub fn bad_input(words: impl Into<String>) -> Self {
        Self::new(RefusalKind::BadInput, words)
    }

    pub fn forbidden(words: impl Into<String>) -> Self {
        Self::new(RefusalKind::Forbidden, words)
    }

    pub fn not_found(words: impl Into<String>) -> Self {
        Self::new(RefusalKind::NotFound, words)
    }

    pub fn conflict(words: impl Into<String>) -> Self {
        Self::new(RefusalKind::Conflict, words)
    }

    pub fn failed(words: impl Into<String>) -> Self {
        Self::new(RefusalKind::Failed, words)
    }

    pub fn upstream(words: impl Into<String>) -> Self {
        Self::new(RefusalKind::Upstream, words)
    }

    pub fn status_and_json(&self) -> (u16, Value) {
        match self.kind {
            RefusalKind::Failed => (
                500,
                json!({"ok": false, "error": "failed", "message": self.words}),
            ),
            RefusalKind::NotFound
            | RefusalKind::BadInput
            | RefusalKind::Forbidden
            | RefusalKind::Conflict
            | RefusalKind::Upstream => (
                self.kind.code(),
                json!({"ok": false, "message": self.words}),
            ),
        }
    }

    pub fn json_ok<T: Serialize>(value: &T) -> (u16, Value) {
        serde_json::to_value(value).map_or_else(
            |why| Refusal::failed(why.to_string()).status_and_json(),
            |json| (200, json),
        )
    }

    pub fn json_result<T: Serialize>(result: Result<T, Refusal>) -> (u16, Value) {
        match result {
            Ok(value) => Self::json_ok(&value),
            Err(refusal) => refusal.status_and_json(),
        }
    }

    pub fn from_json<T: DeserializeOwned>(value: Value) -> Result<T, Refusal> {
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn from_reply(code: u16, body: &Value) -> Self {
        let words = body["message"].as_str().unwrap_or_default().to_string();
        match code {
            400 => Self::bad_input(words),
            403 => Self::forbidden(words),
            404 => Self::not_found(words),
            409 => Self::conflict(words),
            502 => Self::upstream(words),
            _ => Self::failed(words),
        }
    }
}
