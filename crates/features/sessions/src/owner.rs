use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::Path;

use prw_core::git::Git;
use prw_pr::autofix;
use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{SessionId, TicketKey};

use crate::listed::Listed;
use crate::record::Record;
use crate::yours::Yours;

#[derive(Clone)]
struct Place {
    repo: String,
    branch: String,
}

#[derive(Default)]
pub struct Looked {
    sessions: OnceCell<Vec<Listed>>,
    places: RefCell<HashMap<String, Option<Place>>>,
}

impl Looked {
    fn sessions(&self, conn: &Db) -> &[Listed] {
        self.sessions.get_or_init(|| {
            Record::all(conn).map_or_else(|_| Vec::new(), |ours| Listed::yours(&ours))
        })
    }

    fn place(&self, state_dir: &StateDir, git: &dyn Git, folder: &str) -> Option<Place> {
        self.places
            .borrow_mut()
            .entry(folder.to_string())
            .or_insert_with(|| {
                let there = Yours::of(state_dir, git).repo_of(folder)?;
                Some(Place {
                    repo: there.name.as_str().to_string(),
                    branch: git.current_branch(Path::new(folder))?,
                })
            })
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
    ) -> bool {
        if keys.iter().any(|key| Self::names(&one.name, key)) {
            return true;
        }
        let Some(git) = self.git else {
            return false;
        };
        looked.place(state_dir, git, &one.folder).is_some_and(|at| {
            (at.repo == repo && at.branch == self.branch)
                || keys.iter().any(|key| Self::names(&at.branch, key))
        })
    }

    fn found(&self, looked: &Looked, conn: &Db, state_dir: &StateDir) -> Option<Listed> {
        if autofix::FixOwner::took_ticket(conn, self.ticket) {
            return None;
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
        looked
            .sessions(conn)
            .iter()
            .find(|one| self.on(looked, state_dir, one, repo, &keys))
            .cloned()
    }

    pub const UNNAMED: &'static str = "an unnamed session";

    pub fn called(one: &Listed) -> &str {
        if one.name.is_empty() {
            Self::UNNAMED
        } else {
            &one.name
        }
    }

    fn claim(&self, conn: &Db) -> Option<String> {
        let who = keep::Keep::on(conn)
            .note_get(autofix::CLAIMED, self.key)
            .ok()??;
        match who.parse::<SessionId>() {
            Ok(id) => Record::get(conn, &id).ok()?.is_none().then_some(who),
            Err(_) => Some(who),
        }
    }

    pub fn held(&self, conn: &Db, state_dir: &StateDir) -> Option<String> {
        self.held_in(&Looked::default(), conn, state_dir)
    }

    pub fn held_in(&self, looked: &Looked, conn: &Db, state_dir: &StateDir) -> Option<String> {
        if let Some(claim) = self
            .ticket
            .and_then(|ticket| claimed::Claims(conn).held(ticket))
        {
            return Some(claim);
        }
        if let Some(who) = self.claim(conn) {
            return Some(format!(
                "{} is claimed by {who}: PR Watch's session stops here",
                self.key
            ));
        }
        let one = self.found(looked, conn, state_dir)?;
        Some(format!(
            "{} is held by your session {} in {}: PR Watch's session stops here",
            self.ticket.map_or(self.key, TicketKey::as_str),
            Self::called(&one),
            one.folder
        ))
    }

    pub fn nothing_to(&self, conn: &Db, state_dir: &StateDir, what: &str) -> Option<String> {
        let name = self.by(conn, state_dir)?;
        Some(format!("held by {name}, nothing to {what}"))
    }

    pub fn by(&self, conn: &Db, state_dir: &StateDir) -> Option<String> {
        self.by_in(&Looked::default(), conn, state_dir)
    }

    pub fn by_in(&self, looked: &Looked, conn: &Db, state_dir: &StateDir) -> Option<String> {
        self.session_in(looked, conn, state_dir)
            .or_else(|| self.claim(conn))
            .or_else(|| {
                self.ticket
                    .and_then(|ticket| claimed::Claims(conn).by(ticket))
            })
    }

    pub fn session(&self, conn: &Db, state_dir: &StateDir) -> Option<String> {
        self.session_in(&Looked::default(), conn, state_dir)
    }

    pub fn session_in(&self, looked: &Looked, conn: &Db, state_dir: &StateDir) -> Option<String> {
        self.found(looked, conn, state_dir)
            .map(|one| Self::called(&one).to_string())
    }

    pub fn holder(&self, conn: &Db, state_dir: &StateDir) -> Option<Listed> {
        self.holder_in(&Looked::default(), conn, state_dir)
    }

    pub fn holder_in(&self, looked: &Looked, conn: &Db, state_dir: &StateDir) -> Option<Listed> {
        self.found(looked, conn, state_dir)
    }
}

#[cfg(test)]
#[path = "tests/owner.rs"]
mod tests;
