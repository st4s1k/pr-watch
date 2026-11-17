//! Editing the story's one status comment in place: what `prw jira qa` and `prw jira row` share. The story is the
//! ticket's parent, else the ticket itself. A story with no status comment gets nothing (the session's first PR posts
//! it). `--dry-run` prints the body and sends nothing.
use prw_core::jira::Jira;
use prw_core::wire::{refused, usage, Failure, Reply};
use prw_core::{keep, store};
use serde_json::{json, Value};

use crate::comment::OWN;
use crate::{failure, Issue, Word};

/// The status comment of a story, edited through `word` and `jira`.
pub(crate) struct Status<'a> {
    pub word: &'a Word<'a>,
    pub jira: &'a Jira,
}

impl Status<'_> {
    /// Puts back the status comment of `key`'s story with the nodes `change` makes of its document.
    pub(crate) fn edit(
        &self,
        key: &str,
        change: impl FnOnce(&Value) -> Result<Vec<Value>, Failure>,
    ) -> Reply {
        let (word, jira) = (self.word, self.jira);
        let story = jira
            .get(&format!("/rest/api/3/issue/{key}?fields=parent"))
            .map_err(failure)?["fields"]["parent"]["key"]
            .as_str()
            .unwrap_or(key)
            .to_string();
        let found = Issue::of(jira, &story).status_comment().map_err(failure)?;
        let Some(comment) = found else {
            return Err(refused(format!(
                "{story} has no status comment yet: post it with `prw jira comment` first"
            )));
        };
        let id = comment["id"].as_str().unwrap_or_default();
        let body = json!({"type": "doc", "version": 1, "content": change(&comment["body"])?});
        if word.args().has("--dry-run") {
            return Ok(format!("{}\n", Word::pretty(&body)));
        }
        jira.put(
            &format!("/rest/api/3/issue/{story}/comment/{id}"),
            &json!({"body": body}),
        )
        .map_err(failure)?;
        let mut conn = store::open(&word.state_dir().db()).map_err(usage)?;
        keep::note_put(&mut conn, OWN, &format!("{story} {id}"), "1")?;
        Ok(format!(
            "200 {id} {}/browse/{story}?focusedCommentId={id}\n",
            jira.site()
        ))
    }
}
