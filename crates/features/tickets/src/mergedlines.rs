//! A merged subtask's lines of its story's status comment. When a subtask's last PR has merged (a merge less than a day
//! old, as the session's merged word is), PR Watch takes the lines that name the subtask off the story's Waiting on and
//! Not changed sections, in one edit (`prw_jira::MergedSubtask`). Nobody else owns those lines after the merge: the
//! session writes its PR's row and the story's last merge writes the QA note, but `prw jira line` cannot delete a line.
//! Finish in Jira (`tickets.finish_in_jira`) does not stop it: these lines are PR Watch's, not the session's. What was
//! done is kept as the note `story-lines` `KEY`, so one merge is one edit; a failed Jira call keeps no note, is one line
//! in Errors, and is tried again at the next check. A story with no status comment gets nothing and no error. A ticket
//! with no story, and a story that is not yours, are left alone.
use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{claimed, clock, keep};
use prw_errors::Report;
use prw_jira::MergedSubtask;
use serde_json::Value;

use crate::points;
use crate::prs::Pr;
use crate::read;

const KIND: &str = "story-lines";

/// The merged subtasks of the check, at `now`.
pub(crate) struct MergedLines<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

impl MergedLines<'_> {
    /// One line for each subtask whose lines left its story's status comment at this check.
    pub(crate) fn follow(&self, conn: &Connection, jira: &Jira, read: &Value) -> Vec<String> {
        let theirs = points::foreign(read);
        let all = Pr::by_ticket_as(conn, false);
        let mut lines = Vec::new();
        let mut tried = Vec::new();
        for row in read::all(read) {
            let (Some(key), Some(story)) = (row["key"].as_str(), claimed::story_in(row)) else {
                continue;
            };
            let merged = all
                .get(key)
                .filter(|prs| points::finished(prs))
                .and_then(|prs| Pr::merged_at(conn, prs));
            let fresh = merged.is_some_and(|at| self.now - at < clock::DAY);
            let noted = keep::Keep::on(conn).note_get(KIND, key).ok().flatten();
            if theirs.contains(story) || !fresh || noted.is_some() {
                continue;
            }
            let rows = read::all(read);
            let open: Vec<&str> = points::Story::of(&rows, story, &all)
                .unmerged(false)
                .filter(|one| *one != key)
                .collect();
            tried.push(format!("{KIND}:{key}"));
            lines.extend(self.take(conn, jira, key, story, &open));
        }
        self.forget_failures(conn, &tried);
        lines
    }

    /// A failed edit that is not tried again (its merge is a day old, its story is not yours, or its ticket left the
    /// read) goes from Errors.
    fn forget_failures(&self, conn: &Connection, tried: &[String]) {
        let prefix = format!("{KIND}:");
        for record in prw_errors::Record::list(conn, false).unwrap_or_default() {
            if record.source.starts_with(&prefix) && !tried.contains(&record.source) {
                prw_errors::Record::recovered(self.state_dir, &record.source);
            }
        }
    }

    /// Takes `key`'s lines off `story`; the line says so when it sent an edit.
    fn take(
        &self,
        conn: &Connection,
        jira: &Jira,
        key: &str,
        story: &str,
        open: &[&str],
    ) -> Option<String> {
        let source = format!("{KIND}:{key}");
        match (MergedSubtask { jira, conn }).take_lines(story, key, open) {
            Ok(sent) => {
                prw_errors::Record::recovered(self.state_dir, &source);
                let _ = keep::Keep::on(conn).note_put(KIND, key, "1");
                sent.then(|| format!("{key}: its lines left {story}'s status comment"))
            }
            Err(fail) => {
                let what = format!("{key}: its lines were not taken off {story}'s status comment");
                let mut error = Report::new(&source, "error", &what);
                error.detail = Some(fail.line);
                error.fix_hint = Some("It is tried again at the next check.".into());
                error.send(self.state_dir);
                Some(what)
            }
        }
    }
}
