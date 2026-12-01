use prw_core::jira::{Fail, Wrote};
use prw_core::jirarest::JiraRest;
use serde_json::Value;

use crate::{Issue, Tracker};

pub struct JiraTracker<'a> {
    rest: &'a dyn JiraRest,
}

impl<'a> JiraTracker<'a> {
    #[must_use]
    pub fn of(rest: &'a dyn JiraRest) -> Self {
        Self { rest }
    }
}

impl Tracker for JiraTracker<'_> {
    fn site(&self) -> String {
        self.rest.site()
    }

    fn myself(&self) -> Result<Value, Fail> {
        self.rest.get("/rest/api/3/myself")
    }

    fn story(&self, key: &str, fields: &str) -> Result<Value, Fail> {
        self.rest
            .get(&format!("/rest/api/3/issue/{key}?fields={fields}"))
    }

    fn comments(&self, key: &str) -> Result<Vec<Value>, Fail> {
        Issue::of(self.rest, key).comments()
    }

    fn status_comment(&self, key: &str) -> Result<Option<Value>, Fail> {
        Issue::of(self.rest, key).status_comment()
    }

    fn comment_by_id(&self, key: &str, id: &str) -> Result<Value, Fail> {
        self.rest
            .get(&format!("/rest/api/3/issue/{key}/comment/{id}"))
    }

    fn comment(&self, key: &str, payload: &Value) -> Result<Value, Fail> {
        self.rest
            .post(&format!("/rest/api/3/issue/{key}/comment"), payload)
    }

    fn edit_comment(&self, key: &str, id: &str, payload: &Value) -> Result<Value, Fail> {
        self.rest
            .put(&format!("/rest/api/3/issue/{key}/comment/{id}"), payload)
    }

    fn transitions(&self, key: &str) -> Result<Value, Fail> {
        self.rest
            .get(&format!("/rest/api/3/issue/{key}/transitions"))
    }

    fn move_to(&self, key: &str, id: &str) -> Result<(), Fail> {
        Issue::of(self.rest, key).transition(id)
    }

    fn people(&self, query: &str) -> Result<Value, Fail> {
        self.rest
            .get(&format!("/rest/api/3/user/search?query={query}"))
    }

    fn work_log(&self, key: &str, request: &Value) -> Result<Wrote, Fail> {
        self.rest.log_request(key, request)
    }
}

#[cfg(test)]
#[path = "tests/jiratracker.rs"]
mod tests;
