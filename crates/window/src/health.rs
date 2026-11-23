// Health on top of the Errors tab: the wire type of `GET /api/health` (PR Watch's own checks, one line each), what Check
// again says of what changed, and the state that reads it: a quiet read that redraws only when a check moved, and the
// press that asks `gh` again. The window runs no check and works out nothing of them: the checks that changed come from
// `prw`, in the answer of the run that Check again asked for.
use crate::prw::Prw;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How long a check that moved stays lit after Check again, in seconds.
const LIT_FOR: f64 = 4.0;

/// The `GET /api/health` answer. Its `checks` have no default: an answer without them is no answer.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Health {
    #[serde(default)]
    pub at: String,
    /// The time of `at` in local words ("14:41"), as `prw` says it.
    #[serde(default)]
    pub when: String,
    pub checks: Vec<Check>,
    /// The checks that moved since the run before it, which only a new run says: none when `prw` had nothing to compare
    /// with or the answer is the kept one, and an empty list when nothing moved.
    #[serde(default)]
    pub changed: Option<Vec<Moved>>,
}

impl Health {
    pub fn parse(body: &str) -> Result<Health, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// One line of Health: green, amber or red, what it checked, what it found, and the fix for one that is not green.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Check {
    pub id: String,
    pub level: String,
    pub name: String,
    pub text: String,
    pub fix: String,
}

impl Check {
    pub fn tone(&self) -> Tone {
        let levels = [
            ("green", Tone::Green),
            ("amber", Tone::Amber),
            ("red", Tone::Red),
        ];
        levels
            .into_iter()
            .find_map(|(level, tone)| (self.level == level).then_some(tone))
            .unwrap_or(Tone::Muted)
    }

    /// The word the level's dot says to a screen reader.
    pub fn word(&self) -> &str {
        let words = [("green", "OK"), ("amber", "Warning"), ("red", "Problem")];
        words
            .into_iter()
            .find_map(|(level, word)| (self.level == level).then_some(word))
            .unwrap_or(self.level.as_str())
    }

    /// The fix, only under a check that is not green.
    pub fn fix_shown(&self) -> Option<&str> {
        (self.level != "green" && !self.fix.is_empty()).then_some(self.fix.as_str())
    }
}

/// A check that moved since the run before it, as `prw` names it: its id (the line to light) and the name the line says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Moved {
    pub id: String,
    pub name: String,
}

/// The line beside Health's heading: what came of the last Check again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Said {
    #[default]
    Nothing,
    /// "Checked 14:41", then what moved: none when `prw` had nothing before to compare with.
    Checked {
        at: String,
        moved: Option<Vec<String>>,
    },
    Failed(String),
}

impl Said {
    /// The line for an answer made `at` (the time as `prw` words it), the checks `prw` says `moved` (None when it had
    /// nothing to compare with).
    pub fn of(at: &str, moved: Option<&[Moved]>) -> Said {
        let at = at.to_string();
        let moved = moved.map(|checks| checks.iter().map(|c| c.name.clone()).collect());
        Said::Checked { at, moved }
    }

    pub fn text(&self) -> String {
        match self {
            Said::Nothing => String::new(),
            Said::Checked { at, moved: None } => format!("Checked {at}"),
            Said::Checked { at, moved } => format!("Checked {at}{}", Self::moved_tail(moved)),
            Said::Failed(why) => format!("Check failed: {why}"),
        }
    }

    /// The part after "Checked 14:41", with its leading " · ": what changed, in amber on the screen.
    pub fn moved_tail(moved: &Option<Vec<String>>) -> String {
        match moved {
            None => String::new(),
            Some(names) if names.is_empty() => " · nothing changed".into(),
            Some(names) => format!(" · {} changed: {}", names.len(), names.join(", ")),
        }
    }
}

type Reading = Receiver<Result<Health, String>>;

/// What the window keeps of Health: the checks shown, the line beside the heading, the checks lit after a press, and the
/// two reads that may be in flight (the quiet one and Check again's).
#[derive(Default)]
pub struct HealthState {
    pub answer: Option<Health>,
    pub said: Said,
    /// Why the first read failed; it is told only while no check is shown.
    pub failed: Option<String>,
    lit: Vec<String>,
    lit_until: f64,
    loading: Option<Reading>,
    checking: Option<Reading>,
}

impl HealthState {
    /// Reads Health: the last result `prw` has (`fresh` false) or a new run that asks `gh` again (`fresh` true, Check
    /// again). One of each at a time: the same ask while it runs does nothing.
    pub fn read(&mut self, prw: &dyn Prw, fresh: bool) {
        if fresh {
            if self.checking.is_none() {
                self.checking = Some(prw.health(true));
            }
        } else if self.loading.is_none() {
            self.loading = Some(prw.health(false));
        }
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    pub fn is_reading(&self) -> bool {
        self.checking.is_some() || self.loading.is_some()
    }

    /// Whether the check `id` is lit at `now`: it moved at the last Check again, less than four seconds ago.
    pub fn is_lit(&self, id: &str, now: f64) -> bool {
        now < self.lit_until && self.lit.iter().any(|lit| lit == id)
    }

    /// How long until the lit checks go dark, when some are lit.
    pub fn next_wait(&self, now: f64) -> Option<f64> {
        (now < self.lit_until && !self.lit.is_empty()).then_some(self.lit_until - now)
    }

    /// Takes the answers that have come. True when the errors should be read again: Check again recorded something, or a
    /// quiet read found a check that moved.
    pub fn poll(&mut self, now: f64) -> bool {
        let loaded = Self::arrived(&mut self.loading).is_some_and(|result| self.loaded(result));
        let checked =
            Self::arrived(&mut self.checking).is_some_and(|result| self.checked(result, now));
        loaded || checked
    }

    /// The answer of a read, when it has come: the read is over.
    fn arrived(reading: &mut Option<Reading>) -> Option<Result<Health, String>> {
        let result = match reading.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Reading Health ended without an answer".into()),
        };
        *reading = None;
        Some(result)
    }

    /// A quiet read: the checks are drawn again only when one changed. True when they were.
    fn loaded(&mut self, result: Result<Health, String>) -> bool {
        match result {
            Ok(health) => {
                self.failed = None;
                let same = self
                    .answer
                    .as_ref()
                    .is_some_and(|shown| shown.checks == health.checks);
                if !same {
                    self.answer = Some(health);
                }
                !same
            }
            Err(why) => {
                if self.answer.is_none() {
                    self.failed = Some(why);
                }
                false
            }
        }
    }

    /// Check again's answer: the checks shown now, those `prw` says moved lit, and the line that says what changed; or the
    /// line that says it failed, with the checks kept. True when the errors should be read again.
    fn checked(&mut self, result: Result<Health, String>, now: f64) -> bool {
        match result {
            Ok(health) => {
                self.lit = health
                    .changed
                    .iter()
                    .flatten()
                    .map(|check| check.id.clone())
                    .collect();
                self.lit_until = now + LIT_FOR;
                self.said = Said::of(&health.when, health.changed.as_deref());
                self.failed = None;
                self.answer = Some(health);
                true
            }
            Err(why) => {
                self.said = Said::Failed(why);
                false
            }
        }
    }
}
