use prw_types::{clock, PrNumber};
use serde::{Deserialize, Serialize, Serializer};

use crate::wire::NullDefault;

const JUST_NOW: i64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogName {
    Events,
    Errors,
}

impl LogName {
    pub const ALL: [LogName; 2] = [LogName::Events, LogName::Errors];

    pub fn parse(key: &str) -> Option<LogName> {
        Self::ALL.into_iter().find(|one| one.key() == key)
    }

    pub fn key(self) -> &'static str {
        match self {
            LogName::Events => "events",
            LogName::Errors => "errors",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            LogName::Events => "Events",
            LogName::Errors => "Errors",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LogLine {
    pub n: i64,
    pub at: String,
    pub id: Option<String>,
    pub repo: Option<String>,
    pub number: Option<PrNumber>,
    pub url: Option<String>,
    pub kind: String,
    pub text: String,
    pub details: Vec<String>,
    pub severity: String,
    pub source: String,
    pub message: String,
    pub detail: Option<String>,
}

#[derive(Serialize)]
struct EventLogWire<'a> {
    n: i64,
    at: &'a str,
    repo: &'a Option<String>,
    number: &'a Option<PrNumber>,
    url: &'a Option<String>,
    kind: &'a str,
    text: &'a str,
    details: &'a [String],
}

#[derive(Serialize)]
struct ErrorLogWire<'a> {
    n: i64,
    at: &'a str,
    id: &'a Option<String>,
    source: &'a str,
    severity: &'a str,
    repo: &'a Option<String>,
    message: &'a str,
    detail: &'a Option<String>,
}

impl Serialize for LogLine {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.severity.is_empty() || self.id.is_some() {
            ErrorLogWire {
                n: self.n,
                at: &self.at,
                id: &self.id,
                source: &self.source,
                severity: &self.severity,
                repo: &self.repo,
                message: &self.message,
                detail: &self.detail,
            }
            .serialize(serializer)
        } else {
            EventLogWire {
                n: self.n,
                at: &self.at,
                repo: &self.repo,
                number: &self.number,
                url: &self.url,
                kind: &self.kind,
                text: &self.text,
                details: &self.details,
            }
            .serialize(serializer)
        }
    }
}

impl LogLine {
    pub fn ago(secs: i64, now: i64) -> String {
        let age = now - secs;
        if age < JUST_NOW {
            "just now".into()
        } else {
            format!("{} ago", clock::span(age))
        }
    }

    pub fn when<'a>(&'a self, now: i64, more: impl IntoIterator<Item = &'a str>) -> String {
        let mut when = String::new();
        let mut part = |part: &str| {
            if part.is_empty() {
                return;
            }
            if !when.is_empty() {
                when.push_str(" · ");
            }
            when.push_str(part);
        };
        match clock::parse(&self.at) {
            Some(secs) => {
                part(&clock::local_time(secs));
                part(&Self::ago(secs, now));
            }
            None => part(&self.at),
        }
        more.into_iter().for_each(part);
        when
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogsAnswer {
    pub name: String,
    pub file: String,
    pub path: String,
    pub lines: Vec<LogLine>,
    pub end: i64,
    pub older: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
    #[serde(skip_serializing_if = "NullDefault::is_false")]
    pub reset: bool,
}

impl LogsAnswer {
    pub fn parse(body: &str) -> Result<LogsAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogWhich {
    Last,
    After(i64),
    Before(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogsAsk {
    pub name: LogName,
    pub which: LogWhich,
}

impl LogsAsk {
    pub fn query(&self) -> String {
        let name = self.name.key();
        match self.which {
            LogWhich::Last => format!("name={name}"),
            LogWhich::After(end) => format!("name={name}&after={end}"),
            LogWhich::Before(n) => format!("name={name}&before={n}"),
        }
    }
}
