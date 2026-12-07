use std::any::Any;
use std::sync::Arc;

use crate::reach::says_network;
use crate::store::Connection;
use crate::table::Registry;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoBranch {
    pub merge: bool,
    pub rebase: bool,
}

pub struct Round<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a mut Connection,
    pub registry: &'a Registry,
    pub now: i64,
    pub auto_work: AutoWork,
    pub auto_branch: AutoBranch,
    pub repos: &'a [Repo],
    pub failed: &'a [(String, String)],
    pub found: &'a mut dyn Any,
}

impl<'a> Round<'a> {
    pub fn run(&mut self, place: Place) {
        let steps: Vec<Step> = self.registry.steps(place).collect();
        for step in steps {
            step(self);
        }
    }

    pub fn offline(&self) -> bool {
        self.failed.iter().any(|(_, why)| says_network(why))
    }

    pub fn unread(&self) -> Vec<String> {
        self.failed.iter().map(|(repo, _)| repo.clone()).collect()
    }

    pub fn read_well(&self) -> Vec<&'a Repo> {
        self.repos
            .iter()
            .filter(|repo| {
                !self
                    .failed
                    .iter()
                    .any(|(name, _)| name == repo.name.as_str())
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
