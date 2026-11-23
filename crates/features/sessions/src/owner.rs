//! Who holds a PR: a claim on its ticket (`prw claim-ticket`) or on the PR (`prw claim`), or a session of yours that is
//! on its ticket while it runs. PR Watch
//! starts no rebase, conflict session, check session or fix session on a held ticket's PRs. A session of yours is on
//! the ticket when its name carries the ticket's key, its story's key or its story's title number (the ticket board names its
//! sessions so: "ORD-028-orders"), or when it works in a clone of a watched repo whose checked-out
//! branch is the PR's own or carries the key. It is found as it runs: when it ends, the hold is gone, with nothing
//! to clear.

use prw_core::claimed;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_pr::autofix;

use crate::listed::Listed;
use crate::record::Record;
use crate::yours::Yours;

/// A PR's place, to find who holds its ticket: the PR's key (`<repo>#<number>`), its ticket (empty for a PR that names
/// none, then only its branch can find the session) and its branch.
pub struct Owner<'a> {
    pub key: &'a str,
    pub ticket: &'a str,
    pub branch: &'a str,
}

impl<'a> Owner<'a> {
    pub fn of(key: &'a str, ticket: &'a str, branch: &'a str) -> Self {
        Self {
            key,
            ticket,
            branch,
        }
    }

    /// True when `key` stands in `text` as a word of its own: "PRJ-2121" is in "PRJ-2121 void flag", not in "PRJ-21213".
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

    /// Whether this session of yours is on the PR of `repo` with this `branch` and these ticket `keys`.
    fn on(&self, state_dir: &StateDir, one: &Listed, repo: &str, keys: &[String]) -> bool {
        if keys.iter().any(|key| Self::names(&one.name, key)) {
            return true;
        }
        let Some(there) = Yours::of(state_dir).repo_of(&one.folder) else {
            return false;
        };
        let at = Yours::git(&one.folder, &["symbolic-ref", "--short", "-q", "HEAD"]);
        !at.is_empty()
            && ((there.name == repo && at == self.branch)
                || keys.iter().any(|key| Self::names(&at, key)))
    }

    /// The session of yours that is on the PR, as it runs: its name never the claim's.
    fn found(&self, conn: &Connection, state_dir: &StateDir) -> Option<Listed> {
        let repo = PrKey::repo_of(self.key).unwrap_or(self.key);
        let keys: Vec<String> = [
            Some(self.ticket.to_string()),
            claimed::Claims(conn).story_of(self.ticket),
            claimed::Claims(conn).story_label(self.ticket),
        ]
        .into_iter()
        .flatten()
        .filter(|key| !key.is_empty())
        .collect();
        let ours = Record::all(conn).ok()?;
        Listed::yours(&ours)
            .into_iter()
            .find(|one| self.on(state_dir, one, repo, &keys))
    }

    /// The word for a session with no name.
    pub const UNNAMED: &'static str = "an unnamed session";

    /// What the session is called: its name, or a word for one with none.
    pub fn called(one: &Listed) -> &str {
        if one.name.is_empty() {
            Self::UNNAMED
        } else {
            &one.name
        }
    }

    /// Who took the PR with `prw claim`, when it is not a session of PR Watch: that one works the PR by its record.
    fn claim(&self, conn: &Connection) -> Option<String> {
        let who = keep::Keep::on(conn)
            .note_get(autofix::CLAIMED, self.key)
            .ok()??;
        Record::get(conn, &who).ok()?.is_none().then_some(who)
    }

    /// The line saying whose a PR is when a claim or a session of yours holds it, none when nobody does.
    pub fn held(&self, conn: &Connection, state_dir: &StateDir) -> Option<String> {
        if let Some(claim) = claimed::Claims(conn).held(self.ticket) {
            return Some(claim);
        }
        if let Some(who) = self.claim(conn) {
            return Some(format!(
                "{} is claimed by {who}: PR Watch's session stops here",
                self.key
            ));
        }
        let one = self.found(conn, state_dir)?;
        Some(format!(
            "{} is held by your session {} in {}: PR Watch's session stops here",
            if self.ticket.is_empty() {
                self.key
            } else {
                self.ticket
            },
            Self::called(&one),
            one.folder
        ))
    }

    /// The one line a session's word gets when a PR it cannot work on is held, so the two refusals cannot drift: the
    /// session that holds the PR, else the claim, and what there is "nothing to" do on it. None when nobody holds it.
    pub fn nothing_to(
        &self,
        conn: &Connection,
        state_dir: &StateDir,
        what: &str,
    ) -> Option<String> {
        let name = self.by(conn, state_dir)?;
        Some(format!("held by {name}, nothing to {what}"))
    }

    /// The one name of whoever holds the PR, for the card and the refusals: the session of yours, else the PR's claim,
    /// else the ticket's claim. It holds whenever `held` does.
    pub fn by(&self, conn: &Connection, state_dir: &StateDir) -> Option<String> {
        self.session(conn, state_dir)
            .or_else(|| self.claim(conn))
            .or_else(|| claimed::Claims(conn).by(self.ticket))
    }

    /// The name of the session of yours that holds the PR's ticket while it runs; none when no session of yours does.
    /// The card names it as the owner of the PR's open work.
    pub fn session(&self, conn: &Connection, state_dir: &StateDir) -> Option<String> {
        self.found(conn, state_dir)
            .map(|one| Self::called(&one).to_string())
    }

    /// The session of yours that holds the PR's ticket while it runs, under a claim too: PR Watch tells it what waits on
    /// the PR. Its fix session may take the PR from it only when no claim holds the ticket (see `prw_fix::holder`).
    pub fn holder(&self, conn: &Connection, state_dir: &StateDir) -> Option<Listed> {
        self.found(conn, state_dir)
    }
}

#[cfg(test)]
#[path = "tests/owner.rs"]
mod tests;
