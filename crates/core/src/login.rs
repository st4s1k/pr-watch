use crate::account::Account;
use crate::settings::Repo;

#[derive(Debug, PartialEq, Eq)]
pub enum Wrong {
    Other(String),
    Unknown(String),
}

impl Wrong {
    pub fn check(account: &dyn Account, repo: &Repo) -> Result<(), Wrong> {
        let login = account
            .login(repo.host_or_default())
            .map_err(|unread| Wrong::Unknown(unread.why))?;
        if login.is_empty() {
            Err(Wrong::Unknown("gh is not logged in".into()))
        } else if repo.me.is_empty() || login.eq_ignore_ascii_case(&repo.me) {
            Ok(())
        } else {
            Err(Wrong::Other(login))
        }
    }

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

#[cfg(test)]
#[path = "tests/login.rs"]
mod tests;
