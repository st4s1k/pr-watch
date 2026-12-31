use std::collections::HashMap;

use crate::jira::confluence::ConfluencePage;
use crate::jira::metadata::{
    BoardLogin, FieldSpec, HistoryEntry, IssueTypeSpec, JiraCredential, LinkTypeSpec, StatusSpec,
    Transition,
};
use crate::jira::ticket::{Comment, Person, Sprint, Ticket, TicketList};
use crate::jira::{Fail, WorklogEntry, Wrote};
use crate::tokens::TokenPlace;
use prw_types::accountid::AccountId;
use prw_types::ticketkey::TicketKey;
use serde_json::Value;

pub mod batch;
pub mod capability;
pub mod richtext;
pub mod signedout;
pub mod ticketfields;

use batch::Batch;
use capability::Capability;
use richtext::RichText;
use signedout::SignedOut;
use ticketfields::TicketFields;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketScope {
    Full,
    Status,
    MoveState,
    Parent,
    Assignee,
    Description,
    Attachments,
    Facts,
    Details,
    Text,
    Check,
    Print,
    Changes,
    Sprints,
}

#[derive(Debug)]
pub struct BatchItem<T> {
    pub key: TicketKey,
    pub result: Result<Option<T>, Fail>,
}

impl<T> BatchItem<T> {
    pub fn of(key: &TicketKey, read: Result<T, Fail>) -> Self {
        let result = match read {
            Ok(value) => Ok(Some(value)),
            Err(fail) if fail.status() == Some(404) => Ok(None),
            Err(fail) => Err(fail),
        };
        Self {
            key: key.clone(),
            result,
        }
    }

    pub fn all_failed(keys: &[TicketKey], fail: &Fail) -> Vec<Self> {
        keys.iter()
            .map(|key| Self {
                key: key.clone(),
                result: Err(fail.clone()),
            })
            .collect()
    }
}

impl BatchItem<Ticket> {
    pub fn read_many(
        board: &(impl TicketBoard + ?Sized),
        keys: &[TicketKey],
        scope: TicketScope,
    ) -> Vec<Self> {
        Batch::run(keys, |key| Self::of(key, board.read_ticket(key, scope)))
    }
}

impl dyn TicketBoard + '_ {
    pub fn ready(&self) -> Result<&Self, SignedOut> {
        self.sign_in().map(|()| self)
    }

    pub fn signed_in(&self) -> bool {
        self.sign_in().is_ok()
    }

    pub fn nothing_saved(&self) -> bool {
        self.sign_in() == Err(SignedOut::NothingSaved)
    }
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait TicketBoard: Send + Sync {
    fn site(&self) -> String;
    fn check_login(&self) -> Result<(), Fail>;
    fn sign_in(&self) -> Result<(), SignedOut> {
        self.check_login().map_err(SignedOut::from)
    }
    fn login_info(&self) -> BoardLogin;
    fn test_login(&self, site: &str, email: &str, token: &str) -> Result<Person, Fail>;
    fn save_login(&self, email: &str, token: &str) -> Result<TokenPlace, Fail>;
    fn credential(&self) -> Result<JiraCredential, Fail>;
    fn me(&self) -> Result<Person, Fail>;

    fn read_ticket(&self, key: &TicketKey, scope: TicketScope) -> Result<Ticket, Fail>;
    fn read_tickets(&self, keys: &[TicketKey], scope: TicketScope) -> Vec<BatchItem<Ticket>> {
        BatchItem::read_many(self, keys, scope)
    }
    fn my_tickets(&self, testing_statuses: &[String]) -> Result<TicketList, Fail>;
    fn subtasks_of(&self, parent_keys: &[TicketKey]) -> Result<Vec<Ticket>, Fail>;
    fn descriptions(&self, keys: &[TicketKey]) -> Result<HashMap<TicketKey, Value>, Fail> {
        tracing::debug!(
            count = keys.len(),
            "ticket board descriptions not implemented"
        );
        Ok(HashMap::new())
    }
    fn search_text(&self, query: &str, max_results: usize) -> Result<Vec<Ticket>, Fail>;
    fn board_tickets(
        &self,
        project: Option<String>,
        query: Option<String>,
        max_results: usize,
    ) -> Result<Vec<Ticket>, Fail>;
    fn recent_created(
        &self,
        project: &str,
        parent: Option<TicketKey>,
        minutes: u64,
    ) -> Result<Vec<Ticket>, Fail>;
    fn status_samples(
        &self,
        project: &str,
        issue_type: &str,
        statuses: &[String],
    ) -> Result<Vec<Ticket>, Fail>;
    fn export_xml(&self, key: &TicketKey) -> Result<String, Fail>;
    fn attachment_bytes(&self, id: &str) -> Result<Vec<u8>, Fail> {
        tracing::debug!(id, "ticket board attachment bytes unsupported");
        Err(Fail::Unsupported(Capability::Attachment))
    }
    fn attachment_thumb(&self, id: &str, width: u32, height: u32) -> Result<Vec<u8>, Fail> {
        tracing::debug!(
            id,
            width,
            height,
            "ticket board attachment thumb unsupported"
        );
        Err(Fail::Unsupported(Capability::Attachment))
    }

    fn comments(&self, key: &TicketKey) -> Result<Vec<Comment>, Fail>;
    fn recent_comments(&self, key: &TicketKey, max_results: usize) -> Result<Vec<Comment>, Fail>;
    fn comments_of(&self, keys: &[TicketKey]) -> Vec<BatchItem<Vec<Comment>>> {
        Batch::run(keys, |key| BatchItem::of(key, self.comments(key)))
    }
    fn comment_by_id(&self, key: &TicketKey, id: &str) -> Result<Comment, Fail>;
    fn changelog(&self, key: &TicketKey) -> Result<Vec<HistoryEntry>, Fail> {
        tracing::debug!(%key, "ticket board changelog unsupported");
        Err(Fail::Unsupported(Capability::Changelog))
    }
    fn find_people(&self, query: &str) -> Result<Vec<Person>, Fail>;
    fn transitions(&self, key: &TicketKey) -> Result<Vec<Transition>, Fail>;
    fn all_statuses(&self) -> Result<Vec<StatusSpec>, Fail>;
    fn project_statuses(&self, project: &str) -> Result<Vec<StatusSpec>, Fail>;
    fn project_sprints(&self, project: &str) -> Result<Vec<Sprint>, Fail>;
    fn sprint_columns(&self, sprint: i64) -> Result<Vec<Vec<String>>, Fail>;
    fn issue_types(&self, project: &str) -> Result<Vec<IssueTypeSpec>, Fail> {
        tracing::debug!(project, "ticket board issue types unsupported");
        Err(Fail::Unsupported(Capability::Schema))
    }
    fn create_fields(&self, project: &str, type_id: &str) -> Result<Vec<FieldSpec>, Fail> {
        tracing::debug!(project, type_id, "ticket board create fields unsupported");
        Err(Fail::Unsupported(Capability::Schema))
    }
    fn link_types(&self) -> Result<Vec<LinkTypeSpec>, Fail> {
        Err(Fail::Unsupported(Capability::Schema))
    }

    fn add_comment(
        &self,
        key: &TicketKey,
        body: &RichText,
        parent_id: Option<i64>,
    ) -> Result<Comment, Fail>;
    fn edit_comment(&self, key: &TicketKey, id: &str, body: &RichText) -> Result<Comment, Fail>;
    fn edit_comment_quietly(
        &self,
        key: &TicketKey,
        id: &str,
        body: &RichText,
    ) -> Result<Comment, Fail>;
    fn move_ticket(&self, key: &TicketKey, transition_id: &str) -> Result<(), Fail>;
    fn create_ticket(&self, fields: &TicketFields) -> Result<TicketKey, Fail>;
    fn edit_ticket(&self, key: &TicketKey, fields: &TicketFields) -> Result<(), Fail>;
    fn assign_ticket(&self, key: &TicketKey, account_id: &AccountId) -> Result<(), Fail>;
    fn set_sprint(&self, key: &TicketKey, sprint_id: i64) -> Result<(), Fail>;
    fn link_tickets(
        &self,
        link_type: &str,
        inward_key: &TicketKey,
        outward_key: &TicketKey,
    ) -> Result<(), Fail>;
    fn clear_flagged(&self, key: &TicketKey) -> Result<(), Fail> {
        tracing::debug!(%key, "ticket board clear flagged unsupported");
        Err(Fail::Unsupported(Capability::Unflag))
    }
    fn log_work(&self, key: &TicketKey, work: &WorklogEntry) -> Result<Wrote, Fail> {
        tracing::debug!(%key, ?work, "ticket board log work unsupported");
        Err(Fail::Unsupported(Capability::LogWork))
    }
    fn confluence_page(&self, page_id: &str) -> Result<ConfluencePage, Fail> {
        tracing::debug!(page_id, "ticket board confluence page unsupported");
        Err(Fail::Unsupported(Capability::Confluence))
    }
}

#[derive(Default)]
pub struct RoundMe(std::sync::Mutex<Option<Person>>);

impl RoundMe {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, board: &dyn TicketBoard) -> Result<Person, Fail> {
        let mut guard = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(person) = guard.as_ref() {
            return Ok(person.clone());
        }
        let person = board.me()?;
        *guard = Some(person.clone());
        Ok(person)
    }
}

#[derive(Default)]
pub struct RoundUpdated(std::sync::OnceLock<std::collections::HashMap<String, String>>);

impl RoundUpdated {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, updated: std::collections::HashMap<String, String>) {
        if self.0.set(updated).is_err() {
            tracing::debug!("round updated map already set");
        }
    }

    pub fn get(&self) -> Option<&std::collections::HashMap<String, String>> {
        self.0.get()
    }
}

#[cfg(test)]
#[path = "tests/ticketboard.rs"]
mod tests;
