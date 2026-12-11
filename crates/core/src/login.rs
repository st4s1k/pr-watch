use crate::githost::GitHost;
use prw_types::gitlogin::GitLogin;
use prw_types::settings::Repo;

#[derive(Debug, PartialEq, Eq)]
pub enum Wrong {
    Other(GitLogin),
    Unknown(String),
}

impl Wrong {
    pub fn check(account: &dyn GitHost, repo: &Repo) -> Result<(), Wrong> {
        let login = account
            .login(repo.host_or_default())
            .map_err(|unread| Wrong::Unknown(unread.why))?;
        if repo
            .me
            .as_ref()
            .is_none_or(|me| login.eq_ignore_ascii_case(me))
        {
            Ok(())
        } else {
            Err(Wrong::Other(login))
        }
    }

    pub fn line(&self, repo: &Repo) -> String {
        match self {
            Wrong::Other(login) => format!(
                "{}: GitHub is signed in as {login}, not as {}: nothing is written there",
                repo.name,
                repo.me.as_ref().map_or("", GitLogin::as_str)
            ),
            Wrong::Unknown(why) => {
                format!("{}: GitHub did not say who it posts as: {why}", repo.name)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/login.rs"]
mod tests;
