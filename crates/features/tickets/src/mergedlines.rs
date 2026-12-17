use prw_core::log::OrLog;
use prw_core::ticketboard::TicketBoard;
use prw_errors::Report;
use prw_jira::MergedSubtask;
use prw_store::store::Db;
use prw_store::{claimed, keep};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::points;
use crate::prs::Pr;
use crate::read;
use crate::storyfollow::StoryFollow;

const KIND: &str = "story-lines";

pub(crate) struct MergedLines<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

impl MergedLines<'_> {
    pub(crate) fn follow(&self, conn: &Db, board: &dyn TicketBoard, read: &Value) -> Vec<String> {
        let theirs = points::foreign(read);
        let drawn = StoryFollow::chosen(self.state_dir);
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
            if theirs.contains(story)
                || drawn.iter().any(|one| one == story)
                || !fresh
                || noted.is_some()
            {
                continue;
            }
            let rows = read::all(read);
            let open: Vec<&str> = points::Story::of(&rows, story, &all)
                .unmerged(false)
                .filter(|one| *one != key)
                .collect();
            tried.push(format!("{KIND}:{key}"));
            lines.extend(self.take(conn, board, key, story, &open));
        }
        self.forget_failures(conn, &tried);
        lines
    }

    fn forget_failures(&self, conn: &Db, tried: &[String]) {
        let prefix = format!("{KIND}:");
        for record in prw_errors::Record::list(conn, false).unwrap_or_default() {
            if record.source.starts_with(&prefix) && !tried.contains(&record.source) {
                prw_errors::Record::recovered(self.state_dir, &record.source);
            }
        }
    }

    fn take(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        key: &str,
        story: &str,
        open: &[&str],
    ) -> Option<String> {
        let source = format!("{KIND}:{key}");
        match (MergedSubtask { board, conn }).take_lines(story, key, open) {
            Ok(sent) => {
                prw_errors::Record::recovered(self.state_dir, &source);
                keep::Keep::on(conn)
                    .note_put(KIND, key, "1")
                    .or_log("merged lines note");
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

#[cfg(test)]
#[path = "tests/mergedlines.rs"]
mod tests;
