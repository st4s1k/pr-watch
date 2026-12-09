use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use std::collections::HashMap;

use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_pr::pr::Pr as PrState;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::store::Connection;
use prw_store::{door, keep};
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::statedir::StateDir;

#[derive(Clone, Debug)]
pub struct Pr {
    pub repo: String,
    pub number: PrNumber,
    pub merged: bool,
    pub closed: bool,
}

impl Pr {
    pub(crate) fn merged_at(conn: &Connection, prs: &[Pr]) -> Option<i64> {
        if prs.is_empty() || prs.iter().any(Pr::open) {
            return None;
        }
        prs.iter()
            .filter(|pr| pr.merged)
            .map(|pr| {
                door::Kept::read(conn, PR, &pr.key())
                    .ok()
                    .flatten()
                    .map_or(0, |kept| kept.since)
            })
            .max()
    }

    pub(crate) fn by_ticket_as(conn: &Connection, kept: bool) -> HashMap<String, Vec<Pr>> {
        let mut found: HashMap<String, Vec<Pr>> = HashMap::new();
        for key in keep::Keep::on(conn).picture_keys(PR).unwrap_or_default() {
            let Some(picture) = keep::Keep::on(conn)
                .picture(PR, &key)
                .ok()
                .flatten()
                .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
            else {
                continue;
            };
            if !picture.mine {
                continue;
            }
            let Some(ticket) = picture.ticket else {
                continue;
            };
            let Ok(named) = key.parse::<PrKey>() else {
                continue;
            };
            let state = kept
                .then(|| door::Kept::read(conn, PR, &key).ok().flatten())
                .flatten()
                .map(|kept| kept.state);
            let ended = |word: &str| state.as_deref() == Some(word);
            found.entry(ticket.to_string()).or_default().push(Pr {
                repo: named.repo().into(),
                number: named.number(),
                merged: picture.merged || ended("merged"),
                closed: picture.closed || ended("closed"),
            });
        }
        for prs in found.values_mut() {
            prs.sort_by_key(|pr| (pr.repo.clone(), pr.number));
        }
        found
    }

    pub(crate) fn repos_of<'a>(
        prs: impl Iterator<Item = &'a Pr>,
        changes_code: impl Fn(&Pr) -> bool,
    ) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for pr in prs {
            let counts = pr.open() || (pr.merged && changes_code(pr));
            if counts && !found.contains(&pr.repo) {
                found.push(pr.repo.clone());
            }
        }
        found
    }

    pub(crate) fn short(&self) -> &str {
        self.repo.rsplit('/').next().unwrap_or_default()
    }

    pub fn open(&self) -> bool {
        !self.merged && !self.closed
    }

    pub fn picture(&self, conn: &Connection) -> Option<Picture> {
        let facts = keep::Keep::on(conn)
            .picture(PR, &self.key())
            .ok()
            .flatten()?;
        serde_json::from_str(&facts).ok()
    }

    pub(crate) fn word(&self, conn: &Connection) -> String {
        let table = prw_pr::pr::table();
        door::Kept::read(conn, "pr", &self.key())
            .ok()
            .flatten()
            .and_then(|kept| {
                table
                    .state(&kept.state)
                    .map(|known| crate::rules::moves::lowered(known.word))
            })
            .unwrap_or_default()
    }

    pub fn key(&self) -> String {
        self.repo
            .parse()
            .map_or_else(
                |_| PrKey::empty(self.number),
                |repo| PrKey::new(repo, self.number),
            )
            .to_string()
    }

    pub fn changes_code(&self, state_dir: &StateDir, reads: Option<&dyn GitHost>) -> bool {
        let (Some(watched), Some(reads)) = (
            self.repo
                .parse()
                .ok()
                .and_then(|name| Settings::of(state_dir).repo(&name)),
            reads,
        ) else {
            return false;
        };
        reads.files(&watched, self.number).is_ok_and(|files| {
            files.iter().any(|file| {
                !(std::path::Path::new(file)
                    .extension()
                    .is_some_and(|e| e == "md" || e == "txt")
                    || file.starts_with("docs/"))
            })
        })
    }

    pub(crate) fn leave_fixing(
        &self,
        ctx: &mut Ctx,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        jira: Option<&dyn TicketBoard>,
        why: &str,
    ) {
        let named = self.key();
        let Ok(Some(card)) = PullRequest::read(ctx, &named) else {
            return;
        };
        if !card.is_fixing() {
            return;
        }
        let _ = card.enter(ctx, PrState::YourCall, Who::App, why);
        for session in Record::live(ctx.conn).unwrap_or_default() {
            if session.pr == named && session.kind == Kind::Fix {
                let _ = prw_sessions::end::End::of(ctx.state_dir, sessions, programs, jira)
                    .close(ctx.conn, &session);
            }
        }
    }

    pub(crate) fn back_to_fixing(&self, ctx: &mut Ctx, why: &str) {
        let Ok(Some(card)) = PullRequest::read(ctx, &self.key()) else {
            return;
        };
        if card.is_your_call() && card.kept().why == why {
            let _ = card.fix_again(ctx, Who::App, "you gave the ticket back");
        }
    }

    pub fn by_ticket(conn: &Connection) -> HashMap<String, Vec<Pr>> {
        Self::by_ticket_as(conn, true)
    }

    pub fn teammate(conn: &Connection, key: &str) -> Option<(Pr, String)> {
        let mut found: Vec<(Pr, String)> = keep::Keep::on(conn)
            .picture_keys(PR)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| {
                let facts = keep::Keep::on(conn).picture(PR, &id).ok().flatten()?;
                let picture = serde_json::from_str::<Picture>(&facts).ok()?;
                if picture.mine
                    || picture
                        .ticket
                        .as_ref()
                        .is_none_or(|ticket| ticket.as_str() != key)
                    || picture.merged
                    || picture.closed
                {
                    return None;
                }
                let named: PrKey = id.parse().ok()?;
                let pr = Self {
                    repo: named.repo().into(),
                    number: named.number(),
                    merged: false,
                    closed: false,
                };
                Some((pr, picture.author))
            })
            .collect();
        found.sort_by_key(|(pr, _)| (pr.repo.clone(), pr.number));
        found.into_iter().next()
    }

    pub fn delivered(conn: &Connection, key: &str) -> bool {
        Self::by_ticket(conn)
            .get(key)
            .is_some_and(|prs| prs.iter().any(|pr| pr.merged))
            || keep::Keep::on(conn)
                .note_get(MERGED_NOTE, key)
                .ok()
                .flatten()
                .is_some()
    }

    pub fn merged_number(conn: &Connection, key: &str) -> String {
        Self::by_ticket(conn)
            .get(key)
            .and_then(|found| {
                found
                    .iter()
                    .rev()
                    .find(|pr| pr.merged)
                    .map(|pr| pr.number.to_string())
            })
            .unwrap_or_default()
    }

    pub fn merged_branch(conn: &Connection, key: &str) -> Option<String> {
        let by_ticket = Self::by_ticket(conn);
        let last = by_ticket.get(key)?.iter().rev().find(|pr| pr.merged)?;
        last.picture(conn)
            .map(|picture| picture.branch)
            .filter(|branch| !branch.is_empty())
    }

    pub fn has_any(conn: &Connection, key: &str) -> bool {
        Self::by_ticket(conn)
            .get(key)
            .is_some_and(|prs| !prs.is_empty())
            || Self::delivered(conn, key)
    }
}

pub fn open(prs: &[Pr]) -> Option<&Pr> {
    prs.iter().find(|pr| pr.open())
}

pub fn shown(prs: &[Pr]) -> Option<&Pr> {
    open(prs).or(prs.first())
}

#[cfg(test)]
#[path = "tests/prs.rs"]
mod tests;
