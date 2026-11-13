//! The words of `prw jira`: one function that sends each to its module, the one line a Jira failure becomes, and
//! `prw jira login`, which asks for your Jira email and API token and saves them where only you can read them.
use std::io::{self, BufRead, Write};

use prw_core::action::{JiraWord, Parsed};
use prw_core::jira::{self, Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Failure, Reply};

/// A Jira failure as the word's one line: no login and a refused one are refused (exit 1), any other broken (exit 2).
pub fn failure(fail: Fail) -> Failure {
    match fail {
        Fail::NoLogin(line) | Fail::Refused(line) => refused(line),
        Fail::Failed { line, .. } => usage(line),
    }
}

pub(crate) fn open(state_dir: &StateDir) -> Result<Jira, Failure> {
    Jira::open(state_dir).map_err(failure)
}

pub fn run(state_dir: &StateDir, args: &Args, said: Parsed<JiraWord>) -> Reply {
    match said? {
        JiraWord::Login => login(),
        JiraWord::Fetch { key, file } => crate::export::fetch(state_dir, key, file),
        JiraWord::Root(keys) => crate::export::root(state_dir, keys),
        JiraWord::Sync { key, service } => crate::export::sync(state_dir, key, service),
        JiraWord::Text(keys) => crate::export::text(state_dir, keys),
        JiraWord::Comment { key, file } => crate::comment::run(state_dir, args, key, file),
        JiraWord::Qa { key, file } => crate::qa::run(state_dir, args, key, file),
        JiraWord::Create(body) => crate::create::run(state_dir, args, body),
        JiraWord::DescriptionGet { key, file } => crate::description::get(state_dir, key, file),
        JiraWord::DescriptionPut { key, file } => {
            crate::description::put(state_dir, args, key, file)
        }
        JiraWord::Transition { key, id } => crate::transition::run(state_dir, key, id),
        JiraWord::Worklog { key, time } => crate::worklog::run(state_dir, args, key, time),
        JiraWord::Changes(keys) => crate::changes::run(state_dir, args, keys),
        JiraWord::Attachments { key, dir } => crate::attachments::run(state_dir, key, dir),
        JiraWord::Render(file) => crate::render::run(args, file),
    }
}

fn ask(question: &str) -> Result<String, Failure> {
    print!("{question} ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|why| usage(format!("nothing was read: {why}")))?;
    Ok(line.trim().to_string())
}

fn login() -> Reply {
    let email = ask("Your Jira work email:")?;
    let token =
        ask("Your Jira API token (https://id.atlassian.com/manage-profile/security/api-tokens):")?;
    if email.is_empty() || token.is_empty() {
        return Err(usage("the email and the token are both needed"));
    }
    let file = jira::save(&email, &token)
        .map_err(|why| usage(format!("the login was not saved: {why}")))?;
    Ok(format!(
        "\nSaved to {}, readable only by you.\n",
        file.display()
    ))
}
