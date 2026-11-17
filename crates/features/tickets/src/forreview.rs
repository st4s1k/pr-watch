//! What a private review of your PR reads of its ticket: your instructions of the session that made it (bin/tickets/
//! rules.py is the reference) and the story's decisions. Both are words in the review's start, read
//! only: the review reads them before any finding and never raises what they rule out.
//!
//! The review reads each decision that no later one settles, and gives each a verdict in its findings file's
//! `decisions`: "agree", "doc lag" or "against". An "against" is asked of the architect once per decision, on the
//! PR's ticket; the architect's answer is a new decision that settles the old one (`Others::answer`).

use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;
use serde_json::{json, Value};
use std::collections::HashSet;

use crate::instructions::Instructions;
use crate::others::Others;
use crate::question::{NewQuestion, Question};
use crate::work::Work;
use crate::Error;

const RULES: &str = "ticket's rules: your user's rules for this ticket, read only; read them, and the skills they name, before any finding. A finding never asks for what they rule out (a title, a PR state, a layout they set)";

/// The role a decision's question goes to.
const ARCHITECT: &str = "architect";
/// What the question blocks: the card's "Waits for a decision" point reads it.
const BLOCKS: &str = "The merge: the review says not ready.";
/// Words of each side in the question's title: one sentence of 25 at most.
const SHORT: usize = 8;
const HEAD: &str = "the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's \"decisions\": agree, doc lag or against (prw-pr-review's \"Decisions\")";

/// What a private review of the PR of `ticket` reads of it.
pub struct ForReview<'a> {
    pub ticket: &'a str,
}

impl ForReview<'_> {
    /// True when PR Watch's session worked on `ticket` (or on its story, building its subtasks) in `repo`.
    fn made_in(&self, conn: &Connection, repo: &str) -> bool {
        [self.ticket.to_string(), Story::of(conn, self.ticket).key]
            .iter()
            .any(|key| Work::of(conn, key).is_some_and(|work| work.repo == repo))
    }

    /// The start lines of a private review of a PR of `ticket` in `repo`: your rules (only when PR Watch's session on the
    /// ticket made the PR, in that repo, and you have rules for it), then the story's decisions. None without a ticket.
    pub fn start_lines(&self, state_dir: &StateDir, conn: &Connection, repo: &str) -> Vec<String> {
        if self.ticket.is_empty() {
            return Vec::new();
        }
        let rules = if self.made_in(conn, repo) {
            Instructions { state_dir }.for_review(repo)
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

    /// The first line of a text, cut at its first sentence and at `words` words, its end stop gone.
    fn first(text: &str, words: usize) -> String {
        let line = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("");
        let end = line
            .char_indices()
            .zip(line.chars().skip(1))
            .find(|((_, one), next)| ".!?".contains(*one) && next.is_whitespace())
            .map_or(line.len(), |((at, one), _)| at + one.len_utf8());
        let cut: Vec<&str> = line[..end].split_whitespace().take(words).collect();
        cut.join(" ").trim_end_matches(['.', '!', '?']).to_string()
    }

    /// The private review's start lines for the story's decisions: the head, then each decision with its whole text; none
    /// without a decision.
    pub fn decision_lines(&self, conn: &Connection) -> Vec<String> {
        let found = Story::of(conn, self.ticket).standing(conn);
        let mut said = Vec::new();
        for one in &found {
            let text = one["text"].as_str().unwrap_or("");
            let at = one["at"].as_str().unwrap_or("");
            said.push(format!(
                "decision {} of {} ({}): {}.",
                one["id"].as_str().unwrap_or(""),
                &at[..at.len().min(10)],
                one["link"].as_str().unwrap_or(""),
                Self::first(text, 20),
            ));
            said.extend(text.lines().map(|line| format!("  {line}")));
        }
        if !said.is_empty() {
            said.insert(0, HEAD.into());
        }
        said
    }

    /// The architect's question about one decision: what the architecture says now against what the thread agreed.
    fn parts(verdict: &Value, decision: &Value, pr: &PrKey) -> Value {
        let says = Self::first(verdict["says"].as_str().unwrap_or(""), 20);
        let agreed = Self::first(decision["text"].as_str().unwrap_or(""), 20);
        let link = verdict["link"]
            .as_str()
            .map(str::trim)
            .filter(|link| Self::linked(link));
        let link = link.unwrap_or_else(|| decision["link"].as_str().unwrap_or(""));
        let at = decision["at"].as_str().unwrap_or("");
        json!({
            "title": format!("Architecture now says {}, the thread agreed {}: which holds?",
                Self::first(&says, SHORT), Self::first(&agreed, SHORT)),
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

    /// Each "against" verdict of the review of PR `pr` (`<repo>#<number>`) of ticket `ticket`, asked of the architect on
    /// the ticket, once per decision: the ids of the questions asked now.
    pub fn ask_architect(
        &self,
        conn: &mut Connection,
        pr: &str,
        verdicts: &[Value],
        now: i64,
    ) -> Result<Vec<String>, Error> {
        let ticket = self.ticket;
        let named = pr.parse::<PrKey>()?;
        let story = Story::of(conn, ticket);
        let kept = story.standing(conn);
        let (keys, _) = Others { key: &story.key }.card(conn);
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
                ticket,
                &NewQuestion {
                    role: ARCHITECT,
                    blocks: BLOCKS,
                    parts: &said,
                    pr: Some(pr),
                    decision: Some(id),
                },
                now,
            )?);
        }
        Ok(found)
    }
}
