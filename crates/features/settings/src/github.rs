use prw_core::account::Account;
use prw_core::github::{Github, Unread};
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

fn asked<T>(ask: impl FnOnce(&GithubChecks) -> T) -> T {
    let found = Github::find().map_err(|why| Unread {
        why: why.to_string(),
        reach: Reach::Turned,
    });
    ask(&GithubChecks::of(
        found.as_ref().map(|github| github as &dyn Account),
    ))
}

pub fn login_of(host: &str) -> Result<String, Error> {
    asked(|checks| checks.login_of(host))
}

pub fn readable(host: &str, repo: &str) -> Option<String> {
    asked(|checks| checks.readable(host, repo))
}

pub fn checks(clean: &Value) -> Asked {
    asked(|checks| checks.checks(clean))
}
