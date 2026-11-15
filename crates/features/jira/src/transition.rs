//! `prw jira transition <KEY> [<id>]`: lists the status and the moves, or applies one.

use prw_core::wire::Reply;

use crate::{failure, Issue, Word};

/// The status of one issue and the moves it offers; with an `id`, that move is applied first.
pub(crate) struct Transition<'a> {
    pub key: &'a str,
    pub id: Option<&'a str>,
}

impl Transition<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let (key, id) = (self.key, self.id);
        let jira = word.open()?;
        let mut out = String::new();
        if let Some(id) = id {
            Issue::of(&jira, key).transition(id).map_err(failure)?;
            out.push_str("applied 204\n");
        }
        let issue = jira
            .get(&format!("/rest/api/3/issue/{key}?fields=status"))
            .map_err(failure)?;
        out.push_str(&format!(
            "{key} status: {}\n",
            issue["fields"]["status"]["name"].as_str().unwrap_or("")
        ));
        let moves = jira
            .get(&format!("/rest/api/3/issue/{key}/transitions"))
            .map_err(failure)?;
        for one in moves["transitions"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "  {}: {} -> {}\n",
                one["id"].as_str().unwrap_or(""),
                one["name"].as_str().unwrap_or(""),
                one["to"]["name"].as_str().unwrap_or("")
            ));
        }
        Ok(out)
    }
}
