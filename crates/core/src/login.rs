//! Who gh posts as, asked before a write that is done in your name (a merge, a force push): gh logged in as another
//! account would do it under that name. One check for every act; an act that must not go out calls `Wrong::check`.

use crate::github::Github;
use crate::settings::Repo;

/// Why a write waits.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrong {
    /// gh answered: it posts as this login, not as you.
    Other(String),
    /// gh could not say who it posts as (no network, not logged in): nothing was refused, the next check asks again.
    Unknown(String),
}

impl Wrong {
    /// Ok when gh posts as `repo.me` on the repo's host.
    pub fn check(repo: &Repo) -> Result<(), Wrong> {
        let github = Github::find().map_err(|why| Wrong::Unknown(why.to_string()))?;
        let login = github
            .login(&repo.host)
            .map_err(|unread| Wrong::Unknown(unread.why))?;
        if !login.is_empty() && login.eq_ignore_ascii_case(&repo.me) {
            Ok(())
        } else if login.is_empty() {
            Err(Wrong::Unknown("gh is not logged in".into()))
        } else {
            Err(Wrong::Other(login))
        }
    }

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
