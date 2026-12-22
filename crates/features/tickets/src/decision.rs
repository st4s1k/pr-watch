use prw_errors::Report;
pub use prw_store::decision::{Change, Move};
use prw_types::statedir::StateDir;

use crate::rules::owedword::OwedWord;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Plan,
    Build,
    Again,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Say(String),
    Log(String),
    TellOwed(OwedWord),
    RestartFix,
    BeginPlan,
    MirrorRound,
    WaitForSibling(String),
    StartSession {
        key: String,
        start: Start,
    },
    Recovered(String),
    Report {
        source: String,
        what: String,
        detail: String,
        hint: Option<String>,
    },
}

pub type Decision = prw_store::decision::Decision<Action>;

impl Action {
    pub fn report(&self, state_dir: &StateDir) {
        if let Action::Report {
            source,
            what,
            detail,
            hint,
        } = self
        {
            let mut error = Report::new(source, "error", what);
            error.detail = Some(detail.clone());
            error.fix_hint.clone_from(hint);
            error.send(state_dir);
        }
    }
}
