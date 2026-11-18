//! The words of `prw jira`: one method that sends each to its module, the one line a Jira failure becomes, and
//! `prw jira login`, which asks for your Jira email and API token and saves them where only you can read them.
use std::io::{self, BufRead, Write};

use prw_core::action::{JiraWord, Parsed};
use prw_core::jira::{self, Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Failure, Reply};
use serde_json::Value;

use crate::attachments::Attachments;
use crate::changes::Changes;
use crate::comment::Comment;
use crate::create::Create;
use crate::description::Description;
use crate::export::Export;
use crate::filing::Filing;
use crate::line::Line;
use crate::qa::Qa;
use crate::render::Render;
use crate::row::Row;
use crate::transition::Transition;
use crate::worklog::Worklog;

/// A Jira failure as the word's one line: no login and a refused one are refused (exit 1), any other broken (exit 2).
pub fn failure(fail: Fail) -> Failure {
    match fail {
        Fail::NoLogin(line) | Fail::Refused(line) => refused(line),
        Fail::Failed { line, .. } => usage(line),
    }
}

/// One `prw jira` call: the state folder and the call's flags.
pub struct Word<'a> {
    state_dir: &'a StateDir,
    args: &'a Args,
}

impl<'a> Word<'a> {
    pub fn new(state_dir: &'a StateDir, args: &'a Args) -> Self {
        Self { state_dir, args }
    }

    pub(crate) fn state_dir(&self) -> &'a StateDir {
        self.state_dir
    }

    pub(crate) fn args(&self) -> &'a Args {
        self.args
    }

    pub(crate) fn open(&self) -> Result<Jira, Failure> {
        Jira::open(self.state_dir).map_err(failure)
    }

    /// A value as indented JSON, no line break at the end.
    pub(crate) fn pretty(value: &Value) -> String {
        serde_json::to_string_pretty(value).unwrap_or_default()
    }

    pub fn run(&self, said: Parsed<JiraWord>) -> Reply {
        match said? {
            JiraWord::Login => Self::login(),
            JiraWord::Fetch { key, file } => Export::open(self)?.fetch(key, file),
            JiraWord::Root(keys) => Export::open(self)?.root(keys),
            JiraWord::Sync { key, service } => {
                let filing = Filing::of(self.state_dir)?;
                Export::open(self)?.sync(&filing, key, service)
            }
            JiraWord::Text(keys) => Export::open(self)?.text(keys),
            JiraWord::Comment { key, file } => Comment { key, file }.run(self),
            JiraWord::Qa { key, file } => Qa { key, file }.run(self),
            JiraWord::Row { key, pr, file } => Row { key, pr, file }.run(self),
            JiraWord::Line {
                key,
                section,
                old,
                file,
            } => Line {
                key,
                section,
                old,
                file,
            }
            .run(self),
            JiraWord::Create(file) => Create { file }.run(self),
            JiraWord::DescriptionGet { key, file } => Description { key, file }.get(self),
            JiraWord::DescriptionPut { key, file } => Description { key, file }.put(self),
            JiraWord::Transition { key, id } => Transition { key, id }.run(self),
            JiraWord::Worklog { key, time } => Worklog { key, time }.run(self),
            JiraWord::Changes(keys) => Changes { keys }.run(self),
            JiraWord::Attachments { key, dir } => Attachments { key, dir }.run(self),
            JiraWord::Render(file) => Render { file }.run(self),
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
        let email = Self::ask("Your Jira work email:")?;
        let token = Self::ask(
            "Your Jira API token (https://id.atlassian.com/manage-profile/security/api-tokens):",
        )?;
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
}
