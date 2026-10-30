//! The sessions of a chat's card, by role: `story`, `story@<repo>`, `fix#<PR>`, `review#<PR>`. A chat names a session by
//! its role, not its id, so a Resume (a new id) changes nothing for it. Its own session is never one of them, and
//! neither are your own sessions.
use std::fs;

use prw_core::store::Connection;
use prw_sessions::record::{self, Record};
use serde_json::Value;

use crate::store::Chat;

/// What the card is made of, given by the use: the tickets whose sessions are the story's, the PRs whose fix and review
/// sessions are the card's, and the sessions it names itself.
#[derive(Default)]
pub struct Card {
    pub keys: Vec<String>,
    pub prs: Vec<String>,
    pub ids: Vec<String>,
}

pub struct Member {
    pub role: String,
    pub record: Record,
}

const KINDS: [&str; 4] = ["plan", "build", "fix", "review"];

fn on_card(record: &Record, card: &Card) -> bool {
    card.ids.contains(&record.id)
        || (!record.key.is_empty() && card.keys.contains(&record.key))
        || (!record.pr.is_empty() && card.prs.contains(&record.pr))
}

/// The repo of a story session, from its id: `<kind>-<KEY>-<repo>`.
fn repo_of(record: &Record) -> String {
    let rest = record
        .id
        .strip_prefix("plan-")
        .or_else(|| record.id.strip_prefix("build-"))
        .unwrap_or(&record.id);
    rest.strip_prefix(&format!("{}-", record.key))
        .unwrap_or("")
        .to_string()
}

fn number_of(record: &Record) -> &str {
    record.pr.rsplit('#').next().unwrap_or("")
}

/// The card's sessions, newest story session first among the story's.
pub fn members(conn: &Connection, chat: &Chat, card: &Card) -> Vec<Member> {
    let mut found: Vec<Record> = record::all(conn)
        .unwrap_or_default()
        .into_iter()
        .filter(|record| {
            record.id != chat.session
                && KINDS.contains(&record.kind.as_str())
                && on_card(record, card)
        })
        .collect();
    found.sort_by_key(|record| std::cmp::Reverse(record.began));
    let mut stories = 0;
    found
        .into_iter()
        .map(|record| {
            let role = match record.kind.as_str() {
                "fix" => format!("fix#{}", number_of(&record)),
                "review" => format!("review#{}", number_of(&record)),
                _ => {
                    stories += 1;
                    match (stories, repo_of(&record)) {
                        (1, _) => "story".to_string(),
                        (_, repo) if repo.is_empty() => "story".to_string(),
                        (_, repo) => format!("story@{repo}"),
                    }
                }
            };
            Member { role, record }
        })
        .collect()
}

/// The member a chat means by `who`: a role, `story@<repo>` (also for the newest story session), or a session's name.
pub fn find<'a>(members: &'a [Member], who: &str) -> Option<&'a Member> {
    members
        .iter()
        .find(|one| one.role == who || one.record.id == who)
        .or_else(|| {
            let repo = who.strip_prefix("story@")?;
            members
                .iter()
                .find(|one| one.role.starts_with("story") && repo_of(&one.record) == repo)
        })
}

/// The state as people say it.
pub fn state_word(state: &str) -> &str {
    match state {
        "waits_for_approval" => "waits for approval",
        "starting" => "starting",
        other => other,
    }
}

/// One line each: role, name, state, its line, since.
pub fn list(members: &[Member]) -> String {
    if members.is_empty() {
        return "No session of this card is known.\n".into();
    }
    members
        .iter()
        .map(|one| {
            let at = one.record.event_at.max(one.record.began);
            format!(
                "{}  {}  {}  {}  since {}\n",
                one.role,
                one.record.id,
                state_word(&one.record.state),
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

const SHOWN: usize = 800;
const DEFAULT_LAST: usize = 40;
const MOST: usize = 200;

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
pub fn read(member: &Member, last: Option<usize>) -> String {
    let wanted = last.unwrap_or(DEFAULT_LAST).clamp(1, MOST);
    let Some(path) = prw_usage::units::log_of(&member.record.claude) else {
        return format!("No history is kept for {}.\n", member.record.id);
    };
    let text = fs::read_to_string(path).unwrap_or_default();
    let all: Vec<(&str, String)> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|entry| texts(&entry))
        .collect();
    let from = all.len().saturating_sub(wanted);
    all[from..]
        .iter()
        .map(|(who, text)| format!("{who}: {text}\n"))
        .collect()
}
