use std::collections::HashSet;

use prw_store::story::Story;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

const RULES: &str = "ticket's rules: your user's rules for this ticket, read only; read them, and the skills they name, before any finding. A finding never asks for what they rule out (a title, a PR state, a layout they set)";
const ARCHITECT: &str = "architect";
const BLOCKS: &str = "The merge: the review says not ready.";
const SHORT: usize = 8;
const HEAD: &str = "the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's \"decisions\": agree, doc lag or against (prw-pr-review's \"Decisions\")";

pub struct ArchitectSnap<'a> {
    pub pr: &'a str,
    pub standing: &'a [Value],
    pub asked: HashSet<String>,
    pub existing: Vec<Value>,
    pub now: i64,
}

pub struct ArchitectOutcome {
    pub added_ids: Vec<String>,
    pub all_questions: Vec<Value>,
}

pub struct ForReviewRule;

impl ForReviewRule {
    pub fn start_lines(rules: &[String], story_lines: &[String]) -> Vec<String> {
        let mut said = Vec::new();
        if !rules.is_empty() {
            said.push(format!("{RULES}:"));
            for rule in rules {
                said.extend(rule.trim().lines().map(|line| format!("  {line}")));
            }
        }
        if !story_lines.is_empty() {
            said.push(HEAD.into());
            said.extend(story_lines.iter().cloned());
        }
        said
    }

    pub fn linked(link: &str) -> bool {
        (link.starts_with("http://") || link.starts_with("https://"))
            && !link.contains(char::is_whitespace)
    }

    pub fn heads_up(standing: &[Value], verdicts: &[Value]) -> Vec<String> {
        verdicts
            .iter()
            .filter(|one| one["verdict"] == "doc lag")
            .filter_map(|verdict| standing.iter().find(|one| one["id"] == verdict["id"]))
            .map(|decision| {
                let said = Story::first(decision["text"].as_str().unwrap_or(""), SHORT);
                format!("architecture not yet updated for {said}")
            })
            .collect()
    }

    pub fn parts(verdict: &Value, decision: &Value, pr: &PrKey) -> Value {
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
        mut snap: ArchitectSnap<'_>,
        verdicts: &[Value],
    ) -> Result<ArchitectOutcome, Failure> {
        let named = snap.pr.parse::<PrKey>()?;
        let mut found = Vec::new();
        for verdict in verdicts.iter().filter(|one| one["verdict"] == "against") {
            let Some(decision) = snap.standing.iter().find(|one| one["id"] == verdict["id"]) else {
                continue;
            };
            let id = decision["id"].as_str().unwrap_or("");
            if !snap.asked.insert(id.to_string()) {
                continue;
            }
            let q_id = format!("q{}", snap.existing.len() + 1);
            let said = Self::parts(verdict, decision, &named);
            snap.existing.push(json!({
                "id": q_id,
                "for": ARCHITECT,
                "blocks": BLOCKS,
                "parts": said,
                "pr": snap.pr,
                "asked": clock::stamp(snap.now),
                "decided": null,
                "decision": id,
            }));
            found.push(q_id);
        }
        Ok(ArchitectOutcome {
            added_ids: found,
            all_questions: snap.existing,
        })
    }
}

#[cfg(test)]
#[path = "tests/forreview.rs"]
mod tests;
