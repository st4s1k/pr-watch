use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use serde_json::Value;

use crate::jira::metadata::{
    BoardLogin, FieldSpec, HistoryEntry, IssueTypeSpec, LinkTypeSpec, StatusSpec, Transition,
};
use crate::jira::ticket::{Comment, Person, Ticket, TicketList};
use crate::jira::{Fail, WorklogEntry, Wrote};
use prw_types::accountid::AccountId;
use prw_types::ticketkey::TicketKey;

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
}

#[derive(Debug)]
pub struct BatchItem {
    pub key: TicketKey,
    pub result: Result<Ticket, Fail>,
}

impl BatchItem {
    pub fn read_many(
        board: &(impl TicketBoard + ?Sized),
        keys: &[TicketKey],
        scope: TicketScope,
    ) -> Vec<BatchItem> {
        if keys.is_empty() {
            return Vec::new();
        }
        let next = AtomicUsize::new(0);
        let results: Mutex<Vec<Option<BatchItem>>> =
            Mutex::new((0..keys.len()).map(|_| None).collect());
        let workers = keys.len().min(4);
        std::thread::scope(|pool| {
            for _ in 0..workers {
                pool.spawn(|| loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(key) = keys.get(index) else {
                        break;
                    };
                    let item = BatchItem {
                        key: key.clone(),
                        result: board.read_ticket(key, scope),
                    };
                    results
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)[index] = Some(item);
                });
            }
        });
        results
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .into_iter()
            .flatten()
            .collect()
    }
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait TicketBoard: Send + Sync {
    fn site(&self) -> String;
    fn signed_in(&self) -> bool;
    fn wants_login(&self) -> bool;
    fn check_login(&self) -> Result<(), Fail>;
    fn login_info(&self) -> BoardLogin;
    fn test_login(&self, site: &str, email: &str, token: &str) -> Result<Person, Fail>;
    fn save_login(&self, email: &str, token: &str) -> Result<PathBuf, Fail>;
    fn me(&self) -> Result<Person, Fail>;

    fn read_ticket(&self, key: &TicketKey, scope: TicketScope) -> Result<Ticket, Fail>;
    fn read_tickets(&self, keys: &[TicketKey], scope: TicketScope) -> Vec<BatchItem> {
        BatchItem::read_many(self, keys, scope)
    }
    fn my_tickets(&self, testing_statuses: &[String]) -> Result<TicketList, Fail>;
    fn subtasks_of(&self, parent_keys: &[TicketKey]) -> Result<Vec<Ticket>, Fail>;
    fn search_text(&self, query: &str, max_results: usize) -> Result<Vec<Ticket>, Fail>;
    fn board_tickets(
        &self,
        project: Option<String>,
        query: Option<String>,
        max_results: usize,
    ) -> Result<Vec<Ticket>, Fail>;
    fn recent_created(&self, project: &str, parent: Option<TicketKey>)
        -> Result<Vec<Ticket>, Fail>;
    fn status_samples(
        &self,
        project: &str,
        issue_type: &str,
        statuses: &[String],
    ) -> Result<Vec<Ticket>, Fail>;
    fn export_xml(&self, key: &TicketKey) -> Result<String, Fail>;
    fn attachment_bytes(&self, id: &str) -> Result<Vec<u8>, Fail>;

    fn comments(&self, key: &TicketKey) -> Result<Vec<Comment>, Fail>;
    fn recent_comments(&self, key: &TicketKey, max_results: usize) -> Result<Vec<Comment>, Fail>;
    fn comment_by_id(&self, key: &TicketKey, id: &str) -> Result<Comment, Fail>;
    fn changelog(&self, key: &TicketKey) -> Result<Vec<HistoryEntry>, Fail>;
    fn find_people(&self, query: &str) -> Result<Vec<Person>, Fail>;
    fn transitions(&self, key: &TicketKey) -> Result<Vec<Transition>, Fail>;
    fn all_statuses(&self) -> Result<Vec<StatusSpec>, Fail>;
    fn project_statuses(&self, project: &str) -> Result<Vec<StatusSpec>, Fail>;
    fn sprint_columns(&self, sprint: i64) -> Result<Vec<Vec<String>>, Fail>;
    fn issue_types(&self, project: &str) -> Result<Vec<IssueTypeSpec>, Fail>;
    fn create_fields(&self, project: &str, type_id: &str) -> Result<Vec<FieldSpec>, Fail>;
    fn link_types(&self) -> Result<Vec<LinkTypeSpec>, Fail>;

    fn add_comment(
        &self,
        key: &TicketKey,
        body: &Value,
        parent_id: Option<i64>,
    ) -> Result<Comment, Fail>;
    fn edit_comment(&self, key: &TicketKey, id: &str, body: &Value) -> Result<Comment, Fail>;
    fn move_ticket(&self, key: &TicketKey, transition_id: &str) -> Result<(), Fail>;
    fn create_ticket(&self, fields: &Value) -> Result<TicketKey, Fail>;
    fn set_parent(&self, key: &TicketKey, parent_key: &TicketKey) -> Result<(), Fail>;
    fn set_description(&self, key: &TicketKey, description: &Value) -> Result<(), Fail>;
    fn edit_ticket(&self, key: &TicketKey, fields: &Value) -> Result<(), Fail>;
    fn assign_ticket(&self, key: &TicketKey, account_id: &AccountId) -> Result<(), Fail>;
    fn link_tickets(
        &self,
        link_type: &str,
        inward_key: &TicketKey,
        outward_key: &TicketKey,
    ) -> Result<(), Fail>;
    fn log_work(&self, key: &TicketKey, work: &WorklogEntry) -> Result<Wrote, Fail>;
}

#[cfg(test)]
#[path = "tests/ticketboard.rs"]
mod tests;
