//! What a review pass keeps of a PR in `pr-watch.db`: who claimed it, the lock it put up, the head it marked reviewed,
//! the head it offered for your approval, and the id of its triage note. One value each, replaced or deleted.
use prw_core::github::Github;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::store::Connection;
use prw_core::wire::{refused, usage, Failure};
use serde::{Deserialize, Serialize};

const CLAIM: &str = "review-claim";
const LOCK: &str = "review-lock";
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
}

impl Claim {
    pub fn new(session: &str, head: &str, author: &str, at: i64) -> Claim {
        Claim {
            session: session.into(),
            head: head.into(),
            author: author.into(),
            at,
        }
    }
}

/// The lock a pass put up: a change request that holds the merge while it runs.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Lock {
    pub id: String,
    pub session: String,
    pub head: String,
    pub step: u32,
    pub detail: String,
    /// What the pass waits for, if it does.
    pub waiting: String,
    /// The steps it skips from its start, each with why in a few words.
    pub skips: Vec<(usize, String)>,
    pub began: i64,
    pub at: i64,
}

fn read<T: for<'a> Deserialize<'a>>(
    conn: &Connection,
    kind: &str,
    key: &str,
) -> Result<Option<T>, Failure> {
    keep::note_get(conn, kind, key)?
        .map(|text| {
            serde_json::from_str(&text).map_err(|why| usage(format!("{kind} of {key}: {why}")))
        })
        .transpose()
}

fn write<T: Serialize>(
    conn: &mut Connection,
    kind: &str,
    key: &str,
    value: &T,
) -> Result<(), Failure> {
    let text = serde_json::to_string(value).map_err(|why| usage(format!("{kind}: {why}")))?;
    keep::note_put(conn, kind, key, &text)
}

/// The claim on `key`, unless it is a dead session's.
pub fn held(conn: &Connection, key: &str, now: i64) -> Result<Option<Claim>, Failure> {
    Ok(read::<Claim>(conn, CLAIM, key)?.filter(|claim| claim.at + STALE > now))
}

/// Take the PR for `session` at `head`. Refused when another session holds it, or the head is reviewed already and
/// the person did not ask for a full review.
pub fn take(conn: &mut Connection, key: &str, claim: Claim, full: bool) -> Result<(), Failure> {
    if let Some(other) = held(conn, key, claim.at)?.filter(|other| other.session != claim.session) {
        return Err(refused(format!(
            "{key} is held by session {} (at {})",
            other.session, other.head
        )));
    }
    if !full && reviewed(conn, key)?.as_deref() == Some(claim.head.as_str()) {
        return Err(refused(format!(
            "{key} is reviewed at {}: nothing new to review",
            claim.head
        )));
    }
    write(conn, CLAIM, key, &claim)
}

/// Give the claim back; only the holder can. Whether `session` held it.
pub fn release(conn: &mut Connection, key: &str, session: &str) -> Result<bool, Failure> {
    let mine = read::<Claim>(conn, CLAIM, key)?.is_some_and(|claim| claim.session == session);
    if mine {
        keep::note_del(conn, CLAIM, key)?;
    }
    Ok(mine)
}

/// The PRs a session holds.
pub fn of_session(conn: &Connection, session: &str) -> Result<Vec<String>, Failure> {
    Ok(keep::notes(conn, CLAIM)?
        .into_iter()
        .filter(|(_, value)| {
            serde_json::from_str::<Claim>(value).is_ok_and(|claim| claim.session == session)
        })
        .map(|(key, _)| key)
        .collect())
}

pub fn lock(conn: &Connection, key: &str) -> Result<Option<Lock>, Failure> {
    read(conn, LOCK, key)
}

pub fn locks(conn: &Connection) -> Result<Vec<(String, Lock)>, Failure> {
    Ok(keep::notes(conn, LOCK)?
        .into_iter()
        .filter_map(|(key, value)| Some((key, serde_json::from_str(&value).ok()?)))
        .collect())
}

pub fn put_lock(conn: &mut Connection, key: &str, lock: &Lock) -> Result<(), Failure> {
    write(conn, LOCK, key, lock)
}

pub fn drop_lock(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    keep::note_del(conn, LOCK, key)
}

/// The head a pass marked reviewed.
pub fn reviewed(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
    keep::note_get(conn, DONE, key)
}

pub fn mark(conn: &mut Connection, key: &str, head: &str) -> Result<(), Failure> {
    keep::note_put(conn, DONE, key, head)
}

/// The head the last pass offered for your approval.
pub fn offered(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
    keep::note_get(conn, OFFER, key)
}

pub fn offer(conn: &mut Connection, key: &str, head: Option<&str>) -> Result<(), Failure> {
    match head {
        Some(head) => {
            keep::note_put(
                conn,
                OFFER_AT,
                key,
                &prw_core::clock::stamp(prw_core::clock::now()),
            )?;
            keep::note_put(conn, OFFER, key, head)
        }
        None => {
            keep::note_del(conn, OFFER_AT, key)?;
            keep::note_del(conn, OFFER, key)
        }
    }
}

/// The head at which a pass put its lock over your approval, until you approve again or a pass offers the approval.
pub fn dropped(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
    keep::note_get(conn, DROPPED, key)
}

pub fn drop_approval(conn: &mut Connection, key: &str, head: Option<&str>) -> Result<(), Failure> {
    match head {
        Some(head) => keep::note_put(conn, DROPPED, key, head),
        None => keep::note_del(conn, DROPPED, key),
    }
}

/// What carries the triage on the PR: a comment on it, or a comment review.
#[derive(Clone, Debug, PartialEq)]
pub struct Triage {
    pub id: String,
    pub review: bool,
}

impl Triage {
    /// This is the newest triage: the one before it goes, a note deleted and a review hidden.
    pub fn replace(&self, old: Option<Triage>, repo: &Repo, pr: &PrKey) -> Result<(), String> {
        let github = Github::find().map_err(|e| e.to_string())?;
        match old.filter(|old| old.id != self.id) {
            Some(old) if old.review => github
                .pr(repo, pr.number())
                .hide_review(&old.id)
                .map_err(|e| e.to_string())?,
            Some(old) => drop(
                github
                    .delete_comment(repo, &old.id)
                    .landed()
                    .map_err(|e| e.to_string())?,
            ),
            None => {}
        }
        Ok(())
    }
}

const REVIEW_MARK: &str = "review:";

/// The triage on the PR. A bare id is a comment; `review:<id>` is a review.
pub fn note(conn: &Connection, key: &str) -> Result<Option<Triage>, Failure> {
    Ok(
        keep::note_get(conn, NOTE, key)?.map(|raw| match raw.strip_prefix(REVIEW_MARK) {
            Some(id) => Triage {
                id: id.to_string(),
                review: true,
            },
            None => Triage {
                id: raw,
                review: false,
            },
        }),
    )
}

pub fn put_note(conn: &mut Connection, key: &str, triage: &Triage) -> Result<(), Failure> {
    let raw = if triage.review {
        format!("{REVIEW_MARK}{}", triage.id)
    } else {
        triage.id.clone()
    };
    keep::note_put(conn, NOTE, key, &raw)
}
