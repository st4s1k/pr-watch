use crate::health::HealthState;
use crate::logs::LogName;
use crate::prw::Prw;
use crate::reading::Reading;
pub use prw_answers::errors::{Acknowledge, ErrorRow, ErrorsAnswer, Severity, Summary};
use prw_ui::theme::Tone;
use std::collections::HashSet;

pub trait SeverityUi {
    fn tone(self) -> Tone;
    fn pill(self) -> Tone;
}

impl SeverityUi for Severity {
    fn tone(self) -> Tone {
        match self {
            Severity::Critical | Severity::Error => Tone::Red,
            Severity::Warning => Tone::Amber,
            Severity::Info => Tone::Muted,
        }
    }

    fn pill(self) -> Tone {
        match self {
            Severity::Critical | Severity::Error => Tone::Red,
            Severity::Warning => Tone::Amber,
            Severity::Info => Tone::Muted,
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
    SignIn(String),
}

struct Pressing {
    rereads: bool,
    answer: std::sync::mpsc::Receiver<Result<String, String>>,
}

#[derive(Default)]
pub struct ErrorsState {
    pub filter: Filter,
    pub health: HealthState,
    pub resolved_open: bool,
    pub details: HashSet<String>,
    pub(crate) reading: Reading<ErrorsAnswer>,
    pressing: Option<Pressing>,
    was_shown: bool,
}

impl ErrorsState {
    pub fn answer(&self) -> Option<&ErrorsAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<ErrorsAnswer>) {
        self.reading.set_answer(answer);
    }

    pub fn open(&self) -> usize {
        self.answer().map_or(0, |answer| answer.summary.open)
    }

    pub fn worst(&self) -> Option<Severity> {
        self.answer().and_then(|answer| answer.summary.worst())
    }

    pub fn is_pressing(&self) -> bool {
        self.pressing.is_some()
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        self.reading.ask_as("Reading Errors", || prw.errors());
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
            ErrorsAsk::Acknowledge(which) if self.pressing.is_none() => {
                self.pressing = Some(Pressing {
                    rereads: true,
                    answer: prw.acknowledge_errors(which),
                });
            }
            ErrorsAsk::Reveal(reveal) if self.pressing.is_none() => {
                self.pressing = Some(Pressing {
                    rereads: false,
                    answer: prw.reveal(reveal),
                });
            }
            ErrorsAsk::Acknowledge(_) | ErrorsAsk::Reveal(_) | ErrorsAsk::SignIn(_) => {}
        }
    }

    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.health.next_wait(now)
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> Option<Result<String, String>> {
        if let Some(answer) = self.reading.poll_once() {
            self.filter.forget_gone_source(&answer.errors);
        }
        let pressed = self.poll_press(prw);
        if self.health.poll(now) {
            self.read(prw);
        }
        self.reading.retry_if_again(|| prw.errors());
        pressed
    }

    fn poll_press(&mut self, prw: &dyn Prw) -> Option<Result<String, String>> {
        let pressing = self.pressing.as_ref()?;
        let result = Reading::recv(&pressing.answer, "The press")?;
        let rereads = pressing.rereads;
        self.pressing = None;
        if rereads {
            self.read(prw);
        }
        Some(result)
    }

    pub fn poll_pane(
        &mut self,
        prw: &dyn Prw,
        now: f64,
        shown: bool,
    ) -> Option<Result<String, String>> {
        self.opened(prw, shown);
        self.poll(prw, now)
    }

    pub fn go(&mut self, ask: ErrorsAsk, prw: &dyn Prw) -> Option<String> {
        match ask {
            ErrorsAsk::SignIn(target) => Some(target),
            ask => {
                self.ask(prw, ask);
                None
            }
        }
    }
}
