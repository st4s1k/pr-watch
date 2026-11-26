use crate::health::HealthState;
use crate::logs::LogName;
use crate::prw::Prw;
use prw_ui::theme::{board::Tone as BoardTone, Tone};
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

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

    pub fn tone(self) -> Tone {
        match self {
            Severity::Critical | Severity::Error => Tone::Red,
            Severity::Warning => Tone::Amber,
            Severity::Info => Tone::Muted,
        }
    }

    pub fn pill(self) -> BoardTone {
        match self {
            Severity::Critical | Severity::Error => BoardTone::Bad,
            Severity::Warning => BoardTone::Warn,
            Severity::Info => BoardTone::Plain,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ErrorsAnswer {
    pub summary: Summary,
    pub errors: Vec<ErrorRow>,
    pub path: String,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Summary {
    pub open: usize,
    pub worst: Option<String>,
}

impl Summary {
    pub fn worst(&self) -> Option<Severity> {
        self.worst.as_deref().map(Severity::of)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ErrorRow {
    pub id: String,
    pub source: String,
    pub severity: String,
    pub message: String,
    pub fix_hint: Option<String>,
    pub link: Option<String>,
    pub acknowledged: bool,
    pub resolved: bool,
    pub times: String,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acknowledge {
    All,
    These(Vec<String>),
}

impl Acknowledge {
    pub fn body(&self) -> serde_json::Value {
        match self {
            Acknowledge::All => serde_json::json!({"all": true}),
            Acknowledge::These(ids) => serde_json::json!({"ids": ids}),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub severity: Option<Severity>,
    pub source: Option<String>,
}

impl Filter {
    pub fn is_set(&self) -> bool {
        self.severity.is_some() || self.source.is_some()
    }

    fn matches(&self, row: &ErrorRow) -> bool {
        self.severity
            .is_none_or(|severity| row.severity == severity.key())
            && self
                .source
                .as_ref()
                .is_none_or(|source| row.source == *source)
    }

    pub fn shown<'a>(&self, rows: &'a [ErrorRow]) -> (Vec<&'a ErrorRow>, Vec<&'a ErrorRow>) {
        rows.iter()
            .filter(|row| self.matches(row))
            .partition(|row| !row.resolved)
    }

    pub fn has_open(&self, rows: &[ErrorRow]) -> bool {
        rows.iter().any(|row| !row.resolved && self.matches(row))
    }

    pub fn acknowledge(&self, rows: &[ErrorRow]) -> Acknowledge {
        if !self.is_set() {
            return Acknowledge::All;
        }
        let (open, _) = self.shown(rows);
        Acknowledge::These(open.iter().map(|row| row.id.clone()).collect())
    }

    pub fn forget_gone_source(&mut self, rows: &[ErrorRow]) {
        if let Some(source) = &self.source {
            if !rows.iter().any(|row| row.source == *source) {
                self.source = None;
            }
        }
    }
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

    pub fn body(self) -> serde_json::Value {
        match self {
            Reveal::Log(name) => serde_json::json!({"action": self.word(), "name": name.key()}),
            Reveal::Logs | Reveal::SupportBundle => serde_json::json!({"action": self.word()}),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorsAsk {
    Acknowledge(Acknowledge),
    CheckAgain,
    Reveal(Reveal),
    Copied,
}

type Reading = Receiver<Result<ErrorsAnswer, String>>;

struct Pressing {
    rereads: bool,
    answer: Receiver<Result<String, String>>,
}

#[derive(Default)]
pub struct ErrorsState {
    pub answer: Option<ErrorsAnswer>,
    pub failed: Option<String>,
    pub filter: Filter,
    pub health: HealthState,
    pub resolved_open: bool,
    pub details: HashSet<String>,
    reading: Option<Reading>,
    again: bool,
    pressing: Option<Pressing>,
    was_shown: bool,
}

impl ErrorsState {
    pub fn open(&self) -> usize {
        self.answer.as_ref().map_or(0, |answer| answer.summary.open)
    }

    pub fn worst(&self) -> Option<Severity> {
        self.answer
            .as_ref()
            .and_then(|answer| answer.summary.worst())
    }

    pub fn is_pressing(&self) -> bool {
        self.pressing.is_some()
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.errors());
        }
    }

    pub fn read_round(&mut self, prw: &dyn Prw, shown: bool) {
        self.read(prw);
        if shown {
            self.health.read(prw, false);
        }
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.read_round(prw, true);
        }
        self.was_shown = shown;
    }

    pub fn ask(&mut self, prw: &dyn Prw, ask: ErrorsAsk) {
        match ask {
            ErrorsAsk::CheckAgain => self.health.read(prw, true),
            ErrorsAsk::Copied => {}
            ErrorsAsk::Acknowledge(which) if self.pressing.is_none() => {
                let answer = prw.acknowledge_errors(which);
                self.pressing = Some(Pressing {
                    rereads: true,
                    answer,
                });
            }
            ErrorsAsk::Reveal(reveal) if self.pressing.is_none() => {
                let answer = prw.reveal(reveal);
                self.pressing = Some(Pressing {
                    rereads: false,
                    answer,
                });
            }
            ErrorsAsk::Acknowledge(_) | ErrorsAsk::Reveal(_) => {}
        }
    }

    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.health.next_wait(now)
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> Option<String> {
        self.poll_read();
        let words = self.poll_press(prw);
        if self.health.poll(now) {
            self.read(prw);
        }
        if self.again && self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.errors());
        }
        words
    }

    fn poll_read(&mut self) {
        let Some(receiver) = &self.reading else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Reading Errors ended without an answer".into()),
        };
        self.reading = None;
        match result {
            Ok(answer) => {
                self.failed = None;
                self.filter.forget_gone_source(&answer.errors);
                self.answer = Some(answer);
            }
            Err(why) => self.failed = Some(why),
        }
    }

    fn poll_press(&mut self, prw: &dyn Prw) -> Option<String> {
        let pressing = self.pressing.as_ref()?;
        let result = match pressing.answer.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("The press ended without an answer".into()),
        };
        let rereads = pressing.rereads;
        self.pressing = None;
        if rereads {
            self.read(prw);
        }
        let words = result.unwrap_or_else(|why| why);
        (!words.is_empty()).then_some(words)
    }
}
