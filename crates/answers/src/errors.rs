use crate::logs::LogName;
use crate::wire::NullDefault;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Critical,
    Error,
    Warning,
    Info,
}

impl Severity {
    pub const ALL: [Severity; 4] = [
        Severity::Critical,
        Severity::Error,
        Severity::Warning,
        Severity::Info,
    ];

    pub fn of(text: &str) -> Severity {
        Self::ALL
            .into_iter()
            .find(|severity| severity.key() == text)
            .unwrap_or(Severity::Error)
    }

    pub fn key(self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Severity::Critical => "Critical",
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Info => "Info",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Summary {
    #[serde(deserialize_with = "NullDefault::read")]
    pub open: usize,
    pub worst: Option<String>,
}

impl Summary {
    pub fn worst(&self) -> Option<Severity> {
        self.worst.as_deref().map(Severity::of)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ErrorRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub resolved: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub times: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub source: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub severity: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    pub detail: Option<String>,
    pub fix_hint: Option<String>,
    pub link: Option<String>,
    pub repo: Option<String>,
    pub pr: Option<i64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub reporter: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub first_seen: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub last_seen: String,
    pub recovered_at: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub acknowledged: bool,
    pub acknowledged_at: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub back: bool,
    pub notice: Option<String>,
    pub notice_at: Option<String>,
    pub failing_since: Option<String>,
    pub version: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

impl ErrorRow {
    pub fn severity(&self) -> Severity {
        Severity::of(&self.severity)
    }

    pub fn link_words(&self) -> Option<&str> {
        let link = self.link.as_deref().filter(|link| !link.is_empty())?;
        let bare = link
            .strip_prefix("https://")
            .or_else(|| link.strip_prefix("http://"))
            .unwrap_or(link);
        Some(bare.strip_suffix('/').unwrap_or(bare))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErrorsAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: Summary,
    #[serde(deserialize_with = "NullDefault::read")]
    pub errors: Vec<ErrorRow>,
}

impl ErrorsAnswer {
    pub fn parse(body: &str) -> Result<ErrorsAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn sources(&self) -> Vec<&str> {
        let mut sources: Vec<&str> = self.errors.iter().map(|row| row.source.as_str()).collect();
        sources.sort_unstable();
        sources.dedup();
        sources
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErrorsPanel {
    pub ok: bool,
    pub message: Option<String>,
    #[serde(flatten)]
    pub answer: ErrorsAnswer,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acknowledge {
    All,
    These(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    Logs,
    SupportBundle,
    Log(LogName),
}

impl Reveal {
    pub fn word(self) -> &'static str {
        match self {
            Reveal::Logs => "reveal-logs",
            Reveal::SupportBundle => "support-bundle",
            Reveal::Log(_) => "reveal-log",
        }
    }
}
