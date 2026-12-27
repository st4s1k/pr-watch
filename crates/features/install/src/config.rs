use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_types::statedir::StateDir;

use prw_settings::file::ConfigFile;
use prw_settings::githubchecks::GithubChecks;
use prw_settings::validate;
use serde_json::json;

use crate::Error;

pub(crate) struct Config<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Config<'a> {
    pub(crate) fn new(state_dir: &'a StateDir) -> Config<'a> {
        Config { state_dir }
    }

    pub(crate) fn first(
        &self,
        host: &str,
        repos: &[&str],
        git: Option<&dyn Git>,
        account: Result<&dyn GitHost, &str>,
    ) -> Result<String, Error> {
        let me = GithubChecks::of(account)
            .login_of(host)
            .map_err(|why| Error::NotSignedIn {
                host: host.into(),
                why: why.to_string(),
            })?;
        let repo_rows: Vec<_> = repos
            .iter()
            .map(|repo| {
                if host == "github.com" {
                    json!({"repo": repo})
                } else {
                    json!({"repo": repo, "host": host})
                }
            })
            .collect();
        let before = ConfigFile::of(self.state_dir).read_raw().ok().flatten();
        let raw = if before.is_none() {
            json!({
                "repos": repo_rows,
                "auto_fix": {"on": false},
                "auto_push": {"on": false},
                "post_every_reply": {"on": false},
                "solve_conflicts": {"on": false},
                "ask_again": {"on": false},
                "tickets": {"ask_reviewers": false},
            })
        } else {
            json!({
                "repos": repo_rows,
            })
        };
        let (errors, clean) = validate(&raw, git, Some(account));
        if let Some((field, why)) = errors.iter().next() {
            return Err(Error::BadConfig {
                field: field.clone(),
                why: why.as_str().unwrap_or("not valid").into(),
            });
        }
        ConfigFile::of(self.state_dir).save_merged(before.as_ref(), &clean, true, "prw install")?;
        Ok(format!(
            "config: {} (signed in as {me} on {host}, {} repos)",
            self.state_dir.config().display(),
            repos.len()
        ))
    }
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;
