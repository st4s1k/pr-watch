use std::io::{self, BufRead, Write};

use prw_action::action::{JiraWord, Parsed};
use prw_action::wire::Args;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::{self, Db};
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::assign::Assign;
use crate::attachments::Attachments;
use crate::changes::Changes;
use crate::comment::Comment;
use crate::create::Create;
use crate::description::Description;
use crate::export::Export;
use crate::filing::Filing;
use crate::line::Line;
use crate::parent::Parent;
use crate::qa::Qa;
use crate::render::Render;
use crate::row::Row;
use crate::search::Search;
use crate::sprint::SprintMove;
use crate::transition::Transition;
use crate::worklog::Worklog;

pub fn failure(fail: Fail) -> Failure {
    match fail {
        Fail::NoSite(line) | Fail::NoLogin(line) | Fail::Refused(line) => refused(line),
        Fail::Network { line, .. } | Fail::Failed { line, .. } => usage(line),
        unsupported @ Fail::Unsupported(_) => usage(unsupported),
    }
}

pub struct Word<'a> {
    state_dir: &'a StateDir,
    args: &'a Args,
    board: &'a dyn TicketBoard,
    git: Option<&'a dyn Git>,
    reads: Option<&'a dyn GitHost>,
}

impl<'a> Word<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        args: &'a Args,
        board: &'a dyn TicketBoard,
        git: Option<&'a dyn Git>,
        reads: Option<&'a dyn GitHost>,
    ) -> Self {
        Self {
            state_dir,
            args,
            board,
            git,
            reads,
        }
    }

    pub(crate) fn state_dir(&self) -> &'a StateDir {
        self.state_dir
    }

    pub(crate) fn args(&self) -> &'a Args {
        self.args
    }

    pub(crate) fn reads(&self) -> Option<&'a dyn GitHost> {
        self.reads
    }

    pub(crate) fn open_db(&self) -> Result<Db, Failure> {
        store::open(&self.state_dir.db()).map_err(usage)
    }

    pub(crate) fn open_board(&self) -> Result<&'a dyn TicketBoard, Failure> {
        self.board.check_login().map_err(failure)?;
        Ok(self.board)
    }

    pub(crate) fn pretty(value: &Value) -> String {
        serde_json::to_string_pretty(value).unwrap_or_default()
    }

    fn export(&self, said: impl FnOnce(&Export) -> Reply) -> Reply {
        let board = self.open_board()?;
        said(&Export::new(board, self.git, self.state_dir))
    }

    pub fn run(&self, said: Parsed<JiraWord>) -> Reply {
        match said? {
            JiraWord::Login => self.login(),
            JiraWord::Credential => self.credential(),
            JiraWord::Fetch { key, file } => self.export(|export| export.fetch(key, file)),
            JiraWord::Root(keys) => self.export(|export| export.root(keys)),
            JiraWord::Sync { key, service } => {
                let filing = Filing::of(self.state_dir)?;
                self.export(|export| export.sync(&filing, key, service))
            }
            JiraWord::Text(keys) => self.export(|export| export.text(keys)),
            JiraWord::Search(text) => Search::run(self, text),
            JiraWord::Comment { key, file } => Comment::run(self, key, file),
            JiraWord::Qa { key, file } => Qa::run(self, key, file),
            JiraWord::Row { key, pr, file } => Row::run(self, key, pr, file),
            JiraWord::Line {
                key,
                section,
                old,
                file,
            } => Line::run(self, key, section, old, file),
            JiraWord::Create(file) => Create::run(self, file),
            JiraWord::DescriptionGet { key, file } => Description::get(self, key, file),
            JiraWord::DescriptionPut { key, file } => Description::put(self, key, file),
            JiraWord::Transition { key, id } => Transition::run(self, key, id),
            JiraWord::Worklog { key, time } => Worklog::run(self, key, time),
            JiraWord::Changes(keys) => Changes::run(self, keys),
            JiraWord::Attachments { key, dir } => Attachments::run(self, key, dir),
            JiraWord::Render(file) => Render { file }.run(self),
            JiraWord::Parent { key, parent } => Parent { key, parent }.run(self),
            JiraWord::Assign { key, who } => Assign { key, who }.run(self),
            JiraWord::Sprint { key, sprint } => SprintMove { key, sprint }.run(self),
        }
    }

    fn ask(question: &str) -> Result<String, Failure> {
        print!("{question} ");
        io::stdout()
            .flush()
            .map_err(|why| usage(format!("prompt could not be written: {why}")))?;
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|why| usage(format!("nothing was read: {why}")))?;
        Ok(line.trim().to_string())
    }

    fn login(&self) -> Reply {
        let email = Self::ask("Your Jira work email:")?;
        let token = Self::ask(
            "Your Jira API token (https://id.atlassian.com/manage-profile/security/api-tokens):",
        )?;
        if email.is_empty() || token.is_empty() {
            return Err(usage("the email and the token are both needed"));
        }
        let place = self
            .board
            .save_login(&email, &token)
            .map_err(|why| usage(format!("the login was not saved: {why}")))?;
        Ok(format!("\n{}\n", place.saved_line()))
    }

    fn credential(&self) -> Reply {
        self.credential_in(prw_core::session::env::in_agent_session())
    }

    #[cfg(test)]
    pub(crate) fn credential_with(
        &self,
        pid: u32,
        processes: &prw_core::session::env::Processes,
    ) -> Reply {
        self.credential_in(prw_core::session::env::in_agent_session_in(pid, processes))
    }

    #[cfg(test)]
    pub(crate) fn credential_for(
        &self,
        pid: u32,
        peers: &[u32],
        processes: &prw_core::session::env::Processes,
    ) -> Reply {
        self.credential_in(prw_core::session::env::in_agent_session_for(
            pid, peers, processes,
        ))
    }

    fn credential_in(&self, in_agent_session: bool) -> Reply {
        if in_agent_session {
            return Err(refused(
                "jira credential is refused inside an agent session",
            ));
        }
        let cred = self.board.credential().map_err(failure)?;
        let out = format!(
            "JIRA_SITE={}\nJIRA_EMAIL={}\nJIRA_TOKEN={}\n",
            cred.site, cred.email, cred.token
        );
        Args::write_ipc(out.as_bytes());
        Ok(String::new())
    }
}

#[cfg(test)]
#[path = "tests/word.rs"]
mod tests;
