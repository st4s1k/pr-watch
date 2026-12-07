use prw_core::cli::Cli;
use prw_store::store::Connection;
use prw_store::story::Story;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::HashSet;

use crate::instructions::Instructions;
use crate::others::Others;
use crate::question::{NewQuestion, Question};
use crate::work::Work;
use crate::Error;

const RULES: &str = "ticket's rules: your user's rules for this ticket, read only; read them, and the skills they name, before any finding. A finding never asks for what they rule out (a title, a PR state, a layout they set)";

const ARCHITECT: &str = "architect";
const BLOCKS: &str = "The merge: the review says not ready.";
const SHORT: usize = 8;
const HEAD: &str = "the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's \"decisions\": agree, doc lag or against (prw-pr-review's \"Decisions\")";

pub struct ForReview<'a> {
    pub ticket: &'a str,
}

impl ForReview<'_> {
    fn made_in(&self, conn: &Connection, repo: &str) -> bool {
        let Ok(ticket) = self.ticket.parse::<prw_types::TicketKey>() else {
            return false;
        };
        let story = Story::of(conn, &ticket).key;
        [ticket, story]
            .iter()
            .any(|key| Work::of(conn, key.as_str()).is_some_and(|work| work.repo == repo))
    }

    pub fn start_lines(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        repo: &str,
        cli: Cli,
    ) -> Vec<String> {
        if self.ticket.is_empty() {
            return Vec::new();
        }
        let rules = if self.made_in(conn, repo) {
            Instructions { state_dir }.for_review(repo, cli)
        } else {
            Vec::new()
        };
        let mut said = Vec::new();
        if !rules.is_empty() {
            said.push(format!("{RULES}:"));
            for rule in rules {
                said.extend(rule.trim().lines().map(|line| format!("  {line}")));
            }
        }
        said.extend(self.decision_lines(conn));
        said
    }

    fn linked(link: &str) -> bool {
        (link.starts_with("http://") || link.starts_with("https://"))
            && !link.contains(char::is_whitespace)
    }

    pub fn decision_lines(&self, conn: &Connection) -> Vec<String> {
        let Ok(ticket) = self.ticket.parse::<prw_types::TicketKey>() else {
            return Vec::new();
        };
        let mut said = Story::of(conn, &ticket).lines(conn);
        if !said.is_empty() {
            said.insert(0, HEAD.into());
        }
        said
    }

    fn parts(verdict: &Value, decision: &Value, pr: &PrKey) -> Value {
        let says = Story::first(verdict["says"].as_str().unwrap_or(""), 20);
        let agreed = Story::first(decision["text"].as_str().unwrap_or(""), 20);
        let link = verdict["link"]
            .as_str()
            .map(str::trim)
            .filter(|link| Self::linked(link));
        let link = link.unwrap_or_else(|| decision["link"].as_str().unwrap_or(""));
        let at = decision["at"].as_str().unwrap_or("");
        json!({
            "title": format!("Architecture now says {}, the thread agreed {}: which holds?",
                Story::first(&says, SHORT), Story::first(&agreed, SHORT)),
            "why": "The architecture changed after the decision, and the two disagree.",
            "case": format!("PR #{} in {} follows the decision of {}.", pr.number(), pr.repo(), &at[..at.len().min(10)]),
            "rules": [
                {"name": "The architecture now", "link": link, "says": format!("{says}.")},
                {"name": format!("Decision {}", decision["id"].as_str().unwrap_or("")),
                    "link": decision["link"], "says": format!("{agreed}.")},
            ],
            "today": "The code follows the decision.",
            "choices": ["The decision holds: the architecture is updated.", "The architecture holds: the PR changes."],
            "pick": "a", "pickWhy": "the PR follows it today.",
            "checked": "The story's decisions and the architecture at its newest commit.",
        })
    }

    pub fn ask_architect(
        &self,
        conn: &mut Connection,
        pr: &str,
        verdicts: &[Value],
        now: i64,
    ) -> Result<Vec<String>, Error> {
        let ticket: prw_types::TicketKey = self
            .ticket
            .parse()
            .map_err(|_| Error::NoJiraKey(self.ticket.to_string()))?;
        let named = pr.parse::<PrKey>()?;
        let story = Story::of(conn, &ticket);
        let kept = story.standing(conn);
        let (keys, _) = Others {
            key: story.key.as_str(),
        }
        .card(conn);
        let mut asked: HashSet<String> = keys
            .iter()
            .flat_map(|key| Question::all(conn, key))
            .filter_map(|one| one["decision"].as_str().map(String::from))
            .collect();
        let mut found = Vec::new();
        for verdict in verdicts.iter().filter(|one| one["verdict"] == "against") {
            let Some(decision) = kept.iter().find(|one| one["id"] == verdict["id"]) else {
                continue;
            };
            let id = decision["id"].as_str().unwrap_or("");
            if !asked.insert(id.to_string()) {
                continue;
            }
            let said = Self::parts(verdict, decision, &named);
            found.push(Question::add(
                conn,
                ticket.as_str(),
                &NewQuestion {
                    role: ARCHITECT,
                    blocks: BLOCKS,
                    parts: &said,
                    pr: Some(pr),
                    decision: Some(id),
                    note: false,
                },
                now,
            )?);
        }
        Ok(found)
    }
}
