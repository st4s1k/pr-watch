use std::path::Path;
use std::process::Command;
use std::time::Duration;

use prw_core::github::Github;
use prw_core::process::{self, Failed};
use prw_core::prreads::PrReads;
use prw_push::local::Local;

use crate::rebase::Rebase;
use crate::Error;

const CHECK_LIMIT: Duration = Duration::from_secs(1800);
const TAIL: usize = 20;
const EXIT: &str = "prw-exit:";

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
            git,
            repo,
            pr,
            folder,
            picture,
            ..
        } = *rebase;
        let head = picture.head.as_str();
        if let Some(text) = Local::problem(git, repo, folder, &picture.branch, [head, head]) {
            return Ok(Some(Skip::new("local", text)));
        }
        let github = Github::find()?;
        let people = github.commits(repo, pr.number())?;
        let others = foreign(&people, &repo.me);
        Ok((!others.is_empty()).then(|| {
            let names: Vec<&str> = others.iter().take(3).map(String::as_str).collect();
            Skip::new(
                "foreign",
                format!("the branch has commits by {}", names.join(", ")),
            )
        }))
    }

    #[allow(clippy::disallowed_methods)]
    pub fn check(command: &str, folder: &Path) -> Option<Skip> {
        if command.is_empty() {
            return None;
        }
        let mut run = Command::new("/bin/sh");
        run.current_dir(folder)
            .args(["-c", &format!("( {command}\n) 2>&1; echo \"{EXIT}$?\"")]);
        let (passed, output) = match process::run(run, "the check", CHECK_LIMIT) {
            Ok(reply) => {
                let (said, code) = reply.out.trim_end().rsplit_once(EXIT).unwrap_or(("", "1"));
                (code.trim() == "0", said.to_string())
            }
            Err(Failed::TimedOut) => (
                false,
                format!("stopped after {} min", CHECK_LIMIT.as_secs() / 60),
            ),
            Err(Failed::Said(why)) => (false, why),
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

fn foreign(people: &[(String, String)], me: &str) -> Vec<String> {
    let mine: Vec<&str> = people
        .iter()
        .filter(|(login, email)| login.eq_ignore_ascii_case(me) && !email.is_empty())
        .map(|(_, email)| email.as_str())
        .collect();
    let mut others: Vec<String> = people
        .iter()
        .filter(|(login, email)| {
            if login.is_empty() {
                !mine.is_empty() && !email.is_empty() && !mine.contains(&email.as_str())
            } else {
                !login.eq_ignore_ascii_case(me)
            }
        })
        .map(|(login, email)| if login.is_empty() { email } else { login }.clone())
        .collect();
    others.sort();
    others.dedup();
    others
}
