use prw_core::githost::GitHost;
use prw_core::log;
use prw_pr::engine::Ctx;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::uncounted;
use serde::{Deserialize, Serialize};

use crate::floor::Floor;
use crate::hung::Hung;
use crate::note::Note;
use crate::pass::ReviewPass;

const CLAIM: &str = "review-claim";
const DONE: &str = "review-done";
const OFFER: &str = "review-offered";
const OFFER_AT: &str = "review-offered-at";
const DROPPED: &str = "review-dropped";
const NOTE: &str = "review-note";

const STALE: i64 = 3 * 3600;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Claim {
    pub session: String,
    pub head: String,
    pub author: String,
    pub at: i64,
    pub end: Option<EndAsk>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct EndAsk {
    pub verdict: String,
    pub note: Option<String>,
    pub no_mark: bool,
    pub floor: Floor,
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

    fn kept(conn: &Db, key: &str) -> Result<Option<Claim>, Failure> {
        let text = keep::Keep::on(conn).note_get(CLAIM, key)?;
        Ok(text.and_then(|text| {
            serde_json::from_str(&text)
                .inspect_err(|why| {
                    log::action(&format!(
                        "{key}: its review claim is not readable and counts as none: {why}"
                    ));
                })
                .ok()
        }))
    }

    pub fn held(conn: &Db, key: &str, now: i64) -> Result<Option<Claim>, Failure> {
        let Some(claim) = Self::kept(conn, key)? else {
            return Ok(None);
        };
        let paused = ReviewPass::of(key).state_in(conn)?.as_deref() == Some("paused");
        Ok((paused || uncounted::awake(claim.at, now) < STALE).then_some(claim))
    }

    pub fn refresh(conn: &mut Db, key: &str, now: i64) -> Result<(), Failure> {
        if let Some(mut claim) = Self::kept(conn, key)? {
            claim.at = now;
            Note::write(conn, CLAIM, key, &claim)?;
        }
        Ok(())
    }

    pub fn take(conn: &mut Db, key: &str, claim: &Claim, full: bool) -> Result<(), Failure> {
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
        Note::write(conn, CLAIM, key, claim)
    }

    pub fn ask_end(conn: &mut Db, key: &str, session: &str, ask: &EndAsk) -> Result<(), Failure> {
        let mut claim = Self::kept(conn, key)?
            .filter(|claim| claim.session == session)
            .ok_or_else(|| refused(format!("session {session} holds no claim on {key}")))?;
        claim.end = Some(ask.clone());
        Note::write(conn, CLAIM, key, &claim)
    }

    pub fn release(conn: &mut Db, key: &str, session: &str) -> Result<bool, Failure> {
        let mine = Self::kept(conn, key)?.is_some_and(|claim| claim.session == session);
        if mine {
            keep::Keep::on(conn).note_del(CLAIM, key)?;
        }
        Ok(mine)
    }

    pub(crate) fn release_if_ended(
        self,
        ctx: &mut Ctx,
        key: &str,
    ) -> Result<Option<Claim>, Failure> {
        let ended =
            Hung::read_session(ctx, &self.session)?.is_some_and(|session| session.state == "ended");
        if !ended {
            return Ok(Some(self));
        }
        Self::release(ctx.conn, key, &self.session)?;
        log::action(&format!(
            "{key}: {} has ended, so its claim is let go",
            self.session
        ));
        Ok(None)
    }

    pub(crate) fn drop_broken(conn: &mut Db, key: &str) -> Result<(), Failure> {
        let text = keep::Keep::on(conn).note_get(CLAIM, key)?;
        if text.is_some_and(|text| serde_json::from_str::<Claim>(&text).is_err()) {
            keep::Keep::on(conn).note_del(CLAIM, key)?;
        }
        Ok(())
    }

    pub fn rebind(conn: &mut Db, key: &str, from: &str, to: &str) -> Result<(), Failure> {
        if let Some(mut claim) = Self::kept(conn, key)? {
            if claim.session == from {
                claim.session = to.into();
                Note::write(conn, CLAIM, key, &claim)?;
            }
        }
        Ok(())
    }

    pub fn of_session(conn: &Db, session: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(CLAIM)?
            .into_iter()
            .filter(|(_, value)| {
                serde_json::from_str::<Claim>(value).is_ok_and(|claim| claim.session == session)
            })
            .map(|(key, _)| key)
            .collect())
    }

    pub fn reviewed(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(DONE, key)
    }

    pub fn mark(conn: &mut Db, key: &str, head: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(DONE, key, head)
    }

    pub fn offered(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(OFFER, key)
    }

    pub fn offer(conn: &mut Db, key: &str, head: Option<&str>) -> Result<(), Failure> {
        if let Some(head) = head {
            keep::Keep::on(conn).note_put(
                OFFER_AT,
                key,
                &prw_types::clock::stamp(prw_types::clock::now()),
            )?;
            keep::Keep::on(conn).note_put(OFFER, key, head)
        } else {
            keep::Keep::on(conn).note_del(OFFER_AT, key)?;
            keep::Keep::on(conn).note_del(OFFER, key)
        }
    }

    pub fn offered_at(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(OFFER_AT, key)
    }

    pub fn offer_again(
        conn: &mut Db,
        key: &str,
        head: &str,
        at: Option<&str>,
    ) -> Result<(), Failure> {
        if let Some(at) = at {
            keep::Keep::on(conn).note_put(OFFER_AT, key, at)?;
        }
        keep::Keep::on(conn).note_put(OFFER, key, head)
    }

    pub fn dropped(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(DROPPED, key)
    }

    pub fn drop_approval(conn: &mut Db, key: &str, head: Option<&str>) -> Result<(), Failure> {
        match head {
            Some(head) => keep::Keep::on(conn).note_put(DROPPED, key, head),
            None => keep::Keep::on(conn).note_del(DROPPED, key),
        }
    }
}

const REVIEW_MARK: &str = "review:";

#[derive(Clone, Debug, PartialEq)]
pub struct Triage {
    pub id: String,
    pub review: bool,
}

impl Triage {
    pub fn replace(&self, old: Option<Triage>, repo: &Repo, pr: &PrKey, writes: &dyn GitHost) {
        let Some(old) = old.filter(|old| old.id != self.id) else {
            return;
        };
        let wrote = if old.review {
            writes.hide_review(repo, pr.number(), &old.id)
        } else {
            writes.delete_comment(repo, &old.id)
        };
        if let Err(why) = wrote.landed() {
            log::action(&format!("{pr}: the earlier triage {} stays: {why}", old.id));
        }
    }

    pub fn get(conn: &Db, key: &str) -> Result<Option<Triage>, Failure> {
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

    pub fn put(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        let raw = if self.review {
            format!("{REVIEW_MARK}{}", self.id)
        } else {
            self.id.clone()
        };
        keep::Keep::on(conn).note_put(NOTE, key, &raw)
    }
}
