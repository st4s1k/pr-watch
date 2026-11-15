//! The sessions of a chat's card, as the chat names them: by role, one line each, and their history from Claude Code's
//! log.
use std::fs;
use std::ops::Deref;

use prw_core::chat::Chat;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_sessions::record::Record;
use serde_json::Value;

use crate::card::Card;

const KINDS: [Kind; 4] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review];
const SHOWN: usize = 800;
const DEFAULT_LAST: usize = 40;
const MOST: usize = 200;

/// One session of a card with the role the chat knows it by.
pub struct Member {
    pub role: String,
    pub record: Record,
}

impl Member {
    fn number_of(record: &Record) -> String {
        record
            .pr
            .parse::<PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string())
    }

    /// A member's role: `fix#<n>`, `review#<n>`, `story`, or `story@<repo>` for a story session after the first.
    fn role_of(record: &Record, stories: usize) -> String {
        match record.kind {
            Kind::Fix => format!("fix#{}", Self::number_of(record)),
            Kind::Review => format!("review#{}", Self::number_of(record)),
            Kind::Plan
            | Kind::Build
            | Kind::Conflict
            | Kind::Check
            | Kind::Chat
            | Kind::Watch
            | Kind::Mine => match record.repo() {
                repo if stories > 1 && !repo.is_empty() => format!("story@{repo}"),
                _ => "story".to_string(),
            },
        }
    }

    /// The state as people say it.
    fn state_word(state: &str) -> &str {
        match state {
            "waits_for_approval" => "waits for approval",
            "starting" => "starting",
            other => other,
        }
    }

    /// The text blocks of one entry of Claude Code's log: a prompt or an answer, no tool output.
    fn texts(entry: &Value) -> Option<(&'static str, String)> {
        let who = match entry["type"].as_str()? {
            "user" => "prompt",
            "assistant" => "answer",
            _ => return None,
        };
        let content = &entry["message"]["content"];
        let text = match content {
            Value::String(text) => text.clone(),
            Value::Array(blocks) => blocks
                .iter()
                .filter(|block| block["type"] == "text")
                .filter_map(|block| block["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            _ => return None,
        };
        let text = text.trim();
        (!text.is_empty()).then(|| (who, text.chars().take(SHOWN).collect()))
    }

    /// The last prompts and answers of the session, from Claude Code's log, live or ended.
    pub fn read(&self, last: Option<usize>) -> String {
        let wanted = last.unwrap_or(DEFAULT_LAST).clamp(1, MOST);
        let Some(path) = prw_usage::units::log_of(&self.record.claude) else {
            return format!("No history is kept for {}.\n", self.record.id);
        };
        let text = fs::read_to_string(path).unwrap_or_default();
        let all: Vec<(&str, String)> = text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter_map(|entry| Self::texts(&entry))
            .collect();
        let from = all.len().saturating_sub(wanted);
        all[from..]
            .iter()
            .map(|(who, text)| format!("{who}: {text}\n"))
            .collect()
    }
}

/// The sessions of one card, newest story session first among the story's.
pub struct Members(Vec<Member>);

impl Deref for Members {
    type Target = [Member];

    fn deref(&self) -> &[Member] {
        &self.0
    }
}

impl Members {
    pub fn of(conn: &Connection, chat: &Chat, card: &Card) -> Self {
        let mut found: Vec<Record> = Record::all(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|record| {
                record.id != chat.session && KINDS.contains(&record.kind) && card.holds(record)
            })
            .collect();
        // a plan that went on as a build shares its conversation: the build stands for both
        let goes_on: Vec<String> = found
            .iter()
            .filter(|one| one.kind == Kind::Build)
            .map(|one| one.claude.clone())
            .collect();
        found.retain(|one| {
            one.kind == Kind::Build || one.claude.is_empty() || !goes_on.contains(&one.claude)
        });
        found.sort_by_key(|record| std::cmp::Reverse(record.began));
        let mut stories = 0;
        Self(
            found
                .into_iter()
                .map(|record| {
                    if !matches!(record.kind, Kind::Fix | Kind::Review) {
                        stories += 1;
                    }
                    let role = Member::role_of(&record, stories);
                    Member { role, record }
                })
                .collect(),
        )
    }

    /// The member a chat means by `who`: a role, `story@<repo>` (also for the newest story session), or a session's
    /// name.
    pub fn find(&self, who: &str) -> Option<&Member> {
        self.iter()
            .find(|one| one.role == who || one.record.id == who)
            .or_else(|| {
                let repo = who.strip_prefix("story@")?;
                self.iter()
                    .find(|one| one.role.starts_with("story") && one.record.repo() == repo)
            })
    }

    /// One line each: role, name, state, its line, since.
    pub fn list(&self) -> String {
        if self.is_empty() {
            return "No session of this card is known.\n".into();
        }
        self.iter()
            .map(|one| {
                let at = one.record.event_at.max(one.record.began);
                format!(
                    "{}  {}  {}  {}  since {}\n",
                    one.role,
                    one.record.id,
                    Member::state_word(&one.record.state),
                    if one.record.now.is_empty() {
                        "-"
                    } else {
                        &one.record.now
                    },
                    prw_core::clock::stamp(at),
                )
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/members.rs"]
mod tests;
