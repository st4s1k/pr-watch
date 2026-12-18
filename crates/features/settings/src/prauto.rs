use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::level::{Level, RuleKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoFrom {
    Rule(RuleKind),
    You,
}

impl Default for AutoFrom {
    fn default() -> Self {
        AutoFrom::Rule(RuleKind::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrAuto {
    pub on: bool,
    pub from: AutoFrom,
}

impl PrAuto {
    pub const SWITCH: &'static str = keep::AUTO_REVIEW;

    pub fn of(
        conn: &store::Db,
        state_dir: &StateDir,
        key: &str,
        author: &str,
        mine: bool,
    ) -> PrAuto {
        if let Ok(Some(on)) = keep::Keep::on(conn).switch(key, Self::SWITCH) {
            return PrAuto {
                on,
                from: AutoFrom::You,
            };
        }
        let repo = prw_types::prkey::PrKey::repo_of(key).unwrap_or(key);
        let (on, kind) = if mine {
            Level::private_source(state_dir, repo)
        } else {
            Level::auto_source(state_dir, repo, author)
        };
        PrAuto {
            on,
            from: AutoFrom::Rule(kind),
        }
    }

    pub fn switched_off(conn: &store::Db, key: &str) -> bool {
        matches!(
            keep::Keep::on(conn).switch(key, Self::SWITCH),
            Ok(Some(false))
        )
    }

    pub fn words(self) -> &'static str {
        match self.from {
            AutoFrom::Rule(RuleKind::Repo) => "From the repo rule",
            AutoFrom::Rule(RuleKind::Team) => "From the team rule",
            AutoFrom::Rule(RuleKind::Author) => "From the author rule",
            AutoFrom::Rule(RuleKind::Everyone) => "From the Everyone rule",
            AutoFrom::You => "Set by you",
        }
    }

    pub fn json(self) -> Value {
        json!({"on": self.on, "words": self.words()})
    }
}

#[cfg(test)]
#[path = "tests/prauto.rs"]
mod tests;
