use std::path::Path;
use std::time::Duration;

use prw_core::process::Failed;
use prw_core::programs::Programs;
use prw_push::local::Local;

use crate::rebase::Rebase;
use crate::rules::rebase::RebaseRule;
use crate::Error;

const CHECK_LIMIT: Duration = Duration::from_mins(30);
const TAIL: usize = 20;

pub(crate) const BASE_GONE: &str = "base-gone";

#[derive(Debug)]
pub struct Skip {
    pub why: &'static str,
    pub text: String,
    pub detail: String,
}

impl Skip {
    pub fn new(why: &'static str, text: String) -> Skip {
        Skip {
            why,
            text,
            detail: String::new(),
        }
    }

    pub(crate) fn base_gone(base: &str, default: &str) -> Skip {
        Skip::new(
            BASE_GONE,
            format!(
                "its base {base} is gone from GitHub, and no merged PR of yours into {default} had it: set another base on the PR's page"
            ),
        )
    }

    pub fn before(rebase: &Rebase) -> Result<Option<Skip>, Error> {
        let Rebase {
            rebases,
            repo,
            pr,
            folder,
            picture,
        } = *rebase;
        let head = picture.head_str();
        if let Some(text) = Local::problem(rebases.git, repo, folder, &picture.branch, [head, head])
        {
            return Ok(Some(Skip::new("local", text)));
        }
        let people = rebases.host.commits(repo, pr.number())?;
        let others = RebaseRule::foreign_authors(&people, repo.me.as_ref());
        Ok((!others.is_empty()).then(|| {
            let names: Vec<&str> = others.iter().take(3).map(String::as_str).collect();
            Skip::new(
                "foreign",
                format!("the branch has commits by {}", names.join(", ")),
            )
        }))
    }

    pub fn check(programs: &dyn Programs, command: &str, folder: &Path) -> Option<Skip> {
        if command.is_empty() {
            return None;
        }
        let (passed, output) = match programs.run_check(folder, command, CHECK_LIMIT) {
            Ok(ran) => ran,
            Err(Failed::TimedOut) => (
                false,
                format!("stopped after {} min", CHECK_LIMIT.as_secs() / 60),
            ),
            Err(Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why)) => {
                (false, why)
            }
        };
        if passed {
            return None;
        }
        Some(RebaseRule::check_tail(&output, command, TAIL))
    }
}

#[cfg(test)]
#[path = "tests/guards.rs"]
mod tests;
