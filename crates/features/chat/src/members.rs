use std::cmp::Reverse;
use std::fmt::Write as _;
use std::ops::Deref;

use prw_core::session::Kind;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;

use crate::card::Card;

const WITH_YOURS: [Kind; 5] = [Kind::Plan, Kind::Build, Kind::Fix, Kind::Review, Kind::Mine];

#[derive(Clone)]
pub struct Member {
    pub role: String,
    pub record: Record,
}

impl Member {
    pub fn by_id(conn: &Db, id: &str) -> Result<Option<Self>, Failure> {
        let Ok(sid) = id.parse() else {
            return Ok(None);
        };
        let record = Record::get(conn, &sid).map_err(|why| Self::unread(&why))?;
        Ok(record.map(|record| Self {
            role: id.to_string(),
            record,
        }))
    }

    fn unread(why: &prw_sessions::Error) -> Failure {
        usage(format!("the sessions could not be read: {why}")).as_store()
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
    pub fn with_yours(conn: &Db, card: &Card) -> Result<Self, Failure> {
        Self::found(conn, card, &WITH_YOURS)
    }

    fn found(conn: &Db, card: &Card, kinds: &[Kind]) -> Result<Self, Failure> {
        let mut found = Record::all_that(
            conn,
            |one| kinds.contains(&one.kind) && card.holds(one.id.as_str(), Some(&one.key), &one.pr),
            |row| {
                row.kind.is_none_or(|kind| kinds.contains(&kind))
                    && card.holds(&row.id, row.key.as_ref(), &row.pr)
            },
        )
        .map_err(|why| Member::unread(&why))?;
        let goes_on: Vec<_> = found
            .iter()
            .filter(|one| one.kind == Kind::Build)
            .filter_map(|one| one.conversation.clone())
            .collect();
        found.retain(|one| {
            one.kind == Kind::Build
                || one
                    .conversation
                    .as_ref()
                    .is_none_or(|conv| !goes_on.contains(conv))
        });
        found.sort_by_key(|record| (record.kind != Kind::Mine, Reverse(record.began)));
        let mut stories = 0;
        Ok(Self(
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
        ))
    }

    pub fn find(&self, who: &str) -> Option<&Member> {
        self.iter()
            .find(|one| one.role == who || one.record.id.as_str() == who)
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
}

#[cfg(test)]
#[path = "tests/members.rs"]
mod tests;
