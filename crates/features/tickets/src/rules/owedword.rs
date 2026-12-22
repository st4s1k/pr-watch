use prw_types::failure::Failure;

use crate::heard::Heard;
use crate::step::Step;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwedWord {
    Finish,
    YoursAgain,
    PlanAgain,
}

impl OwedWord {
    pub const ALL: [OwedWord; 3] = [OwedWord::Finish, OwedWord::YoursAgain, OwedWord::PlanAgain];

    pub fn note(self) -> &'static str {
        match self {
            OwedWord::Finish => "owes-finish",
            OwedWord::YoursAgain => "owes-yours-again",
            OwedWord::PlanAgain => "owes-plan-again",
        }
    }

    pub fn owed_at(self) -> Step {
        match self {
            OwedWord::Finish => Step::Finishing,
            OwedWord::YoursAgain => Step::Pr,
            OwedWord::PlanAgain => Step::Plan,
        }
    }

    pub fn only_while_yours(self) -> bool {
        match self {
            OwedWord::Finish => false,
            OwedWord::YoursAgain | OwedWord::PlanAgain => true,
        }
    }

    fn about(self) -> &'static str {
        match self {
            OwedWord::Finish => "finishing",
            OwedWord::YoursAgain | OwedWord::PlanAgain => "yours again",
        }
    }

    fn to_say(self) -> &'static str {
        match self {
            OwedWord::Finish => "finish",
            OwedWord::YoursAgain | OwedWord::PlanAgain => "go on",
        }
    }

    pub fn on_unread_step(self, key: &str, why: &Failure) -> OwedOutcome {
        OwedOutcome::Keep(format!(
            "{key}: the word to {} waits: its step could not be read: {why}",
            self.to_say()
        ))
    }

    pub fn on_heard(self, key: &str, heard: &Heard) -> OwedOutcome {
        let about = self.about();
        match heard {
            Heard::Typed(id) => OwedOutcome::Clear(format!("{key}: {about}: session {id} told")),
            Heard::Waits(id, wait) => {
                OwedOutcome::Keep(format!("{key}: {about}: session {id} {wait}, told after"))
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OwedOutcome {
    Clear(String),
    Keep(String),
    NotTold(String),
}

impl OwedOutcome {
    pub fn not_told(key: &str, why: &str) -> Self {
        Self::NotTold(format!("{key}: the session was not told: {why}"))
    }

    pub fn told(&self) -> bool {
        matches!(self, Self::Clear(_))
    }

    pub fn line(self) -> String {
        match self {
            Self::Clear(line) | Self::Keep(line) | Self::NotTold(line) => line,
        }
    }
}

#[cfg(test)]
#[path = "tests/owedword.rs"]
mod tests;
