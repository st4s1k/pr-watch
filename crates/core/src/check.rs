//! A step of the check: what a feature does at each check, before or after the cards are written. A feature hands its
//! steps to `Registry` in its `register`, each with its place. The check takes the places in its own order, and the
//! steps of one place run in the order their crates registered.
use std::any::Any;

use crate::reach::says_network;
use crate::settings::Repo;
use crate::statedir::StateDir;
use crate::store::Connection;
use crate::table::Registry;

/// Where in the check a step runs, in the order the check takes the places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The pictures are read and not yet written: a step may still change them.
    Read,
    /// Main's CI is read, the cards not yet written: what a card needs to know of its base.
    Base,
    /// The cards are written.
    Cards,
    /// Before the switches: what a message told in this check carries.
    Before,
    /// The five switches, each in its turn.
    Push,
    Rebase,
    Fix,
    Reviews,
    Merge,
    /// After the Jira read: the sweeps, and what is kept for the next check.
    After,
}

/// One step: what a feature does in the check it is handed.
pub type Step = fn(&mut Round);

/// The check a step runs in.
pub struct Round<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a mut Connection,
    pub registry: &'a Registry,
    pub now: i64,
    /// The global switches, as the check read them at its start.
    pub auto_fix: bool,
    pub auto_push: bool,
    pub auto_merge: bool,
    /// The repos this check watched.
    pub repos: &'a [Repo],
    /// The repos this check could not read, with why.
    pub failed: &'a [(String, String)],
    /// The pictures this check read, in the type of the crate that owns them: its `pictures::found` hands them to a
    /// step.
    pub found: &'a mut dyn Any,
}

impl<'a> Round<'a> {
    /// Runs the steps of `place`.
    pub fn run(&mut self, place: Place) {
        let registry = self.registry;
        for step in registry.steps(place) {
            step(self);
        }
    }

    /// True when this check could not reach GitHub.
    pub fn offline(&self) -> bool {
        self.failed.iter().any(|(_, why)| says_network(why))
    }

    /// The repos this check could not read.
    pub fn unread(&self) -> Vec<String> {
        self.failed.iter().map(|(repo, _)| repo.clone()).collect()
    }

    /// The repos this check read well.
    pub fn read_well(&self) -> Vec<&'a Repo> {
        self.repos
            .iter()
            .filter(|repo| !self.failed.iter().any(|(name, _)| *name == repo.name))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_of_a_place_run_in_the_order_they_registered_and_no_other_place_runs() {
        let mut registry = Registry::default();
        registry.add_step(Place::After, |round| round.now = round.now * 10 + 1);
        registry.add_step(Place::Before, |round| round.now = -1);
        registry.add_step(Place::After, |round| round.now = round.now * 10 + 2);
        let mut conn = Connection::open_in_memory().unwrap();
        let mut round = Round {
            state_dir: &StateDir::new("."),
            conn: &mut conn,
            registry: &registry,
            now: 0,
            auto_fix: true,
            auto_push: true,
            auto_merge: false,
            repos: &[],
            failed: &[],
            found: &mut (),
        };
        round.run(Place::After);
        assert_eq!(round.now, 12);
    }

    #[test]
    fn a_repo_this_check_could_not_read_is_not_read_well() {
        let repo = |name: &str| Repo {
            repo: format!("acme/{name}"),
            name: name.into(),
            host: "github.com".into(),
            me: "me".into(),
            folder: String::new(),
        };
        let mut conn = Connection::open_in_memory().unwrap();
        let round = Round {
            state_dir: &StateDir::new("."),
            conn: &mut conn,
            registry: &Registry::default(),
            now: 0,
            auto_fix: true,
            auto_push: true,
            auto_merge: false,
            repos: &[repo("orders"), repo("api")],
            failed: &[("orders".into(), "timed out".into())],
            found: &mut (),
        };
        let names: Vec<&str> = round
            .read_well()
            .iter()
            .map(|repo| repo.name.as_str())
            .collect();
        assert_eq!(names, ["api"]);
    }
}
