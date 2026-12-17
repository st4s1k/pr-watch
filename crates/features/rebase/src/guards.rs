use std::path::Path;
use std::time::Duration;

use prw_core::process::Failed;
use prw_core::programs::Programs;
use prw_push::local::Local;

use crate::rebase::Rebase;
use crate::Error;

const CHECK_LIMIT: Duration = Duration::from_mins(30);
const TAIL: usize = 20;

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
        let people = rebases.reads.commits(repo, pr.number())?;
        let others = foreign(&people, repo.me.as_ref());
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
        let lines: Vec<&str> = output.trim().lines().collect();
        let tail = lines[lines.len().saturating_sub(TAIL)..].join("\n");
        let mut skip = Skip::new("check", format!("the check failed ({command})"));
        skip.detail = tail;
        Some(skip)
    }
}

fn foreign(
    people: &[prw_core::githost::CommitAuthor],
    me: Option<&prw_types::GitLogin>,
) -> Vec<String> {
    let mine: Vec<&str> = people
        .iter()
        .filter(|one| {
            one.login
                .as_ref()
                .is_some_and(|login| me.is_some_and(|me| login.eq_ignore_ascii_case(me)))
                && !one.email.is_empty()
        })
        .map(|one| one.email.as_str())
        .collect();
    let mut others: Vec<String> = people
        .iter()
        .filter(|one| match &one.login {
            None => {
                !mine.is_empty() && !one.email.is_empty() && !mine.contains(&one.email.as_str())
            }
            Some(login) => me.is_none_or(|me| !login.eq_ignore_ascii_case(me)),
        })
        .map(|one| {
            one.login
                .as_ref()
                .map_or_else(|| one.email.clone(), ToString::to_string)
        })
        .collect();
    others.sort();
    others.dedup();
    others
}

#[cfg(test)]
#[path = "tests/guards.rs"]
mod tests;
