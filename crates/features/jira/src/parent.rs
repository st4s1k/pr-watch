use prw_core::wire::Reply;
use serde_json::json;

use crate::{failure, Word};

pub(crate) struct Parent<'a> {
    pub key: &'a str,
    pub parent: &'a str,
}

impl Parent<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let jira = word.open()?;
        let path = format!("/rest/api/3/issue/{}", self.key);
        jira.put(&path, &json!({"fields": {"parent": {"key": self.parent}}}))
            .map_err(failure)?;
        let issue = jira
            .get(&format!("{path}?fields=parent"))
            .map_err(failure)?;
        Ok(format!(
            "{} parent: {}\n",
            self.key,
            issue["fields"]["parent"]["key"].as_str().unwrap_or("")
        ))
    }
}
