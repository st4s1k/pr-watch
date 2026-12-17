use std::time::Duration;

use serde_json::Value;

pub(super) struct Call {
    pub method: &'static str,
    pub path: String,
    pub headers: Vec<(&'static str, String)>,
    pub json: Option<Value>,
    pub limit: Duration,
    pub retryable: bool,
}

impl Call {
    pub fn get(path: &str, limit: Duration) -> Call {
        Call {
            method: "GET",
            path: path.into(),
            headers: Vec::new(),
            json: None,
            limit,
            retryable: true,
        }
    }

    pub fn post(path: &str, json: Value, limit: Duration) -> Call {
        Call {
            method: "POST",
            json: Some(json),
            ..Call::get(path, limit)
        }
    }

    pub fn mutate(path: &str, json: Value, limit: Duration) -> Call {
        Call {
            method: "POST",
            json: Some(json),
            retryable: false,
            ..Call::get(path, limit)
        }
    }

    pub fn write(method: &'static str, path: &str, json: Option<Value>, limit: Duration) -> Call {
        Call {
            method,
            json,
            retryable: false,
            ..Call::get(path, limit)
        }
    }

    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Call {
        self.headers.push((name, value.into()));
        self
    }
}
