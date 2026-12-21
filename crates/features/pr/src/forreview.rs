use std::collections::HashSet;

use prw_core::cli::Cli;
use prw_store::claimed::Claims;
use prw_store::keep;
use prw_store::store::Db;
use prw_store::story::Story;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::engine::TicketQuestions;
use crate::instructionrow::InstructionRow;
use crate::rules::forreview::{ArchitectSnap, ForReviewRule};

const HEAD: &str = "the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's \"decisions\": agree, doc lag or against (prw-pr-review's \"Decisions\")";

pub struct ForReview<'a> {
    pub ticket: &'a str,
}

impl ForReview<'_> {
    fn made_in(&self, conn: &Db, repo: &str) -> bool {
        let Ok(ticket) = self.ticket.parse::<TicketKey>() else {
            return false;
        };
        let story = Story::of(conn, &ticket).key;
        [ticket, story].iter().any(|key| {
            keep::Keep::on(conn)
                .note_get("ticket-work", key.as_str())
                .ok()
                .flatten()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_some_and(|kept| kept["repo"] == repo)
        })
    }

    fn instructions_for_review(state_dir: &StateDir, repo: &str, cli: Cli) -> Vec<String> {
        InstructionRow::rows(state_dir)
            .iter()
            .filter(|one| {
                InstructionRow::in_step(one, InstructionRow::BUILD)
                    && InstructionRow::reaches(one, repo)
                    && one["reach"] != "story"
            })
            .filter_map(|one| InstructionRow::of(state_dir, one))
            .filter(InstructionRow::present)
            .map(|row| row.words(cli))
            .collect()
    }

    pub fn start_lines(
        &self,
        state_dir: &StateDir,
        conn: &Db,
        repo: &str,
        cli: Cli,
    ) -> Vec<String> {
        if self.ticket.is_empty() {
            return Vec::new();
        }
        let rules = if self.made_in(conn, repo) {
            Self::instructions_for_review(state_dir, repo, cli)
        } else {
            Vec::new()
        };
        let Ok(ticket) = self.ticket.parse::<TicketKey>() else {
            return ForReviewRule::start_lines(&rules, &[]);
        };
        let story = Story::of(conn, &ticket).lines(conn);
        ForReviewRule::start_lines(&rules, &story)
    }

    pub fn decision_lines(&self, conn: &Db) -> Vec<String> {
        let Ok(ticket) = self.ticket.parse::<TicketKey>() else {
            return Vec::new();
        };
        let mut said = Story::of(conn, &ticket).lines(conn);
        if !said.is_empty() {
            said.insert(0, HEAD.into());
        }
        said
    }

    pub fn heads_up(&self, conn: &Db, verdicts: &[Value]) -> Vec<String> {
        let Ok(ticket) = self.ticket.parse::<TicketKey>() else {
            return Vec::new();
        };
        let kept = Story::of(conn, &ticket).standing(conn);
        ForReviewRule::heads_up(&kept, verdicts)
    }

    fn questions(conn: &Db, key: &str) -> Vec<Value> {
        TicketQuestions::get(conn, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
            .unwrap_or_default()
    }

    pub fn ask_architect(
        &self,
        conn: &mut Db,
        pr: &str,
        verdicts: &[Value],
        now: i64,
    ) -> Result<Vec<String>, Failure> {
        let ticket: TicketKey = self.ticket.parse()?;
        let story = Story::of(conn, &ticket);
        let kept = story.standing(conn);
        let mut keys = vec![story.key.to_string()];
        keys.extend(Claims(conn).children(story.key.as_str()));
        let asked: HashSet<String> = keys
            .iter()
            .flat_map(|key| Self::questions(conn, key))
            .filter_map(|one| one["decision"].as_str().map(String::from))
            .collect();
        let existing = Self::questions(conn, ticket.as_str());
        let outcome = ForReviewRule::ask_architect(
            ArchitectSnap {
                pr,
                standing: &kept,
                asked,
                existing,
                now,
            },
            verdicts,
        )?;
        if !outcome.added_ids.is_empty() {
            TicketQuestions::set(
                conn,
                ticket.as_str(),
                &Value::Array(outcome.all_questions).to_string(),
            )?;
        }
        Ok(outcome.added_ids)
    }
}

#[cfg(test)]
#[path = "tests/forreview.rs"]
mod tests;
