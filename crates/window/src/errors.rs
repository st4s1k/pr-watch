// The Errors tab's data: the wire types of `GET /api/errors` (every error `prw` kept, newest first, and the count the
// badges show), the filter and what Acknowledge sends, and the state that reads the list, keeps the press in flight and
// holds Health. The window works out nothing of the errors: which is open, its times line and its count are what `prw`
// gave.
use crate::health::HealthState;
use crate::logs::LogName;
use crate::prw::Prw;
use prw_ui::theme::{board::Tone as BoardTone, Tone};
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How bad an error is. An unknown word reads as an error, as the page does.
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

    /// The word `prw` keeps it under.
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

    /// The tone of its badge: red for an error, amber for a warning.
    pub fn tone(self) -> Tone {
        match self {
            Severity::Critical | Severity::Error => Tone::Red,
            Severity::Warning => Tone::Amber,
            Severity::Info => Tone::Muted,
        }
    }

    /// The tone of its pill on a row.
    pub fn pill(self) -> BoardTone {
        match self {
            Severity::Critical | Severity::Error => BoardTone::Bad,
            Severity::Warning => BoardTone::Warn,
            Severity::Info => BoardTone::Plain,
        }
    }
}

/// The whole `GET /api/errors` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ErrorsAnswer {
    pub summary: Summary,
    pub errors: Vec<ErrorRow>,
    /// Where `prw` keeps them.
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

/// How many errors are open, and the worst of them: what the badges say.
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

/// One error: where it came from, what it says, whether it is resolved, how often and when (as `prw` words it), and what
/// it was text for Copy details.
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
    /// Needs nothing from you: acknowledged, or works again. `prw` says, as it counts the open ones for the badges.
    pub resolved: bool,
    /// "once · 14:41", or "3 times · first Fri 08:30 · last 14:41", then when it works again and was acknowledged.
    pub times: String,
    pub text: String,
}

impl ErrorRow {
    pub fn severity(&self) -> Severity {
        Severity::of(&self.severity)
    }

    /// Its link as the page shows it: without `https://` and a closing `/`.
    pub fn link_words(&self) -> Option<&str> {
        let link = self.link.as_deref().filter(|link| !link.is_empty())?;
        let bare = link
            .strip_prefix("https://")
            .or_else(|| link.strip_prefix("http://"))
            .unwrap_or(link);
        Some(bare.strip_suffix('/').unwrap_or(bare))
    }
}

/// Which errors an Acknowledge press means: every open one, or these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acknowledge {
    All,
    These(Vec<String>),
}

impl Acknowledge {
    /// What `POST /api/errors/acknowledge` is sent.
    pub fn body(&self) -> serde_json::Value {
        match self {
            Acknowledge::All => serde_json::json!({"all": true}),
            Acknowledge::These(ids) => serde_json::json!({"ids": ids}),
        }
    }
}

/// The Severity and Source filters of the list. None is "All".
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

    /// The rows the filter lets through: the open ones first, then the resolved ones, each in the order `prw` gave.
    pub fn shown<'a>(&self, rows: &'a [ErrorRow]) -> (Vec<&'a ErrorRow>, Vec<&'a ErrorRow>) {
        rows.iter()
            .filter(|row| self.matches(row))
            .partition(|row| !row.resolved)
    }

    pub fn has_open(&self, rows: &[ErrorRow]) -> bool {
        rows.iter().any(|row| !row.resolved && self.matches(row))
    }

    /// What Acknowledge sends: every open error when nothing is filtered, else only the open ones shown. Never the rows a
    /// filter hides.
    pub fn acknowledge(&self, rows: &[ErrorRow]) -> Acknowledge {
        if !self.is_set() {
            return Acknowledge::All;
        }
        let (open, _) = self.shown(rows);
        Acknowledge::These(open.iter().map(|row| row.id.clone()).collect())
    }

    /// A picked source that no row has any more goes back to All.
    pub fn forget_gone_source(&mut self, rows: &[ErrorRow]) {
        if let Some(source) = &self.source {
            if !rows.iter().any(|row| row.source == *source) {
                self.source = None;
            }
        }
    }
}

/// The Logs folder, the Support bundle and one log's file: a press `prw` does on this computer, by the word the page
/// sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    Logs,
    SupportBundle,
    /// One log's file, shown where it lives.
    Log(LogName),
}

impl Reveal {
    /// The word of `POST /api/action`; a test in `prw` holds it to `ButtonWord`.
    pub fn word(self) -> &'static str {
        match self {
            Reveal::Logs => "reveal-logs",
            Reveal::SupportBundle => "support-bundle",
            Reveal::Log(_) => "reveal-log",
        }
    }

    /// What `POST /api/action` is sent: the word, and the log's name for one log's file.
    pub fn body(self) -> serde_json::Value {
        match self {
            Reveal::Log(name) => serde_json::json!({"action": self.word(), "name": name.key()}),
            Reveal::Logs | Reveal::SupportBundle => serde_json::json!({"action": self.word()}),
        }
    }
}

/// What the Errors tab asks of the window in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorsAsk {
    Acknowledge(Acknowledge),
    CheckAgain,
    Reveal(Reveal),
    /// The details of one row were copied to the clipboard.
    Copied,
}

type Reading = Receiver<Result<ErrorsAnswer, String>>;

/// A press in flight. An acknowledged error changes the list, so it is read again after.
struct Pressing {
    rereads: bool,
    answer: Receiver<Result<String, String>>,
}

/// What the window keeps of Errors: the last answer and why a read failed, the filter, which folds you opened, Health,
/// and the one read and the one press in flight. Nothing here is saved.
#[derive(Default)]
pub struct ErrorsState {
    pub answer: Option<ErrorsAnswer>,
    pub failed: Option<String>,
    pub filter: Filter,
    pub health: HealthState,
    /// The "Resolved (N)" fold.
    pub resolved_open: bool,
    /// The rows whose Details are open, by id.
    pub details: HashSet<String>,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in, so it sees what was pressed meanwhile.
    again: bool,
    pressing: Option<Pressing>,
    was_shown: bool,
}

impl ErrorsState {
    /// How many errors are open: the badges' count.
    pub fn open(&self) -> usize {
        self.answer.as_ref().map_or(0, |answer| answer.summary.open)
    }

    /// The worst open error: the badges' tone.
    pub fn worst(&self) -> Option<Severity> {
        self.answer
            .as_ref()
            .and_then(|answer| answer.summary.worst())
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || self.pressing.is_some() || self.health.is_reading()
    }

    /// Whether a press of Acknowledge, Logs folder or Support bundle is waiting for `prw`: the tab turns those buttons
    /// off until it answers.
    pub fn is_pressing(&self) -> bool {
        self.pressing.is_some()
    }

    /// Reads `/api/errors`. Asked while one runs, it reads again when that one is in.
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.errors());
        }
    }

    /// The round that reads My PRs reads the errors with it, as the badges count them, and Health only while the tab shows.
    pub fn read_round(&mut self, prw: &dyn Prw, shown: bool) {
        self.read(prw);
        if shown {
            self.health.read(prw, false);
        }
    }

    /// Reads the errors and Health once as the tab opens (`shown` is whether it is in the window).
    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.read_round(prw, true);
        }
        self.was_shown = shown;
    }

    /// Does what the tab asked. One press at a time: the tab turns its buttons off while one runs (`is_pressing`), so a
    /// press that still arrives then does nothing.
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

    /// The seconds until something shown changes by itself: the lit checks going dark.
    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.health.next_wait(now)
    }

    /// Takes the answers that have come. The words of a press, for the status bar, when one finished.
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

    /// A press that finished: its words (or why `prw` refused), and an acknowledged error reads the list again.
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
