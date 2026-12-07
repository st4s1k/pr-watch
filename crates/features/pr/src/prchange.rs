use std::fmt::Write as _;

use prw_action::wire::Args;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_store::changed::Changed;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use serde_json::Value;

#[derive(Default)]
pub struct Reviewers {
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

impl Reviewers {
    pub fn of(args: &Args) -> Self {
        Self {
            add: Self::listed(args, "--add-reviewer"),
            remove: Self::listed(args, "--remove-reviewer"),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }

    fn listed(args: &Args, flag: &str) -> Vec<String> {
        args.all(flag)
            .into_iter()
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .filter(|login| !login.is_empty())
            .map(String::from)
            .collect()
    }
}

pub struct PrChange<'a> {
    pub repo: &'a Repo,
    pub pr: &'a PrKey,
    pub reads: &'a dyn PrReads,
    pub writes: &'a dyn PrWrites,
}

impl PrChange<'_> {
    pub fn apply(
        &self,
        base: Option<&str>,
        reviewers: &Reviewers,
    ) -> (Vec<Changed>, Result<(), Failure>) {
        let mut changes = Vec::new();
        if let Some(new) = base {
            match self.base(new) {
                Ok(change) => changes.extend(change),
                Err(why) => return (changes, Err(why)),
            }
        }
        let (change, outcome) = self.reviewers(reviewers);
        changes.extend(change);
        (changes, outcome)
    }

    pub fn base(&self, new: &str) -> Result<Option<Changed>, Failure> {
        let view = self.view("baseRefName")?;
        let old = view["baseRefName"].as_str().unwrap_or_default();
        if old == new {
            return Ok(None);
        }
        self.writes
            .set_base(self.repo, self.pr.number(), new)
            .landed()
            .map_err(|why| refused(why.to_string()))?;
        Ok(Some(Changed {
            text: format!("Base of {}: {old} → {new}", self.pr),
            undo: Some(format!("pr-edit {} --base {old}", self.pr)),
        }))
    }

    pub fn reviewers(&self, asked: &Reviewers) -> (Option<Changed>, Result<(), Failure>) {
        if asked.is_empty() {
            return (None, Ok(()));
        }
        let view = match self.view("reviewRequests") {
            Ok(view) => view,
            Err(why) => return (None, Err(why)),
        };
        let now: Vec<&str> = view["reviewRequests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["login"].as_str())
            .collect();
        let pick = |logins: &[String],
                    requested: bool|
         -> Result<Vec<prw_types::GitLogin>, Failure> {
            logins
                .iter()
                .filter(|login| now.iter().any(|one| one.eq_ignore_ascii_case(login)) == requested)
                .map(|login| login.parse::<prw_types::GitLogin>().map_err(Failure::from))
                .collect()
        };
        let (add, remove) = match (pick(&asked.add, false), pick(&asked.remove, true)) {
            (Ok(add), Ok(remove)) => (add, remove),
            (Err(why), _) | (_, Err(why)) => return (None, Err(why)),
        };
        let (repo, number) = (self.repo, self.pr.number());
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut outcome = Ok(());
        if !add.is_empty() {
            match self.writes.request_reviewers(repo, number, &add).landed() {
                Ok(_) => added = add,
                Err(why) => outcome = Err(refused(why.to_string())),
            }
        }
        if outcome.is_ok() && !remove.is_empty() {
            match self.writes.remove_reviewers(repo, number, &remove).landed() {
                Ok(_) => removed = remove,
                Err(why) => outcome = Err(refused(why.to_string())),
            }
        }
        (self.changed(&added, &removed), outcome)
    }

    fn changed(
        &self,
        added: &[prw_types::GitLogin],
        removed: &[prw_types::GitLogin],
    ) -> Option<Changed> {
        if added.is_empty() && removed.is_empty() {
            return None;
        }
        let said: Vec<String> = added
            .iter()
            .map(|login| format!("+ {login}"))
            .chain(removed.iter().map(|login| format!("− {login}")))
            .collect();
        let mut undo = format!("pr-edit {}", self.pr);
        for (flag, logins) in [("--add-reviewer", removed), ("--remove-reviewer", added)] {
            if !logins.is_empty() {
                let joined: Vec<&str> = logins.iter().map(prw_types::GitLogin::as_str).collect();
                let _ = write!(undo, " {flag} {}", joined.join(","));
            }
        }
        Some(Changed {
            text: format!("Reviewers of {}: {}", self.pr, said.join(", ")),
            undo: Some(undo),
        })
    }

    fn view(&self, fields: &str) -> Result<Value, Failure> {
        self.reads
            .view(self.repo, self.pr.number(), fields)
            .map_err(|why| refused(format!("no answer about {}: {why}", self.pr)))
    }
}
