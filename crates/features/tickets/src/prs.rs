//! The PRs of each ticket, from the pictures the check kept: yours that name the ticket, in repo and number order; and
//! a teammate's open one that names it.
use prw_core::config::Settings;
use std::collections::HashMap;

use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::{door, keep};
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_pr::pr::Pr as PrState;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;

/// One PR of a ticket.
#[derive(Clone, Debug)]
pub struct Pr {
    pub repo: String,
    pub number: String,
    pub merged: bool,
    pub closed: bool,
}

impl Pr {
    /// The time the last of `prs` merged, when every PR is over and one merged; none otherwise.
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

    /// {ticket: its PRs}; `kept` counts the kept state of a PR too, `false` reads the pictures only.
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
            if !picture.mine || picture.ticket.is_empty() {
                continue;
            }
            let Ok(named) = key.parse::<PrKey>() else {
                continue;
            };
            // PR Watch's own merge moves the state and leaves the picture as it was read: the kept state counts too
            let state = kept
                .then(|| door::Kept::read(conn, PR, &key).ok().flatten())
                .flatten()
                .map(|kept| kept.state);
            let ended = |word: &str| state.as_deref() == Some(word);
            found.entry(picture.ticket).or_default().push(Pr {
                repo: named.repo().into(),
                number: named.number().to_string(),
                merged: picture.merged || ended("merged"),
                closed: picture.closed || ended("closed"),
            });
        }
        for prs in found.values_mut() {
            prs.sort_by_key(|pr| (pr.repo.clone(), pr.number.parse::<u64>().unwrap_or(0)));
        }
        found
    }

    /// The repos of `prs`, each once: an open PR counts, a merged one when `changes_code` says it did; a closed one never.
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

    pub fn open(&self) -> bool {
        !self.merged && !self.closed
    }

    /// The picture of the PR the last check kept, none before the first.
    pub fn picture(&self, conn: &Connection) -> Option<Picture> {
        let facts = keep::Keep::on(conn)
            .picture(PR, &self.key())
            .ok()
            .flatten()?;
        serde_json::from_str(&facts).ok()
    }

    /// The state word of the PR as a row's line says it: "in review", "waits for GitHub".
    pub(crate) fn word(&self, conn: &Connection) -> String {
        let table = prw_pr::pr::table();
        door::Kept::read(conn, "pr", &self.key())
            .ok()
            .flatten()
            .and_then(|kept| {
                table
                    .state(&kept.state)
                    .map(|known| crate::moves::lowered(known.word))
            })
            .unwrap_or_default()
    }

    /// `<repo>#<number>`, the key the PR's state is kept under.
    pub fn key(&self) -> String {
        PrKey::new(&self.repo, self.number.parse().unwrap_or(0)).to_string()
    }

    /// True when the PR changed a file that is not documentation; gh failing says no.
    pub fn changes_code(&self, state_dir: &StateDir) -> bool {
        let (Some(watched), Ok(github), Ok(number)) = (
            Settings::of(state_dir).repo(&self.repo),
            Github::find(),
            self.number.parse::<u64>(),
        ) else {
            return false;
        };
        github.pr(&watched, number).files().is_ok_and(|files| {
            files.iter().any(|file| {
                !(file.ends_with(".md") || file.starts_with("docs/") || file.ends_with(".txt"))
            })
        })
    }

    /// A claim took this PR's ticket: a card in Fixing moves to Your call, naming `why`, and its fix session ends. A
    /// card whose fix session is gone would stay in Fixing with no owner. This move reads nothing before Your call
    /// (`prw_push::yourcall`): a claim is the owner's own press, and the fix session ends here, so a read would only
    /// find it alive and keep the card in Fixing.
    pub(crate) fn leave_fixing(&self, ctx: &mut Ctx, why: &str) {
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
                let _ = prw_sessions::end::End::of(ctx.state_dir).close(ctx.conn, &session);
            }
        }
    }

    /// The claim `why` on this PR's ticket is given back: a card it took out of Fixing goes back, where its fix
    /// session starts again.
    pub(crate) fn back_to_fixing(&self, ctx: &mut Ctx, why: &str) {
        let Ok(Some(card)) = PullRequest::read(ctx, &self.key()) else {
            return;
        };
        if card.is_your_call() && card.kept().why == why {
            let _ = card.fix_again(ctx, Who::App, "you gave the ticket back");
        }
    }

    /// {ticket: its PRs}, with PR Watch's own merge counted from the kept state.
    pub fn by_ticket(conn: &Connection) -> HashMap<String, Vec<Pr>> {
        Self::by_ticket_as(conn, true)
    }

    /// An open PR of a teammate that names `key`: (the PR, its author). The first by repo and number.
    pub fn teammate(conn: &Connection, key: &str) -> Option<(Pr, String)> {
        let mut found: Vec<(Pr, String)> = keep::Keep::on(conn)
            .picture_keys(PR)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| {
                let facts = keep::Keep::on(conn).picture(PR, &id).ok().flatten()?;
                let picture = serde_json::from_str::<Picture>(&facts).ok()?;
                if picture.mine || picture.ticket != key || picture.merged || picture.closed {
                    return None;
                }
                let named: PrKey = id.parse().ok()?;
                let pr = Self {
                    repo: named.repo().into(),
                    number: named.number().to_string(),
                    merged: false,
                    closed: false,
                };
                Some((pr, picture.author))
            })
            .collect();
        found.sort_by_key(|(pr, _)| (pr.repo.clone(), pr.number.parse::<u64>().unwrap_or(0)));
        found.into_iter().next()
    }

    /// True when a PR of yours that names `key` merged, kept or long forgotten (the check notes the ticket when it sees
    /// one merged).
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

    /// The number of the ticket's last merged PR, "" when none.
    pub fn merged_number(conn: &Connection, key: &str) -> String {
        Self::by_ticket(conn)
            .get(key)
            .and_then(|found| {
                found
                    .iter()
                    .rev()
                    .find(|pr| pr.merged)
                    .map(|pr| pr.number.clone())
            })
            .unwrap_or_default()
    }

    /// The head branch of the ticket's last merged PR, none when no picture of one is kept.
    pub fn merged_branch(conn: &Connection, key: &str) -> Option<String> {
        let by_ticket = Self::by_ticket(conn);
        let last = by_ticket.get(key)?.iter().rev().find(|pr| pr.merged)?;
        last.picture(conn)
            .map(|picture| picture.branch)
            .filter(|branch| !branch.is_empty())
    }

    /// True when a PR of yours that names `key` exists in any state (open, merged or closed), or one merged and is
    /// forgotten: the old app's `who.first`.
    pub fn has_any(conn: &Connection, key: &str) -> bool {
        Self::by_ticket(conn)
            .get(key)
            .is_some_and(|prs| !prs.is_empty())
            || Self::delivered(conn, key)
    }
}

/// The first that is open.
pub fn open(prs: &[Pr]) -> Option<&Pr> {
    prs.iter().find(|pr| pr.open())
}

/// The one a row shows: the first that is open, else the first.
pub fn shown(prs: &[Pr]) -> Option<&Pr> {
    open(prs).or(prs.first())
}

#[cfg(test)]
#[path = "tests/prs.rs"]
mod tests;
