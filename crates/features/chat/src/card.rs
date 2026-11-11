//! The sessions of a chat's card, by role: `story`, `story@<repo>`, `fix#<PR>`, `review#<PR>`. A chat names a session by
//! its role, not its id, so a Resume (a new id) changes nothing for it. Its own session is never one of them, and
//! neither are your own sessions.
use std::fs;

use prw_core::chat::Chat;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_sessions::record::{self, Record};
use serde_json::Value;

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

const KINDS: [Kind; 4] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review];

fn on_card(record: &Record, card: &Card) -> bool {
    card.ids.contains(&record.id)
        || (!record.key.is_empty() && card.keys.contains(&record.key))
        || (!record.pr.is_empty() && card.prs.contains(&record.pr))
}

fn number_of(record: &Record) -> String {
    record
        .pr
        .parse::<PrKey>()
        .map_or(String::new(), |pr| pr.number().to_string())
}

/// A member's role: `fix#<n>`, `review#<n>`, `story`, or `story@<repo>` for a story session after the first.
fn role(record: &Record, stories: usize) -> String {
    match record.kind {
        Kind::Fix => format!("fix#{}", number_of(record)),
        Kind::Review => format!("review#{}", number_of(record)),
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

/// The card's sessions, newest story session first among the story's.
pub fn members(conn: &Connection, chat: &Chat, card: &Card) -> Vec<Member> {
    let mut found: Vec<Record> = record::all(conn)
        .unwrap_or_default()
        .into_iter()
        .filter(|record| {
            record.id != chat.session && KINDS.contains(&record.kind) && on_card(record, card)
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
    found
        .into_iter()
        .map(|record| {
            if !matches!(record.kind, Kind::Fix | Kind::Review) {
                stories += 1;
            }
            let role = role(&record, stories);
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
                .find(|one| one.role.starts_with("story") && one.record.repo() == repo)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn story(id: &str) -> Record {
        Record {
            id: id.into(),
            kind: Kind::Build,
            key: "API-5121".into(),
            folder: "/s/checkouts/tickets/trading-API-5121".into(),
            ..Record::default()
        }
    }

    #[test]
    fn a_second_story_session_is_named_by_its_repo_from_its_record() {
        assert_eq!(role(&story("API-5121-trading-build"), 2), "story@trading");
        assert_eq!(role(&story("plan-API-5121-trading"), 2), "story@trading");
    }

    #[test]
    fn the_first_story_session_is_the_story() {
        assert_eq!(role(&story("API-5121-trading-build"), 1), "story");
    }
}
