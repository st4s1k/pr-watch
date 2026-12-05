use prw_core::jirarest::JiraRest;
use prw_core::wire::{refused, Failure, Reply};
use serde_json::json;

use crate::{failure, Match, Word};

pub(crate) struct Assign<'a> {
    pub key: &'a str,
    pub who: &'a str,
}

impl Assign<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let jira = word.open()?;
        let (id, name) = self.account(jira)?;
        jira.put(
            &format!("/rest/api/3/issue/{}/assignee", self.key),
            &json!({ "accountId": id }),
        )
        .map_err(failure)?;
        Ok(format!("{} assignee: {name}\n", self.key))
    }

    fn account(&self, jira: &dyn JiraRest) -> Result<(String, String), Failure> {
        if self.who == "me" {
            let me = jira.get("/rest/api/3/myself").map_err(failure)?;
            let field = |name: &str| me[name].as_str().unwrap_or_default().to_string();
            return Ok((field("accountId"), field("displayName")));
        }
        if Match::is_account_id(self.who) {
            return Ok((self.who.to_string(), self.who.to_string()));
        }
        Match::account(jira, self.who)
            .map_err(|unnamed| refused(format!("{} not assigned: {unnamed}.", self.key)))
    }
}
