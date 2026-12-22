use std::collections::HashMap;

use prw_core::config::Settings;
use prw_core::jira::adf;
use prw_core::ticketboard::TicketBoard;
use prw_jira::OwnComments;
use prw_store::claimed::story_in;
use prw_store::store::Db;
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::drawplan::Plan;
use crate::factsof::FactsOf;
use crate::keptlines::KeptLines;
use crate::outline::Outline;
use crate::prs::Pr;
use crate::read::{self, Read};
use crate::rules::drawing::Drawing;
use crate::rules::firstcomment::FirstComment;
use crate::rules::storyfacts::StoryFacts;
use crate::rules::wordsowed::WordsOwed;
use crate::storyrows::StoryRows;
use crate::ticket::Ticket;

pub struct StoryDrawing<'a> {
    pub state_dir: &'a StateDir,
}

enum Seen {
    Skipped(String),
    Same(Vec<String>),
    Changed(Vec<String>),
}

impl StoryDrawing<'_> {
    pub(crate) fn stories(rows: &[&Value], only: &[&str]) -> Vec<String> {
        let story_of = |row: &Value| {
            story_in(row)
                .or_else(|| row["key"].as_str())
                .map(String::from)
        };
        let wanted: Vec<String> = if only.is_empty() || only == ["all"] {
            Vec::new()
        } else {
            only.iter()
                .map(|key| {
                    rows.iter()
                        .find(|row| row["key"] == *key)
                        .and_then(|row| story_of(row))
                        .unwrap_or_else(|| (*key).to_string())
                })
                .collect()
        };
        if !wanted.is_empty() {
            return wanted;
        }
        let mut found: Vec<String> = Vec::new();
        for row in rows.iter().filter(|row| row["mine"] == true) {
            if let Some(story) = story_of(row) {
                if !found.contains(&story) {
                    found.push(story);
                }
            }
        }
        found
    }

    fn named(&self, nodes: &[Value]) -> Vec<String> {
        let watched = Settings::of(self.state_dir).watched();
        let mut found: Vec<String> = Vec::new();
        for link in adf::links(&Value::Array(nodes.to_vec())) {
            let Some((repo, number)) = prw_types::settings::Repo::pull_of(link) else {
                continue;
            };
            let Some(one) = watched.iter().find(|one| one.repo == repo.repo) else {
                continue;
            };
            let key = format!("{}#{number}", one.name);
            if !found.contains(&key) {
                found.push(key);
            }
        }
        found
    }

    pub(crate) fn skip(rows: &StoryRows, story: &str) -> Option<&'static str> {
        if rows.foreign.contains(story) {
            return Some("a teammate's story");
        }
        let closed = match rows.own(story) {
            Some(row) => read::done(row),
            None => rows.subtasks(story).iter().all(|row| read::done(row)),
        };
        closed.then_some("done in Jira")
    }

    pub(crate) fn plan(&self, facts: &FactsOf<'_>, story: &str, nodes: &[Value]) -> Option<Plan> {
        let named = self.named(nodes);
        let facts = FactsOf {
            named: &named,
            ..*facts
        };
        let now = facts.story(story)?;
        let known = facts.known();
        let drawn = Drawing {
            facts: &now,
            before: facts.before,
            known: &known,
            make: false,
        }
        .of(nodes);
        let whys = now
            .pulls
            .iter()
            .filter_map(|pull| facts.why_dev(pull))
            .collect();
        Some(Plan {
            facts: now,
            named,
            drawn,
            whys,
            qa_empty: WordsOwed::qa_empty(nodes),
        })
    }

    pub(crate) fn first(
        &self,
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        rows: &StoryRows,
        facts: &StoryFacts,
        before: Option<&StoryFacts>,
    ) -> Option<Vec<Value>> {
        let first = FirstComment { facts, before };
        if !first.due() {
            return None;
        }
        let empty = HashMap::new();
        let known = FactsOf {
            state_dir: self.state_dir,
            conn,
            shelf,
            rows,
            prs: &empty,
            before: None,
            named: &[],
        }
        .known();
        Drawing {
            facts,
            before: None,
            known: &known,
            make: true,
        }
        .of(&FirstComment::nodes())
    }

    fn missing(
        &self,
        conn: &Db,
        rows: &StoryRows,
        story: &str,
        before: Option<&StoryFacts>,
    ) -> Seen {
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        let prs = Pr::by_ticket_as_on(conn, &shelf, true);
        let facts = FactsOf {
            state_dir: self.state_dir,
            conn,
            shelf: &shelf,
            rows,
            prs: &prs,
            before: None,
            named: &[],
        }
        .story(story);
        match facts.and_then(|facts| self.first(conn, &shelf, rows, &facts, before)) {
            Some(nodes) => Seen::Changed(Outline::of(&[]).changes(&Outline::of(&nodes))),
            None => Seen::Skipped("no status comment of yours".into()),
        }
    }

    fn seen(&self, conn: &Db, board: &dyn TicketBoard, rows: &StoryRows, story: &str) -> Seen {
        if let Some(why) = Self::skip(rows, story) {
            return Seen::Skipped(why.into());
        }
        let Ok(key) = story.parse::<TicketKey>() else {
            return Seen::Skipped("not a ticket key".into());
        };
        let comments = match board.comments(&key) {
            Ok(comments) => comments,
            Err(fail) => return Seen::Skipped(format!("its comments were not read: {fail}")),
        };
        let kept = match KeptLines::read(conn, story) {
            Ok(kept) => kept,
            Err(why) => return Seen::Skipped(format!("its kept lines cannot be read: {why}")),
        };
        let before = kept.as_ref().map(|one| &one.facts);
        let me = rows.data["meId"].as_str().unwrap_or_default();
        let owned = OwnComments::of(conn, me);
        let Some(comment) = owned.status(&comments) else {
            return if owned.nobodys(&comments) {
                self.missing(conn, rows, story, before)
            } else {
                Seen::Skipped("no status comment of yours".into())
            };
        };
        let nodes = comment.body["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        let prs = Pr::by_ticket_as_on(conn, &shelf, true);
        let facts = FactsOf {
            state_dir: self.state_dir,
            conn,
            shelf: &shelf,
            rows,
            prs: &prs,
            before,
            named: &[],
        };
        let Some(plan) = self.plan(&facts, story, &nodes) else {
            return Seen::Skipped("no facts of it".into());
        };
        match plan.drawn {
            None => Seen::Same(Outline::of(&nodes).held("Pull requests")),
            Some(drawn) => {
                let mut lines = Outline::of(&nodes).changes(&Outline::of(&drawn));
                lines.extend(plan.whys.iter().map(|why| format!("  ? {why}")));
                Seen::Changed(lines)
            }
        }
    }

    pub fn preview(&self, conn: &Db, board: &dyn TicketBoard, only: &[&str]) -> Reply {
        let data = Read::kept(conn);
        let mut out: Vec<String> = Vec::new();
        if !Ticket::finishes(self.state_dir) {
            out.push("Finish in Jira is off: the check would draw nothing.".into());
        }
        let (mut same, mut changed, mut skipped) = (0, 0, 0);
        let rows = StoryRows::of(&data);
        for story in Self::stories(&rows.all, only) {
            match self.seen(conn, board, &rows, &story) {
                Seen::Skipped(why) => {
                    skipped += 1;
                    out.push(format!("{story}: skipped, {why}"));
                }
                Seen::Same(lines) => {
                    same += 1;
                    out.push(format!("{story}: unchanged"));
                    out.extend(lines);
                }
                Seen::Changed(lines) => {
                    changed += 1;
                    out.push(format!("{story}: changed"));
                    out.extend(lines);
                }
            }
        }
        out.push(format!(
            "{same} unchanged, {changed} changed, {skipped} skipped"
        ));
        Ok(format!("{}\n", out.join("\n")))
    }
}

#[cfg(test)]
#[path = "tests/drawing.rs"]
mod tests;
