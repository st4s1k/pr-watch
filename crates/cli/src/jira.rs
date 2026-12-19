use prw_action::action::{JiraWord, Parsed};
use prw_action::wire::Args;
use prw_types::failure::{usage, Reply};
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;

pub struct JiraReads<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub args: &'a Args,
}

impl JiraReads<'_> {
    pub fn is_read(word: &JiraWord) -> bool {
        match word {
            JiraWord::Fetch { .. }
            | JiraWord::Root(_)
            | JiraWord::Text(_)
            | JiraWord::Search(_)
            | JiraWord::DescriptionGet { .. }
            | JiraWord::Changes(_)
            | JiraWord::Attachments { .. }
            | JiraWord::Render(_) => true,
            JiraWord::Login
            | JiraWord::Credential
            | JiraWord::Sync { .. }
            | JiraWord::Comment { .. }
            | JiraWord::Qa { .. }
            | JiraWord::Row { .. }
            | JiraWord::Line { .. }
            | JiraWord::Create(_)
            | JiraWord::DescriptionPut { .. }
            | JiraWord::Transition { .. }
            | JiraWord::Worklog { .. }
            | JiraWord::Parent { .. }
            | JiraWord::Assign { .. }
            | JiraWord::Sprint { .. } => false,
        }
    }

    pub fn run(&self, said: Parsed<JiraWord>) -> Reply {
        let word = said?;
        if !Self::is_read(&word) {
            return Err(usage("only read-only jira commands run here"));
        }
        prw_jira::Word::new(
            self.state_dir,
            self.args,
            self.adapters.board(),
            self.adapters.git(),
            self.adapters.host(),
        )
        .run(Ok(word))
    }
}
