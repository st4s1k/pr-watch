//! The jira-ticket skill's words as `prw jira <word>`: fetch, root, sync, text, comment, qa, create, description,
//! transition, worklog, changes, attachments, render and login. None takes a site: it is config.json's `jira_site`. With no
//! login each says to run `prw jira login`. What a session may write is the guard's table (prw-guard). The call is
//! parsed in prw-core (`JiraWord`).
mod attachments;
mod changes;
mod comment;
mod create;
mod description;
mod export;
mod filing;
mod login;
mod mention;
mod qa;
mod render;
mod states;
mod status;
mod transition;
mod worklog;
pub mod xml;

use prw_core::action::{JiraWord, Parsed};
use prw_core::jira::{Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Failure, Reply};

pub use comment::OWN;
pub use create::{copy_fields, create_value, markdown_to_adf};
pub use export::tickets_dir;
pub use status::{comments, parent_of, status_text};
pub use transition::send as send_transition;

/// A Jira failure as the word's one line: no login and a refused one are refused (exit 1), any other broken (exit 2).
pub fn failure(fail: Fail) -> Failure {
    match fail {
        Fail::NoLogin(line) | Fail::Refused(line) => refused(line),
        Fail::Failed { line, .. } => usage(line),
    }
}

fn open(state_dir: &StateDir) -> Result<Jira, Failure> {
    Jira::open(state_dir).map_err(failure)
}

pub fn run(state_dir: &StateDir, args: &Args, said: Parsed<JiraWord>) -> Reply {
    match said? {
        JiraWord::Login => login::run(),
        JiraWord::Fetch { key, file } => export::fetch(state_dir, key, file),
        JiraWord::Root(keys) => export::root(state_dir, keys),
        JiraWord::Sync { key, service } => export::sync(state_dir, key, service),
        JiraWord::Text(keys) => export::text(state_dir, keys),
        JiraWord::Comment { key, file } => comment::run(state_dir, args, key, file),
        JiraWord::Qa { key, file } => qa::run(state_dir, args, key, file),
        JiraWord::Create(body) => create::run(state_dir, args, body),
        JiraWord::DescriptionGet { key, file } => description::get(state_dir, key, file),
        JiraWord::DescriptionPut { key, file } => description::put(state_dir, args, key, file),
        JiraWord::Transition { key, id } => transition::run(state_dir, key, id),
        JiraWord::Worklog { key, time } => worklog::run(state_dir, args, key, time),
        JiraWord::Changes(keys) => changes::run(state_dir, args, keys),
        JiraWord::Attachments { key, dir } => attachments::run(state_dir, key, dir),
        JiraWord::Render(file) => render::run(args, file),
    }
}
