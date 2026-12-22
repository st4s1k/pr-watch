use crate::registry::Registry;
use crate::store::Db;
use prw_core::config::Settings;
use prw_core::process;
use prw_core::ticketboard::{RoundMe, RoundUpdated};
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub const LOOKS_AGAIN: &str = "PR Watch looks again at its next check";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Read,
    Base,
    Cards,
    Before,
    Push,
    Rebase,
    Fix,
    Reviews,
    Merge,
    After,
}

pub type Step = Arc<dyn Fn(&mut Round) + Send + Sync>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoWork {
    pub fix: bool,
    pub push: bool,
}

impl AutoWork {
    pub fn of(settings: &Settings) -> AutoWork {
        AutoWork {
            fix: settings.auto_fix(),
            push: settings.auto_push(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoBranch {
    pub merge: bool,
    pub rebase: bool,
}

impl AutoBranch {
    pub fn of(settings: &Settings) -> AutoBranch {
        AutoBranch {
            merge: settings.auto_merge(),
            rebase: settings.auto_rebase(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedRepo {
    pub repo: String,
    pub why: String,
    pub network: bool,
}

pub struct Round<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a mut Db,
    pub registry: &'a Registry,
    pub now: i64,
    pub settings: Settings,
    pub auto_work: AutoWork,
    pub auto_branch: AutoBranch,
    pub repos: &'a [Repo],
    pub failed: &'a [FailedRepo],
    pub cut_prs: &'a [PrKey],
    pub left_behind: Vec<String>,
    pub main_shas: &'a HashMap<String, CommitSha>,
    pub jira_me: Option<&'a RoundMe>,
    pub jira_updated: Option<&'a RoundUpdated>,
    pub pictures: &'a dyn Any,
    pub found: &'a mut dyn Any,
}

impl<'a> Round<'a> {
    pub fn no_shas() -> &'static HashMap<String, CommitSha> {
        static EMPTY: OnceLock<HashMap<String, CommitSha>> = OnceLock::new();
        EMPTY.get_or_init(HashMap::new)
    }

    pub fn run(&mut self, place: Place) {
        let steps: Vec<Step> = self.registry.steps(place).collect();
        for step in steps {
            if process::is_halted() {
                return;
            }
            Db::read_step_in(self, |round| round.conn, |round| step(round));
        }
    }

    pub fn offline(&self) -> bool {
        self.failed.iter().any(|one| one.network)
    }

    pub fn unread(&self) -> Vec<String> {
        self.failed.iter().map(|one| one.repo.clone()).collect()
    }

    pub fn read_well(&self) -> Vec<&'a Repo> {
        self.repos
            .iter()
            .filter(|repo| !self.failed.iter().any(|one| one.repo == repo.name.as_str()))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
