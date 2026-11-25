use std::cmp::Reverse;
use std::ops::Deref;

use prw_core::clock;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_sessions::record::Record;

use crate::card::Card;

const KINDS: [Kind; 4] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review];
const WITH_YOURS: [Kind; 5] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review, Kind::Mine];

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

    /// A member's role: `fix#<n>`, `review#<n>`, `yours`, `story`, or `story@<repo>` for a story session after the first.
    fn role_of(record: &Record, stories: usize) -> String {
        match record.kind {
            Kind::Fix => format!("fix#{}", Self::number_of(record)),
            Kind::Review => format!("review#{}", Self::number_of(record)),
            Kind::Mine => "yours".to_string(),
            Kind::Plan | Kind::Build | Kind::Conflict | Kind::Check | Kind::Chat | Kind::Watch => {
                match record.repo() {
                    repo if stories > 1 && !repo.is_empty() => format!("story@{repo}"),
                    _ => "story".to_string(),
                }
            }
        }
    }

    /// The state as people say it.
    fn state_word(record: &Record) -> &str {
        let state = record.state.as_str();
        if record.kind == Kind::Mine && state != "ended" {
            "running, busy or idle unknown"
        } else if state == "waits_for_approval" {
            "waits for approval"
        } else {
            state
        }
    }

    fn words(&self, text: Option<&str>) -> String {
        let at = self.record.event_at.max(self.record.began);
        let since = format!("since {}", clock::stamp(at));
        [
            Some(self.role.as_str()),
            Some(self.record.id.as_str()),
            Some(Self::state_word(&self.record)),
            text,
            Some(since.as_str()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ")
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
    pub fn of(conn: &Connection, card: &Card) -> Self {
        Self::found(conn, card, &KINDS)
    }

    pub fn with_yours(conn: &Connection, card: &Card) -> Self {
        Self::found(conn, card, &WITH_YOURS)
    }

    fn found(conn: &Connection, card: &Card, kinds: &[Kind]) -> Self {
        let mut found: Vec<Record> = Record::all(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|record| kinds.contains(&record.kind) && card.holds(record))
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
        found.sort_by_key(|record| (record.kind != Kind::Mine, Reverse(record.began)));
        let mut stories = 0;
        Self(
            found
                .into_iter()
                .map(|record| {
                    if !matches!(record.kind, Kind::Fix | Kind::Review | Kind::Mine) {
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
                let now = &one.record.now;
                format!(
                    "{}\n",
                    one.words(Some(if now.is_empty() { "-" } else { now }))
                )
            })
            .collect()
    }

    pub fn states(&self) -> Vec<String> {
        self.iter().map(|one| one.words(None)).collect()
    }
}

#[cfg(test)]
#[path = "tests/members.rs"]
mod tests;
