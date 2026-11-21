//! A story, a PR or a PR of its ticket can wait for someone outside GitHub: the mark holds the merge. A mark on a ticket
//! (`--story`) holds every PR of it, a mark on a PR holds it and the PRs of yours built on it, and a PR may merge only
//! after another PR of its ticket. Each is a note; a mark goes when it is cleared.
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use serde::{Deserialize, Serialize};

use crate::engine::PR;
use crate::picture::Picture;

const MARK: &str = "wait";
const AFTER: &str = "after";
/// How far down a stack of PRs a mark on the base reaches.
const DEPTH: usize = 8;

/// Who or what the merge waits for, as the card says it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Mark {
    pub who: String,
    pub what: String,
    pub link: String,
    /// Who set it: `you`, or the session that ran `prw wait`.
    pub by: String,
    /// When it was set, as `2026-10-31T09:30:00Z`.
    pub at: String,
}

impl Mark {
    /// Keep the mark under `key`.
    pub fn put(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).map_err(|why| usage(why.to_string()))?;
        keep::Keep::on(conn).note_put(MARK, key, &text)
    }

    /// Take a mark off. True when there was one.
    pub fn clear(conn: &mut Connection, key: &str) -> Result<bool, Failure> {
        let had = keep::Keep::on(conn).note_get(MARK, key)?.is_some();
        keep::Keep::on(conn).note_del(MARK, key)?;
        Ok(had)
    }

    /// Keep that the PR `key` merges only after `other`.
    pub fn put_after(conn: &mut Connection, key: &str, other: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(AFTER, key, other)
    }

    /// Take the "merges after" off. True when there was one.
    pub fn clear_after(conn: &mut Connection, key: &str) -> Result<bool, Failure> {
        let had = keep::Keep::on(conn).note_get(AFTER, key)?.is_some();
        keep::Keep::on(conn).note_del(AFTER, key)?;
        Ok(had)
    }

    /// A mark on you: the word "you", or your login, your GitHub name or its first word (on a PR of yours).
    fn is_you(&self, conn: &Connection, picture: &Picture) -> bool {
        let who = self.who.trim();
        if who.eq_ignore_ascii_case("you") {
            return true;
        }
        if !picture.mine {
            return false;
        }
        let name = keep::Keep::on(conn)
            .name_of(&picture.author)
            .ok()
            .flatten()
            .unwrap_or_default();
        let first = name.split_whitespace().next().unwrap_or_default();
        [picture.author.as_str(), name.as_str(), first]
            .iter()
            .any(|yours| !yours.is_empty() && yours.eq_ignore_ascii_case(who))
    }

    fn words(&self, conn: &Connection, picture: &Picture) -> String {
        if self.is_you(conn, picture) {
            "held: your go".into()
        } else {
            format!("held: waits for {}", self.who)
        }
    }

    /// A PR that is no longer open takes its marks with it, and its story's mark once no PR of the story is open.
    pub fn clear_closed(conn: &mut Connection, picture: &Picture) -> Result<(), Failure> {
        if !(picture.merged || picture.closed) {
            return Ok(());
        }
        Self::clear(conn, &picture.key)?;
        Self::clear_after(conn, &picture.key)?;
        if picture.ticket.is_empty() {
            return Ok(());
        }
        let story = prw_core::claimed::Claims(conn)
            .story_of(&picture.ticket)
            .unwrap_or(picture.ticket.clone());
        let in_story = |ticket: &str| {
            ticket == story
                || prw_core::claimed::Claims(conn).story_of(ticket).as_deref()
                    == Some(story.as_str())
        };
        let still_open = keep::Keep::on(conn)
            .picture_keys(PR)?
            .into_iter()
            .filter_map(|key| Picture::kept(conn, &key))
            .any(|other| !(other.merged || other.closed) && in_story(&other.ticket));
        if !still_open {
            Self::clear(conn, &story)?;
            Self::clear(conn, &picture.ticket)?;
        }
        Ok(())
    }
}

/// Why a PR's merge is held: the words of its card, and the mark when it is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub text: String,
    pub mark: Option<Mark>,
    /// The key the mark is kept under: the PR it was set on, or the story's key. Empty with no mark.
    pub place: String,
    /// The PR it merges after, when that is why.
    pub after: Option<String>,
}

impl Held {
    /// Why `picture`'s merge is held by a wait, or None.
    pub fn of(conn: &Connection, picture: &Picture) -> Result<Option<Held>, Failure> {
        if let Some((place, mark)) = Self::marked(conn, picture)? {
            return Ok(Some(Held {
                text: mark.words(conn, picture),
                mark: Some(mark),
                place,
                after: None,
            }));
        }
        let Some(other) = keep::Keep::on(conn).note_get(AFTER, &picture.key)? else {
            return Ok(None);
        };
        let name = PrKey::shown_of(&other);
        let text = match Picture::kept(conn, &other) {
            Some(theirs) if theirs.merged => return Ok(None),
            Some(theirs) if theirs.closed => format!("held: {name} closed unmerged"),
            Some(_) | None => format!("held: waits for {name} to merge"),
        };
        Ok(Some(Held {
            text,
            mark: None,
            place: String::new(),
            after: Some(other),
        }))
    }

    /// The mark that holds `picture` and the key it is kept under: its own, its ticket's, its story's, or one on a PR of
    /// yours it is built on.
    fn marked(conn: &Connection, picture: &Picture) -> Result<Option<(String, Mark)>, Failure> {
        let marks = keep::Keep::on(conn).notes(MARK)?;
        if marks.is_empty() {
            return Ok(None);
        }
        let find = |key: &str| {
            marks
                .iter()
                .find(|(kept, _)| kept == key)
                .and_then(|(_, text)| serde_json::from_str::<Mark>(text).ok())
        };
        let mut at = picture.clone();
        let mut keys = vec![picture.key.clone()];
        if !picture.ticket.is_empty() {
            keys.push(picture.ticket.clone());
            keys.extend(prw_core::claimed::Claims(conn).story_of(&picture.ticket));
        }
        let same_repo_mark = marks
            .iter()
            .any(|(kept, _)| PrKey::same_repo(&at.key, kept));
        for _ in 0..DEPTH {
            for key in &keys {
                if let Some(mark) = find(key) {
                    return Ok(Some((key.clone(), mark)));
                }
            }
            if !same_repo_mark {
                break;
            }
            let base = keep::Keep::on(conn)
                .picture_keys(PR)?
                .into_iter()
                .filter(|key| PrKey::same_repo(&at.key, key))
                .filter_map(|key| Picture::kept(conn, &key))
                .find(|other| !other.branch.is_empty() && other.branch == at.base);
            match base {
                Some(base) => {
                    keys = vec![base.key.clone()];
                    at = base;
                }
                None => break,
            }
        }
        Ok(None)
    }
}
