use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::Path;

use prw_core::git::{said, Git};
use prw_pr::autofix;
use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{SessionId, TicketKey};

use crate::listed::Listed;
use crate::record::Record;
use crate::yours::Yours;

#[derive(Clone)]
enum Branches {
    Read(Vec<String>),
    Unread(String),
}

impl Branches {
    fn of(git: &dyn Git, folder: &str) -> Self {
        let at = Path::new(folder);
        if let Some(branch) = git.current_branch(at) {
            return Self::Read(vec![branch]);
        }
        match git.rebasing_branches(at) {
            Ok(rebasing) => Self::Read(
                rebasing
                    .iter()
                    .map(|name| name.strip_prefix("refs/heads/").unwrap_or(name).to_string())
                    .collect(),
            ),
            Err(why) => Self::Unread(format!(
                "whether a rebase is stopped in {folder} could not be read: {}",
                said(why)
            )),
        }
    }
}

#[derive(Clone)]
struct Place {
    repo: String,
    branches: Branches,
}

impl Place {
    fn of(state_dir: &StateDir, git: &dyn Git, folder: &str) -> Option<Self> {
        let there = Yours::of(state_dir, git).repo_of(folder)?;
        Some(Self {
            repo: there.name.as_str().to_string(),
            branches: Branches::of(git, folder),
        })
    }
}

#[derive(Default)]
pub struct Looked {
    sessions: OnceCell<Result<Vec<Listed>, Failure>>,
    places: RefCell<HashMap<String, Option<Place>>>,
}

impl Looked {
    fn sessions(&self, conn: &Db) -> Result<&[Listed], Failure> {
        self.sessions
            .get_or_init(|| {
                Record::all_but_lost(conn)
                    .map(|ours| Listed::yours(&ours.read))
                    .map_err(Owner::unread)
            })
            .as_deref()
            .map_err(Clone::clone)
    }

    fn place(&self, state_dir: &StateDir, git: &dyn Git, folder: &str) -> Option<Place> {
        self.places
            .borrow_mut()
            .entry(folder.to_string())
            .or_insert_with(|| Place::of(state_dir, git, folder))
            .clone()
    }
}

pub struct Owner<'a> {
    pub key: &'a str,
    pub ticket: Option<&'a TicketKey>,
    pub branch: &'a str,
    pub git: Option<&'a dyn Git>,
}

impl<'a> Owner<'a> {
    pub fn of(
        key: &'a str,
        ticket: Option<&'a TicketKey>,
        branch: &'a str,
        git: Option<&'a dyn Git>,
    ) -> Self {
        Self {
            key,
            ticket,
            branch,
            git,
        }
    }

    fn names(text: &str, key: &str) -> bool {
        if key.is_empty() {
            return false;
        }
        let (text, key) = (text.to_ascii_uppercase(), key.to_ascii_uppercase());
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        text.match_indices(&key).any(|(at, found)| {
            !word(text[..at].chars().next_back()) && !word(text[at + found.len()..].chars().next())
        })
    }

    fn on(
        &self,
        looked: &Looked,
        state_dir: &StateDir,
        one: &Listed,
        repo: &str,
        keys: &[String],
    ) -> Result<bool, Failure> {
        let names_a_key = |text: &str| keys.iter().any(|key| Self::names(text, key));
        if names_a_key(&one.name) {
            return Ok(true);
        }
        let Some(at) = self
            .git
            .and_then(|git| looked.place(state_dir, git, &one.folder))
        else {
            return Ok(false);
        };
        let of_its_repo = at.repo == repo;
        match at.branches {
            Branches::Read(branches) => Ok(branches
                .iter()
                .any(|branch| (of_its_repo && branch == self.branch) || names_a_key(branch))),
            Branches::Unread(why) if of_its_repo => Err(Self::unread(usage(why))),
            Branches::Unread(_) => Ok(false),
        }
    }

    fn found(
        &self,
        looked: &Looked,
        conn: &Db,
        state_dir: &StateDir,
    ) -> Result<Option<Listed>, Failure> {
        if autofix::FixOwner::took_ticket(conn, self.ticket) {
            return Ok(None);
        }
        let repo = PrKey::repo_of(self.key).unwrap_or(self.key);
        let keys: Vec<String> = self
            .ticket
            .map(|ticket| {
                [
                    Some(ticket.to_string()),
                    claimed::Claims(conn)
                        .story_of(ticket)
                        .map(|story| story.to_string()),
                    claimed::Claims(conn).story_label(ticket),
                ]
            })
            .into_iter()
            .flatten()
            .flatten()
            .filter(|key| !key.is_empty())
            .collect();
        let mut unread = None;
        for one in looked.sessions(conn)? {
            match self.on(looked, state_dir, one, repo, &keys) {
                Ok(true) => return Ok(Some(one.clone())),
                Ok(false) => {}
                Err(why) => unread = unread.or(Some(why)),
            }
        }
        unread.map_or(Ok(None), Err)
    }

    pub fn unread(why: impl Into<Failure>) -> Failure {
        let why = why.into();
        Failure {
            code: 2,
            line: format!("PR Watch cannot read its sessions right now: {}", why.line),
            store: why.store,
        }
    }

    pub const UNNAMED: &'static str = "an unnamed session";

    pub fn called(one: &Listed) -> &str {
        if one.name.is_empty() {
            Self::UNNAMED
        } else {
            &one.name
        }
    }

    fn claim(&self, conn: &Db) -> Result<Option<String>, Failure> {
        let Some(who) = keep::Keep::on(conn).note_get(autofix::CLAIMED, self.key)? else {
            return Ok(None);
        };
        let Ok(id) = who.parse::<SessionId>() else {
            return Ok(Some(who));
        };
        let ours = Record::get(conn, &id).map_err(Self::unread)?;
        Ok(ours.is_none().then_some(who))
    }

    pub fn held(&self, conn: &Db, state_dir: &StateDir) -> Result<Option<String>, Failure> {
        self.held_in(&Looked::default(), conn, state_dir)
    }

    pub fn claimed(&self, conn: &Db) -> Result<Option<String>, Failure> {
        if let Some(claim) = self
            .ticket
            .and_then(|ticket| claimed::Claims(conn).held(ticket))
        {
            return Ok(Some(claim));
        }
        Ok(self.claim(conn)?.map(|who| {
            format!(
                "{} is claimed by {who}: PR Watch's session stops here",
                self.key
            )
        }))
    }

    pub fn held_in(
        &self,
        looked: &Looked,
        conn: &Db,
        state_dir: &StateDir,
    ) -> Result<Option<String>, Failure> {
        if let Some(claimed) = self.claimed(conn)? {
            return Ok(Some(claimed));
        }
        Ok(self.found(looked, conn, state_dir)?.map(|one| {
            format!(
                "{} is held by your session {} in {}: PR Watch's session stops here",
                self.ticket.map_or(self.key, TicketKey::as_str),
                Self::called(&one),
                one.folder
            )
        }))
    }

    pub fn nothing_to(
        &self,
        conn: &Db,
        state_dir: &StateDir,
        what: &str,
    ) -> Result<Option<String>, Failure> {
        Ok(self
            .by(conn, state_dir)?
            .map(|name| format!("held by {name}, nothing to {what}")))
    }

    pub fn by(&self, conn: &Db, state_dir: &StateDir) -> Result<Option<String>, Failure> {
        self.by_in(&Looked::default(), conn, state_dir)
    }

    pub fn by_in(
        &self,
        looked: &Looked,
        conn: &Db,
        state_dir: &StateDir,
    ) -> Result<Option<String>, Failure> {
        if let Some(name) = self.session_in(looked, conn, state_dir)? {
            return Ok(Some(name));
        }
        Ok(self.claim(conn)?.or_else(|| {
            self.ticket
                .and_then(|ticket| claimed::Claims(conn).by(ticket))
        }))
    }

    pub fn session(&self, conn: &Db, state_dir: &StateDir) -> Result<Option<String>, Failure> {
        self.session_in(&Looked::default(), conn, state_dir)
    }

    pub fn session_in(
        &self,
        looked: &Looked,
        conn: &Db,
        state_dir: &StateDir,
    ) -> Result<Option<String>, Failure> {
        Ok(self
            .found(looked, conn, state_dir)?
            .map(|one| Self::called(&one).to_string()))
    }

    pub fn holder(&self, conn: &Db, state_dir: &StateDir) -> Result<Option<Listed>, Failure> {
        self.holder_in(&Looked::default(), conn, state_dir)
    }

    pub fn holder_in(
        &self,
        looked: &Looked,
        conn: &Db,
        state_dir: &StateDir,
    ) -> Result<Option<Listed>, Failure> {
        self.found(looked, conn, state_dir)
    }
}

#[cfg(test)]
#[path = "tests/owner.rs"]
mod tests;
