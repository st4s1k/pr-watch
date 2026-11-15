//! The first config.json: what `prw install` writes when there is none, through Settings' own checks: your GitHub
//! host and login (gh's), the repos you name, every other key at its default.
use prw_core::statedir::StateDir;

use prw_settings::file::ConfigFile;
use prw_settings::{github, validate};
use serde_json::json;

use crate::Error;

/// The first config.json of one state folder.
pub(crate) struct Config<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Config<'a> {
    pub(crate) fn new(state_dir: &'a StateDir) -> Config<'a> {
        Config { state_dir }
    }

    /// Write config.json for `host` and `repos`, as gh's login there; Err says what to fix.
    pub(crate) fn first(&self, host: &str, repos: &[&str]) -> Result<String, Error> {
        let me = github::login_of(host).map_err(|why| Error::NotSignedIn {
            host: host.into(),
            why: why.to_string(),
        })?;
        let raw = json!({
            "github_host": host,
            "me": me,
            "repos": repos.iter().map(|repo| json!({"repo": repo})).collect::<Vec<_>>(),
        });
        let (errors, clean) = validate(&raw, true);
        if let Some((field, why)) = errors.iter().next() {
            return Err(Error::BadConfig {
                field: field.to_string(),
                why: why.as_str().unwrap_or("not valid").into(),
            });
        }
        ConfigFile::of(self.state_dir).save(&clean, true, "prw install")?;
        Ok(format!(
            "config: {} (signed in as {me} on {host}, {} repos)",
            self.state_dir.config().display(),
            repos.len()
        ))
    }
}
