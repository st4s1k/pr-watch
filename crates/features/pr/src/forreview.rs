use std::collections::HashSet;
use std::path::PathBuf;

use prw_core::cli::Cli;
use prw_store::claimed::Claims;
use prw_store::keep;
use prw_store::store::Db;
use prw_store::story::Story;
use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::engine::TicketQuestions;

const RULES: &str = "ticket's rules: your user's rules for this ticket, read only; read them, and the skills they name, before any finding. A finding never asks for what they rule out (a title, a PR state, a layout they set)";
const ARCHITECT: &str = "architect";
const BLOCKS: &str = "The merge: the review says not ready.";
const SHORT: usize = 8;
const HEAD: &str = "the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's \"decisions\": agree, doc lag or against (prw-pr-review's \"Decisions\")";

#[derive(Clone, Copy)]
enum RuleKind {
    File,
    Skill,
    Text,
}

impl RuleKind {
    fn parse(item: &Value) -> Option<Self> {
        if item["kind"] == "file" {
            Some(Self::File)
        } else if item["kind"] == "skill" {
            Some(Self::Skill)
        } else if item["kind"] == "text" {
            Some(Self::Text)
        } else {
            None
        }
    }
}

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

    fn skill_file(name: &str) -> Option<PathBuf> {
        Some(
            Computer::user_dir()?
                .join(".claude/skills")
                .join(name)
                .join("SKILL.md"),
        )
    }

    fn expanded(value: &str) -> PathBuf {
        if let (Some(rest), Some(home)) = (value.strip_prefix("~/"), Computer::user_dir()) {
            home.join(rest)
        } else {
            PathBuf::from(value)
        }
    }

    fn present(state_dir: &StateDir, item: &Value, kind: RuleKind) -> bool {
        let value = item["value"].as_str().unwrap_or("");
        match kind {
            RuleKind::File => Self::expanded(value).is_file(),
            RuleKind::Skill => Self::skill_file(value).is_some_and(|file| file.is_file()),
            RuleKind::Text => state_dir
                .join("instructions")
                .join(format!("{value}.md"))
                .is_file(),
        }
    }

    fn words_of(state_dir: &StateDir, item: &Value, kind: RuleKind, cli: Cli) -> String {
        let value = item["value"].as_str().unwrap_or("");
        match kind {
            RuleKind::File => std::fs::read_to_string(Self::expanded(value)).unwrap_or_default(),
            RuleKind::Skill => {
                if cli.has_skill_tool() {
                    format!("- Open the skill {value} with the Skill tool: its rules apply.")
                } else {
                    format!("- Read the skill {value}'s file: its rules apply.")
                }
            }
            RuleKind::Text => {
                std::fs::read_to_string(state_dir.join("instructions").join(format!("{value}.md")))
                    .unwrap_or_default()
            }
        }
    }

    fn instructions_for_review(state_dir: &StateDir, repo: &str, cli: Cli) -> Vec<String> {
        let list = state_dir.join("instructions").join("list.json");
        std::fs::read_to_string(list)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|parsed| parsed["items"].as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|one| Some((RuleKind::parse(&one)?, one)))
            .filter(|(_, one)| {
                one["where"].as_str().unwrap_or("").is_empty() || one["where"] == repo
            })
            .filter(|(kind, one)| Self::present(state_dir, one, *kind) && one["reach"] != "story")
            .map(|(kind, one)| Self::words_of(state_dir, &one, kind, cli))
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
        verdicts
            .iter()
            .filter(|one| one["verdict"] == "doc lag")
            .filter_map(|verdict| kept.iter().find(|one| one["id"] == verdict["id"]))
            .map(|decision| {
                let said = Story::first(decision["text"].as_str().unwrap_or(""), SHORT);
                format!("architecture not yet updated for {said}")
            })
            .collect()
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
        let named = pr.parse::<PrKey>()?;
        let story = Story::of(conn, &ticket);
        let kept = story.standing(conn);
        let mut keys = vec![story.key.to_string()];
        keys.extend(Claims(conn).children(story.key.as_str()));
        let mut asked: HashSet<String> = keys
            .iter()
            .flat_map(|key| Self::questions(conn, key))
            .filter_map(|one| one["decision"].as_str().map(String::from))
            .collect();
        let mut all = Self::questions(conn, ticket.as_str());
        let mut found = Vec::new();
        for verdict in verdicts.iter().filter(|one| one["verdict"] == "against") {
            let Some(decision) = kept.iter().find(|one| one["id"] == verdict["id"]) else {
                continue;
            };
            let id = decision["id"].as_str().unwrap_or("");
            if !asked.insert(id.to_string()) {
                continue;
            }
            let q_id = format!("q{}", all.len() + 1);
            let said = Self::parts(verdict, decision, &named);
            all.push(json!({
                "id": q_id,
                "for": ARCHITECT,
                "blocks": BLOCKS,
                "parts": said,
                "pr": pr,
                "asked": clock::stamp(now),
                "decided": null,
                "decision": id,
            }));
            found.push(q_id);
        }
        if !found.is_empty() {
            TicketQuestions::set(conn, ticket.as_str(), &Value::Array(all).to_string())?;
        }
        Ok(found)
    }
}
