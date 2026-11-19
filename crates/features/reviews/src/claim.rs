//! What a review pass keeps of a PR in `pr-watch.db`: who claimed it, the head it marked reviewed, the head it offered
//! for your approval, and the id of its triage note. One value each, replaced or deleted.
use prw_core::github::Github;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::store::Connection;
use prw_core::wire::{refused, Failure};
use serde::{Deserialize, Serialize};

use crate::note::Note;
use crate::Error;

const CLAIM: &str = "review-claim";
const DONE: &str = "review-done";
const OFFER: &str = "review-offered";
/// When the offer was made (the card's Ready since).
const OFFER_AT: &str = "review-offered-at";
const DROPPED: &str = "review-dropped";
const NOTE: &str = "review-note";

/// A claim nobody renewed for this long is a dead session's.
const STALE: i64 = 3 * 3600;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Claim {
    pub session: String,
    pub head: String,
    pub author: String,
    pub at: i64,
    /// What the session asked its end to post, once it asked.
    pub end: Option<EndAsk>,
}

/// What a session asked end-pass for: the verdict, the triage text and whether the head stays unmarked.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct EndAsk {
    /// approve, request, comment or none
    pub verdict: String,
    pub note: Option<String>,
    pub no_mark: bool,
}

impl Claim {
    pub fn new(session: &str, head: &str, author: &str, at: i64) -> Claim {
        Claim {
            session: session.into(),
            head: head.into(),
            author: author.into(),
            at,
            end: None,
        }
    }

    /// The claim on `key`, unless it is a dead session's.
    pub fn held(conn: &Connection, key: &str, now: i64) -> Result<Option<Claim>, Failure> {
        Ok(Note::read::<Claim>(conn, CLAIM, key)?.filter(|claim| claim.at + STALE > now))
    }

    /// Take the PR for `session` at `head`. Refused when another session holds it, or the head is reviewed already and
    /// the person did not ask for a full review.
    pub fn take(conn: &mut Connection, key: &str, claim: Claim, full: bool) -> Result<(), Failure> {
        if let Some(other) =
            Self::held(conn, key, claim.at)?.filter(|other| other.session != claim.session)
        {
            return Err(refused(format!(
                "{key} is held by session {} (at {})",
                other.session, other.head
            )));
        }
        if !full && Self::reviewed(conn, key)?.as_deref() == Some(claim.head.as_str()) {
            return Err(refused(format!(
                "{key} is reviewed at {}: nothing new to review",
                claim.head
            )));
        }
        Note::write(conn, CLAIM, key, &claim)
    }

    /// Keep what the held claim's end is to post. Refused when `session` holds no claim.
    pub fn ask_end(
        conn: &mut Connection,
        key: &str,
        session: &str,
        ask: &EndAsk,
    ) -> Result<(), Failure> {
        let mut claim = Note::read::<Claim>(conn, CLAIM, key)?
            .filter(|claim| claim.session == session)
            .ok_or_else(|| refused(format!("session {session} holds no claim on {key}")))?;
        claim.end = Some(ask.clone());
        Note::write(conn, CLAIM, key, &claim)
    }

    /// Give the claim back; only the holder can. Whether `session` held it.
    pub fn release(conn: &mut Connection, key: &str, session: &str) -> Result<bool, Failure> {
        let mine =
            Note::read::<Claim>(conn, CLAIM, key)?.is_some_and(|claim| claim.session == session);
        if mine {
            keep::Keep::on(conn).note_del(CLAIM, key)?;
        }
        Ok(mine)
    }

    /// The PRs a session holds.
    pub fn of_session(conn: &Connection, session: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(CLAIM)?
            .into_iter()
            .filter(|(_, value)| {
                serde_json::from_str::<Claim>(value).is_ok_and(|claim| claim.session == session)
            })
            .map(|(key, _)| key)
            .collect())
    }

    /// The head a pass marked reviewed.
    pub fn reviewed(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(DONE, key)
    }

    pub fn mark(conn: &mut Connection, key: &str, head: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(DONE, key, head)
    }

    /// The head the last pass offered for your approval.
    pub fn offered(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(OFFER, key)
    }

    pub fn offer(conn: &mut Connection, key: &str, head: Option<&str>) -> Result<(), Failure> {
        match head {
            Some(head) => {
                keep::Keep::on(conn).note_put(
                    OFFER_AT,
                    key,
                    &prw_core::clock::stamp(prw_core::clock::now()),
                )?;
                keep::Keep::on(conn).note_put(OFFER, key, head)
            }
            None => {
                keep::Keep::on(conn).note_del(OFFER_AT, key)?;
                keep::Keep::on(conn).note_del(OFFER, key)
            }
        }
    }

    /// The head at which a pass put its lock over your approval, until you approve again or a pass offers the approval.
    pub fn dropped(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(DROPPED, key)
    }

    pub fn drop_approval(
        conn: &mut Connection,
        key: &str,
        head: Option<&str>,
    ) -> Result<(), Failure> {
        match head {
            Some(head) => keep::Keep::on(conn).note_put(DROPPED, key, head),
            None => keep::Keep::on(conn).note_del(DROPPED, key),
        }
    }
}

const REVIEW_MARK: &str = "review:";

/// What carries the triage on the PR: a comment on it, or a comment review.
#[derive(Clone, Debug, PartialEq)]
pub struct Triage {
    pub id: String,
    pub review: bool,
}

impl Triage {
    /// This is the newest triage: the one before it goes, a note deleted and a review hidden.
    pub fn replace(&self, old: Option<Triage>, repo: &Repo, pr: &PrKey) -> Result<(), Error> {
        let github = Github::find()?;
        let Some(old) = old.filter(|old| old.id != self.id) else {
            return Ok(());
        };
        let wrote = if old.review {
            github.pr(repo, pr.number()).hide_review(&old.id)
        } else {
            github.delete_comment(repo, &old.id)
        };
        // the new note is up: an old one that stays shown is a line in the log, never a failed end
        if let Err(why) = wrote.landed() {
            prw_core::log::action(&format!("{pr}: the earlier triage {} stays: {why}", old.id));
        }
        Ok(())
    }

    /// The triage on the PR. A bare id is a comment; `review:<id>` is a review.
    pub fn get(conn: &Connection, key: &str) -> Result<Option<Triage>, Failure> {
        Ok(keep::Keep::on(conn).note_get(NOTE, key)?.map(|raw| {
            match raw.strip_prefix(REVIEW_MARK) {
                Some(id) => Triage {
                    id: id.to_string(),
                    review: true,
                },
                None => Triage {
                    id: raw,
                    review: false,
                },
            }
        }))
    }

    pub fn put(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        let raw = if self.review {
            format!("{REVIEW_MARK}{}", self.id)
        } else {
            self.id.clone()
        };
        keep::Keep::on(conn).note_put(NOTE, key, &raw)
    }
}
