use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use prw_core::tokens::TokenPlace;
use prw_types::computer::Computer;
use serde::{Deserialize, Serialize};

pub(crate) const SERVICE_JIRA: &str = "pr-watch-jira";
pub(crate) const ACCOUNT_JIRA: &str = "jira";

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JiraLoginData {
    pub email: String,
    pub token: String,
}

impl fmt::Debug for JiraLoginData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JiraLoginData")
            .field("email", &self.email)
            .field("token", &"<redacted>")
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptJira {
    pub login: JiraLoginData,
    pub place: TokenPlace,
}

pub(crate) fn old_credentials_file() -> Option<PathBuf> {
    Computer::user_dir().map(|home| home.join(".config").join("jira").join("credentials"))
}

pub(crate) fn parse_old_credentials(path: &Path) -> Option<JiraLoginData> {
    let text = fs::read_to_string(path).ok()?;
    let value = |name: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| key.trim() == name)
            .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
            .filter(|value| !value.is_empty())
    };
    Some(JiraLoginData {
        email: value("JIRA_EMAIL")?,
        token: value("JIRA_TOKEN")?,
    })
}

pub(crate) fn remove_old_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(why) => Err(why),
    }
}
