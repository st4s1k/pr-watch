use std::cmp::Reverse;
use std::fmt::Write as _;
use std::ops::Deref;

use prw_core::clock;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use serde_json::{json, Value};

use crate::card::Card;
use crate::origin::Origin;

const KINDS: [Kind; 4] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review];
const WITH_YOURS: [Kind; 5] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review, Kind::Mine];

#[derive(Clone)]
pub struct Member {
    pub role: String,
    pub record: Record,
}

impl Member {
    pub fn by_id(conn: &Connection, id: &str) -> Option<Self> {
        let record = Record::get(conn, id).ok().flatten()?;
        Some(Self {
            role: id.to_string(),
            record,
        })
    }

    fn number_of(record: &Record) -> String {
        record
            .pr
            .parse::<PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string())
    }

    fn role_of(record: &Record, stories: usize) -> String {
        match record.kind {
            Kind::Fix => format!("fix#{}", Self::number_of(record)),
            Kind::Review => format!("review#{}", Self::number_of(record)),
            Kind::Mine => "yours".to_string(),
            Kind::Plan
            | Kind::Build
            | Kind::Local
            | Kind::Conflict
            | Kind::Check
            | Kind::Chat
            | Kind::Watch => match record.repo() {
                repo if stories > 1 && !repo.is_empty() => format!("story@{repo}"),
                _ => "story".to_string(),
            },
        }
    }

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

    pub fn find(&self, who: &str) -> Option<&Member> {
        self.iter()
            .find(|one| one.role == who || one.record.id == who)
            .or_else(|| {
                let repo = who.strip_prefix("story@")?;
                self.iter()
                    .find(|one| one.role.starts_with("story") && one.record.repo() == repo)
            })
    }

    pub fn list(&self) -> String {
        if self.is_empty() {
            return "No session of this card is known.\n".into();
        }
        self.iter().fold(String::new(), |mut out, one| {
            let now = &one.record.now;
            let _ = writeln!(
                out,
                "{}",
                one.words(Some(if now.is_empty() { "-" } else { now }))
            );
            out
        })
    }

    pub fn states(&self) -> Vec<String> {
        self.iter().map(|one| one.words(None)).collect()
    }

    pub fn states_holding(&self, holder: Option<&Listed>) -> Vec<String> {
        let mut lines = self.states();
        lines.extend(holder.map(|one| {
            format!(
                "yours, started outside PR Watch  {}  holds the ticket  in {}",
                Owner::called(one),
                one.folder
            )
        }));
        lines
    }

    pub fn heads(&self, conn: &Connection, listed: &[Listed]) -> Vec<Value> {
        self.iter()
            .map(|one| {
                let record = &one.record;
                let running = listed
                    .iter()
                    .find(|seen| !record.claude.is_empty() && seen.session == record.claude);
                let since = record.event_at.max(record.began);
                let branch = Origin::kept_work(conn, &record.key)["branch"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                json!({
                    "name": record.id,
                    "role": one.role,
                    "yours": record.kind == Kind::Mine,
                    "live": running.is_some(),
                    "busy": running.is_some_and(|seen| seen.busy),
                    "updated": running.map_or(since, |seen| seen.updated),
                    "state": Member::state_word(record),
                    "since": since,
                    "branch": branch,
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/members.rs"]
mod tests;
