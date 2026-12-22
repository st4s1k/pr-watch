use std::rc::Rc;

use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use std::collections::{BTreeMap, HashMap, HashSet};

use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_pr::pictureshelf::PictureShelf;
use prw_pr::pr::Pr as PrState;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::registry::Registry;
use prw_store::store::{AsRx, Db, SqlError};
use prw_store::{door, keep};
use prw_types::failure::Failure;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::statedir::StateDir;

use crate::Error;

#[cfg(test)]
pub(crate) fn reset_picture_parses() {
    PictureShelf::reset_total_parses();
}

#[cfg(test)]
pub(crate) fn picture_parses() -> usize {
    PictureShelf::total_parses()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeChange {
    Code,
    NoCode,
    NotRead,
}

#[derive(Clone, Debug)]
pub struct Pr {
    pub repo: String,
    pub number: PrNumber,
    pub merged: bool,
    pub closed: bool,
    pub state_since: Option<i64>,
}

impl Pr {
    fn max_merged(prs: &[Pr], time: impl Fn(&Pr) -> i64) -> Option<i64> {
        if prs.is_empty() || prs.iter().any(Pr::open) {
            return None;
        }
        prs.iter().filter(|pr| pr.merged).map(time).max()
    }

    pub(crate) fn merged_at(conn: &Db, prs: &[Pr]) -> Option<i64> {
        Self::max_merged(prs, |pr| {
            door::Kept::read(conn, PR, &pr.key())
                .ok()
                .flatten()
                .map_or(0, |kept| kept.since)
        })
    }

    pub(crate) fn newest_merge(conn: &Db, prs: &[Pr]) -> Option<i64> {
        Self::newest_merge_on(conn, &PictureShelf::new(), prs)
    }

    pub(crate) fn newest_merge_on(conn: &Db, shelf: &PictureShelf, prs: &[Pr]) -> Option<i64> {
        Self::max_merged(prs, |pr| {
            pr.picture_on(conn, shelf)
                .and_then(|pic| prw_types::clock::parse(&pic.merged_at))
                .or_else(|| {
                    door::Kept::read(conn, PR, &pr.key())
                        .ok()
                        .flatten()
                        .map(|kept| kept.since)
                })
                .unwrap_or(0)
        })
    }

    pub(crate) fn merged_notes(conn: &impl AsRx) -> HashSet<String> {
        Self::merged_notes_checked(conn).unwrap_or_default()
    }

    pub(crate) fn merged_notes_checked(conn: &impl AsRx) -> Result<HashSet<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(MERGED_NOTE)?
            .into_iter()
            .map(|(ticket, _)| ticket)
            .collect())
    }

    fn place(&self) -> (&str, PrNumber) {
        (&self.repo, self.number)
    }

    pub(crate) fn by_ticket_as(conn: &Db, kept: bool) -> HashMap<String, Vec<Pr>> {
        Self::by_ticket_as_on(conn, &PictureShelf::new(), kept)
    }

    pub(crate) fn by_ticket_as_on(
        conn: &Db,
        shelf: &PictureShelf,
        kept: bool,
    ) -> HashMap<String, Vec<Pr>> {
        Self::by_ticket_as_checked_on(conn, shelf, kept).unwrap_or_default()
    }

    pub(crate) fn by_ticket_as_checked_on(
        conn: &Db,
        shelf: &PictureShelf,
        kept: bool,
    ) -> Result<HashMap<String, Vec<Pr>>, Error> {
        conn.read(|conn| Ok(TicketPrs::walk_on(conn, shelf, kept)?.own))
    }

    pub(crate) fn repos_of<'a>(
        prs: impl Iterator<Item = &'a Pr>,
        changes_code: impl Fn(&Pr) -> CodeChange,
    ) -> Option<Vec<String>> {
        let mut found: Vec<String> = Vec::new();
        for pr in prs {
            let counts = if pr.open() {
                true
            } else if pr.merged {
                match changes_code(pr) {
                    CodeChange::Code => true,
                    CodeChange::NoCode => false,
                    CodeChange::NotRead => return None,
                }
            } else {
                false
            };
            if counts && !found.contains(&pr.repo) {
                found.push(pr.repo.clone());
            }
        }
        Some(found)
    }

    pub(crate) fn short(&self) -> &str {
        self.repo.rsplit('/').next().unwrap_or_default()
    }

    pub fn open(&self) -> bool {
        !self.merged && !self.closed
    }

    pub fn picture(&self, conn: &Db) -> Option<Picture> {
        self.picture_on(conn, &PictureShelf::new())
            .map(|picture| (*picture).clone())
    }

    pub fn picture_on(&self, conn: &impl AsRx, shelf: &PictureShelf) -> Option<Rc<Picture>> {
        shelf.kept(conn, &self.key())
    }

    pub(crate) fn word(&self, conn: &Db) -> String {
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

    pub fn changes_code(&self, state_dir: &StateDir, reads: Option<&dyn GitHost>) -> CodeChange {
        let (Some(watched), Some(reads)) = (
            self.repo
                .parse()
                .ok()
                .and_then(|name| Settings::of(state_dir).repo(&name)),
            reads,
        ) else {
            return CodeChange::NotRead;
        };
        match reads.files(&watched, self.number) {
            Ok(files) => {
                if files.iter().any(|file| {
                    !(std::path::Path::new(file)
                        .extension()
                        .is_some_and(|e| e == "md" || e == "txt")
                        || file.starts_with("docs/"))
                }) {
                    CodeChange::Code
                } else {
                    CodeChange::NoCode
                }
            }
            Err(_) => CodeChange::NotRead,
        }
    }

    pub(crate) fn leave_fixing(
        &self,
        ctx: &mut Ctx,
        card: Option<&PullRequest>,
        live: &[Record],
        why: &str,
    ) -> Vec<Record> {
        let Some(card) = card.filter(|card| card.is_fixing()) else {
            return Vec::new();
        };
        let named = self.key();
        card.enter(ctx, PrState::YourCall, Who::App, why)
            .or_log("move pr to your call");
        live.iter()
            .filter(|session| session.pr == named && session.kind == Kind::Fix)
            .cloned()
            .collect()
    }

    pub(crate) fn back_to_fixing(&self, ctx: &mut Ctx, why: &str) {
        let Ok(Some(card)) = PullRequest::read(ctx, &self.key()) else {
            return;
        };
        if card.is_your_call() && card.kept().why == why {
            card.fix_again(ctx, Who::App, "you gave the ticket back")
                .or_log("return pr to fixing");
        }
    }

    pub fn by_ticket(conn: &Db) -> HashMap<String, Vec<Pr>> {
        Self::by_ticket_as(conn, true)
    }

    pub fn by_ticket_on(conn: &Db, shelf: &PictureShelf) -> HashMap<String, Vec<Pr>> {
        Self::by_ticket_as_on(conn, shelf, true)
    }

    pub(crate) fn by_ticket_checked_on(
        conn: &Db,
        shelf: &PictureShelf,
    ) -> Result<HashMap<String, Vec<Pr>>, Error> {
        Self::by_ticket_as_checked_on(conn, shelf, true)
    }

    pub(crate) fn each_open(
        conn: &mut Db,
        reg: &Registry,
        state_dir: &StateDir,
        key: &str,
        now: i64,
        mut each: impl FnMut(&mut Ctx, PullRequest),
    ) {
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            settings: Settings::of(state_dir),
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            pictures: PictureShelf::new(),
        };
        let by_ticket = Self::by_ticket(ctx.conn);
        let Some(prs) = by_ticket.get(key) else {
            return;
        };
        for pr in prs.iter().filter(|one| one.open()) {
            if let Ok(Some(card)) = PullRequest::read(&ctx, &pr.key()) {
                each(&mut ctx, card);
            }
        }
    }

    pub fn merged_number(conn: &Db, key: &str) -> String {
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

    pub fn merged_branch(conn: &Db, key: &str) -> Option<String> {
        let by_ticket = Self::by_ticket(conn);
        let last = by_ticket.get(key)?.iter().rev().find(|pr| pr.merged)?;
        last.picture(conn)
            .map(|picture| picture.branch)
            .filter(|branch| !branch.is_empty())
    }
}

#[derive(Debug, Default)]
pub struct TicketPrs {
    own: HashMap<String, Vec<Pr>>,
    teammates: HashMap<String, (Pr, String)>,
    merged: HashSet<String>,
    unread_by_repo: BTreeMap<String, Failure>,
    unread: Option<String>,
}

impl TicketPrs {
    pub fn read(conn: &Db) -> Self {
        Self::read_on(conn, &PictureShelf::new())
    }

    pub fn read_on(conn: &Db, shelf: &PictureShelf) -> Self {
        conn.read(|conn| Ok::<_, SqlError>(Self::read_in_on(conn, shelf)))
            .unwrap_or_default()
    }

    pub(crate) fn read_checked_on(conn: &Db, shelf: &PictureShelf) -> Result<Self, Error> {
        conn.read(|conn| {
            Ok(Self {
                merged: Pr::merged_notes_checked(conn)?,
                ..Self::walk_on(conn, shelf, true)?
            })
        })
    }

    pub fn read_in(conn: &impl AsRx) -> Self {
        Self::read_in_on(conn, &PictureShelf::new())
    }

    pub fn read_in_on(conn: &impl AsRx, shelf: &PictureShelf) -> Self {
        Self {
            merged: Pr::merged_notes(conn),
            ..Self::walk_on(conn, shelf, true).unwrap_or_default()
        }
    }

    fn walk_on(conn: &impl AsRx, shelf: &PictureShelf, kept: bool) -> Result<Self, Failure> {
        let mut found = Self::default();
        for key in keep::Keep::on(conn).picture_keys(PR)? {
            let picture = match shelf.get(conn, &key) {
                Ok(Some(picture)) => picture,
                Ok(None) => continue,
                Err(why) if why.store => return Err(why),
                Err(why) => {
                    found.unread.get_or_insert_with(|| key.clone());
                    if let Ok(named) = key.parse::<PrKey>() {
                        found
                            .unread_by_repo
                            .entry(named.repo().into())
                            .or_insert(why);
                    }
                    continue;
                }
            };
            let Some(ticket) = picture.ticket.as_ref().map(ToString::to_string) else {
                continue;
            };
            let Ok(named) = key.parse::<PrKey>() else {
                continue;
            };
            let pr = Pr {
                repo: named.repo().into(),
                number: named.number(),
                merged: picture.merged,
                closed: picture.closed,
                state_since: None,
            };
            if picture.mine {
                let state = if kept {
                    door::Kept::read(conn, PR, &key)?
                } else {
                    None
                };
                let ended = |word: &str| state.as_ref().is_some_and(|kept| kept.state == word);
                found.own.entry(ticket).or_default().push(Pr {
                    merged: pr.merged || ended("merged"),
                    closed: pr.closed || ended("closed"),
                    state_since: state.as_ref().map(|kept| kept.since),
                    ..pr
                });
            } else if pr.open()
                && found
                    .teammates
                    .get(&ticket)
                    .is_none_or(|(first, _)| pr.place() < first.place())
            {
                found.teammates.insert(ticket, (pr, picture.author.clone()));
            }
        }
        for prs in found.own.values_mut() {
            prs.sort_by(|one, other| one.place().cmp(&other.place()));
        }
        Ok(found)
    }

    pub(crate) fn own(&self) -> &HashMap<String, Vec<Pr>> {
        &self.own
    }

    pub(crate) fn unread_by_repo(&self) -> &BTreeMap<String, Failure> {
        &self.unread_by_repo
    }

    pub(crate) fn unread(&self) -> Option<&str> {
        self.unread.as_deref()
    }

    pub fn of(&self, key: &str) -> &[Pr] {
        self.own.get(key).map_or(&[], Vec::as_slice)
    }

    pub fn of_round(&self, conn: &impl AsRx, key: &str) -> Vec<Pr> {
        of_round(conn, key, self.of(key))
    }

    pub fn teammate(&self, key: &str) -> Option<&(Pr, String)> {
        self.teammates.get(key)
    }

    pub fn delivered(&self, key: &str) -> bool {
        self.of(key).iter().any(|pr| pr.merged) || self.merged.contains(key)
    }

    pub fn delivered_in_round(&self, conn: &impl AsRx, key: &str) -> bool {
        if crate::reopen::Reopen::since(conn, key).is_some() {
            self.of_round(conn, key).iter().any(|pr| pr.merged)
        } else {
            self.delivered(key)
        }
    }

    pub fn has_any(&self, key: &str) -> bool {
        !self.of(key).is_empty() || self.delivered(key)
    }
}

pub fn of_round(conn: &impl AsRx, key: &str, prs: &[Pr]) -> Vec<Pr> {
    let Some(since) = crate::reopen::Reopen::since(conn, key) else {
        return prs.to_vec();
    };
    prs.iter()
        .filter(|pr| pr.open() || pr.state_since.is_some_and(|at| at >= since))
        .cloned()
        .collect()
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
