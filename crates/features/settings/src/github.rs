use prw_core::githost::GitHost;
use prw_core::githost::Unread;
use prw_core::reach::Reach;
use serde_json::{Map, Value};

use crate::githubchecks::GithubChecks;
use crate::Error;

pub const UNCHECKED: &str = "not checked, GitHub does not answer";
pub const SILENT: &str = "GitHub does not answer";

#[derive(Default)]
pub struct Asked {
    pub errors: Map<String, Value>,
    pub notes: Map<String, Value>,
}

fn asked<T>(account: Result<&dyn GitHost, &str>, ask: impl FnOnce(&GithubChecks) -> T) -> T {
    let found = account.map_err(|why| Unread {
        why: why.to_string(),
        reach: Reach::Turned,
    });
    ask(&GithubChecks::of(found.as_ref().copied()))
}

pub fn login_of(account: Result<&dyn GitHost, &str>, host: &str) -> Result<String, Error> {
    asked(account, |checks| checks.login_of(host))
}

pub fn token_login_of(
    account: Result<&dyn GitHost, &str>,
    host: &str,
) -> Result<Option<String>, Error> {
    asked(account, |checks| checks.token_login_of(host))
}

pub fn readable(account: Result<&dyn GitHost, &str>, host: &str, repo: &str) -> Option<String> {
    asked(account, |checks| checks.readable(host, repo))
}

pub fn checks(account: Result<&dyn GitHost, &str>, clean: &Value) -> Asked {
    asked(account, |checks| checks.checks(clean))
}
