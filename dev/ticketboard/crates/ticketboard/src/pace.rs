use serde_json::{json, Value};

use crate::jira::asked;
use crate::Error;

pub const BASE_MS: i64 = 30 * 1000;
pub const URL_BASE_MS: i64 = 2 * 60 * 1000;
pub const MAX_MS: i64 = 15 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub github: i64,
    pub jira: i64,
    pub urls: i64,
}

pub fn fresh() -> Pace {
    Pace {
        github: BASE_MS,
        jira: BASE_MS,
        urls: URL_BASE_MS,
    }
}

impl Pace {
    fn of(v: &Value) -> Option<Pace> {
        v.is_object().then(|| Pace {
            github: v["github"].as_i64().unwrap_or(BASE_MS),
            jira: v["jira"].as_i64().unwrap_or(BASE_MS),
            urls: v["urls"].as_i64().unwrap_or(URL_BASE_MS),
        })
    }

    fn to_json(self) -> Value {
        json!({"github": self.github, "jira": self.jira, "urls": self.urls})
    }
}

fn longer(wait: i64, base: i64) -> i64 {
    MAX_MS.min(base.max(wait) * 2)
}

pub fn next(pace: Option<Pace>, read: Option<&str>, changed: bool) -> Pace {
    let (Some(pace), Some(read), false) = (pace, read, changed) else {
        return fresh();
    };
    match read {
        "github" => Pace {
            github: longer(pace.github, BASE_MS),
            ..pace
        },
        "jira" => Pace {
            jira: longer(pace.jira, BASE_MS),
            ..pace
        },
        "urls" => Pace {
            urls: longer(pace.urls, URL_BASE_MS),
            ..pace
        },
        _ => fresh(),
    }
}

pub fn keep_s(wait_ms: i64) -> i64 {
    30.max((wait_ms + 500).div_euclid(1000) - 2)
}

pub(crate) fn word(ask: &str) -> Result<String, Error> {
    let ask = asked(ask)?;
    let pace = next(
        Pace::of(&ask["pace"]),
        ask["read"].as_str(),
        ask["changed"] == true,
    );
    Ok(format!("{}\n", pace.to_json()))
}

#[cfg(test)]
#[path = "tests/pace.rs"]
mod tests;
