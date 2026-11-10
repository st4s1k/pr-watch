//! Who gh posts as, asked before a write that is done in your name (a merge, a force push): gh logged in as another
//! account would do it under that name. One check for every act; an act that must not go out calls `confirm`.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::time::Duration;

use crate::gh::{Failed, Gh};
use crate::settings::Repo;

const LIMIT: Duration = Duration::from_secs(30);

/// Why a write waits.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrong {
    /// gh answered: it posts as this login, not as you.
    Other(String),
    /// gh could not say who it posts as (no network, not logged in): nothing was refused, the next check asks again.
    Unknown(String),
}

impl Wrong {
    /// The one line that says it, naming the repo.
    pub fn line(&self, repo: &Repo) -> String {
        match self {
            Wrong::Other(login) => format!(
                "{}: gh is logged in as {login}, not as {}: nothing is written there",
                repo.name, repo.me
            ),
            Wrong::Unknown(why) => format!("{}: gh did not say who it posts as: {why}", repo.name),
        }
    }
}

/// Ok when gh posts as `repo.me` on the repo's host.
pub fn confirm(repo: &Repo) -> Result<(), Wrong> {
    let gh = Gh::find().map_err(Wrong::Unknown)?;
    let args = ["api", "user", "--jq", ".login"].map(String::from);
    let login = gh
        .call(&repo.host, &args, LIMIT)
        .map(|reply| reply.out.trim().to_string())
        .map_err(|failed| match failed {
            Failed::TimedOut => Wrong::Unknown("gh did not answer in time".into()),
            Failed::Said(why) => Wrong::Unknown(why),
        })?;
    if !login.is_empty() && login.eq_ignore_ascii_case(&repo.me) {
        Ok(())
    } else if login.is_empty() {
        Err(Wrong::Unknown("gh is not logged in".into()))
    } else {
        Err(Wrong::Other(login))
    }
}
