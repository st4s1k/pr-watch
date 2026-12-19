use std::collections::HashSet;
use std::path::PathBuf;

use prw_core::cli::Cli;
use prw_store::claimed::Claims;
use prw_store::keep;
use prw_store::store::Db;
use prw_store::story::Story;
use prw_types::computer::Computer;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::engine::TicketQuestions;
use crate::rules::forreview::{ArchitectSnap, ForReviewRule};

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
