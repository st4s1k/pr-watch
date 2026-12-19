use prw_core::log::OrLog;
use prw_core::state::table_of;
use prw_core::table::{TableDef, Who};
use prw_pr::debate::Debate;
use prw_pr::engine::{
    Ctx, PassEnded, StagedUnread, PASS_ENDED, PASS_MARK, PASS_SESSION, PASS_SHORT,
};
use prw_pr::jobs::Job;
use prw_pr::picture::Mark;
use prw_pr::request::PullRequest;
use prw_store::door::{self, Machine, MoveRow, Moved};
use prw_store::keep;
use prw_store::pass::{Pass, PassEvent};
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::{refused, stale, Failure};

use crate::claim::Claim;
use crate::closes::Close;
use crate::plan::PlanLimit;
use crate::runs::{Ended, How, Runs};
use crate::wordsread::WordsRead;
use crate::wrongs::Wrongs;

pub use prw_pr::engine::PASS;
const BY_HAND: &str = "pass-asked";
const READ: &str = "pass-head";
const RESUME: &str = "pass-resume";
const NEWS: &str = "pass-news";

pub(crate) const CARRIED: &str = "carried";

pub(crate) struct Ending {
    pub(crate) version: i64,
    pub(crate) since: i64,
    pub(crate) last: String,
    pub(crate) receipts: Vec<(String, String)>,
    pub(crate) failed: Option<String>,
}

impl Ending {
    pub(crate) fn has(&self, event: PassEvent) -> bool {
        self.receipts.iter().any(|(word, _)| word == event.as_str())
    }

    pub(crate) fn said(&self, event: PassEvent) -> Option<&str> {
        self.receipts
            .iter()
            .find(|(word, _)| word == event.as_str())
            .map(|(_, why)| why.as_str())
    }

    pub(crate) fn carried(&self) -> bool {
        self.said(PassEvent::Verdict) == Some(CARRIED)
    }

    pub(crate) fn receipt(
        &mut self,
        ctx: &mut Ctx,
        key: &str,
        event: PassEvent,
        why: &str,
    ) -> Result<(), Failure> {
        self.version = ReviewPass::of(key)
            .receipt(ctx, event, self.version, why)
            .map_err(|_| refused(format!("{key}: the end was taken over")))?;
        self.receipts.push((event.as_str().into(), why.into()));
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct ReviewPass<'a> {
    key: &'a str,
}

impl<'a> ReviewPass<'a> {
    pub fn of(key: &'a str) -> ReviewPass<'a> {
        ReviewPass { key }
    }

    pub fn key(&self) -> &str {
        self.key
    }

    pub fn keys_in(ctx: &Ctx, state: &str) -> Result<Vec<String>, Failure> {
        Ok(door::KeyState::list(ctx.conn, ctx.reg, Some(PASS))?
            .into_iter()
            .filter(|kept| kept.state == state)
            .map(|kept| kept.key)
            .collect())
    }

    pub(crate) fn free_in(ctx: &Ctx, state: &str) -> Result<Vec<String>, Failure> {
        let running = ctx.reg.running();
        let mut keys = Self::keys_in(ctx, state)?;
        keys.retain(|key| !running.contains(key));
        Ok(keys)
    }

    pub fn state(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        self.state_in(ctx.conn)
    }

    pub fn state_in(&self, conn: &Db) -> Result<Option<String>, Failure> {
        Ok(door::Kept::read(conn, PASS, self.key)?.map(|kept| kept.state))
    }

    pub fn version(&self, ctx: &Ctx) -> Result<i64, Failure> {
        Ok(door::Kept::read(ctx.conn, PASS, self.key)?.map_or(0, |kept| kept.version))
    }

    pub fn assert_version(&self, ctx: &Ctx, expected: i64) -> Result<(), Failure> {
        let actual = self.version(ctx)?;
        if actual != expected {
            return Err(stale(format!(
                "{}: it changed meanwhile (was v{expected}, now v{actual}): read it again",
                self.key
            )));
        }
        Ok(())
    }

    pub fn advance(&self, ctx: &mut Ctx, event: PassEvent, who: Who) -> Result<Moved, Failure> {
        let moved = Machine::<Pass>::read(ctx.conn, self.key)?
            .advance(event, who)
            .why(event.as_str())
            .job((event == PassEvent::Start).then_some(Job::Review.kind()))
            .send(ctx.conn, ctx.reg, ctx.now)?;
        if event == PassEvent::Resume {
            Claim::refresh(ctx.conn, self.key, ctx.now)?;
        }
        Ok(moved)
    }

    pub fn queue(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        self.queue_pass(ctx)?;
        self.enter_review(ctx)
    }

    pub fn queue_short(&self, ctx: &mut Ctx, short: &str) -> Result<(), Failure> {
        self.queue_pass(ctx)?;
        keep::Keep::on(ctx.conn).note_put(PASS_SHORT, self.key, short)
    }

    fn queue_pass(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        door::Kept::forget(ctx.conn, PASS, self.key)?;
        for kind in [PASS_SESSION, BY_HAND, RESUME, NEWS, PASS_SHORT] {
            keep::Keep::on(ctx.conn).note_del(kind, self.key)?;
        }
        self.advance(ctx, PassEvent::Queue, Who::App).map(|_| ())
    }

    fn enter_review(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, self.key)?;
        if pr.is_waiting() && !ctx.picture(self.key)?.mine {
            pr.start_review(ctx, Who::App, "a pass is queued")?;
        }
        Ok(())
    }

    pub fn session(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        self.session_in(ctx.conn)
    }

    pub fn session_in(&self, conn: &Db) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PASS_SESSION, self.key)
    }

    pub fn set_session(&self, ctx: &mut Ctx, id: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(PASS_SESSION, self.key, id)
    }

    pub fn started(&self, ctx: &mut Ctx, id: &str, by_hand: bool) -> Result<(), Failure> {
        let key = self.key;
        keep::Keep::on(ctx.conn).note_put(PASS_SESSION, key, id)?;
        let picture = ctx.picture(key)?;
        let head = picture.head;
        let head_str = head.as_ref().map_or("", prw_types::CommitSha::as_str);
        keep::Keep::on(ctx.conn).note_put(READ, key, head_str)?;
        let before = keep::Keep::on(ctx.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<Mark>(&mark).ok())
            .unwrap_or_default();
        for one in Wrongs::resolved_unchanged(&before, head_str, &picture.resolved) {
            crate::wrongs::Wrong {
                pr: key,
                head: head_str,
                finding: &one.text,
                how: "resolved by the author",
            }
            .add(ctx.conn, ctx.now);
        }
        let mark = Mark {
            head,
            at: clock::stamp(ctx.now),
            resolved: picture
                .resolved
                .into_iter()
                .chain(picture.others_resolved)
                .map(|one| one.id)
                .collect(),
            others: true,
            read: Vec::new(),
        };
        keep::Keep::on(ctx.conn).note_put(
            PASS_MARK,
            key,
            &serde_json::to_string(&mark).unwrap_or_default(),
        )?;
        keep::Keep::on(ctx.conn).note_del(RESUME, key)?;
        WordsRead::of(key).forget(ctx.conn)?;
        PlanLimit::forget(ctx.conn, key)?;
        if by_hand {
            keep::Keep::on(ctx.conn).note_put(BY_HAND, key, "1")?;
        } else {
            keep::Keep::on(ctx.conn).note_del(BY_HAND, key)?;
        }
        Ok(())
    }

    pub fn head_read(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(READ, self.key)
    }

    pub fn by_hand(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(BY_HAND, self.key)?
            .is_some())
    }

    pub fn ended_on(&self, ctx: &mut Ctx, head: &str) -> Result<(), Failure> {
        self.finish_cleanup(ctx, Some(head))
    }

    pub fn stopped_on(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let head = match ctx.picture(self.key) {
            Ok(picture) if picture.mine => Some(
                self.head_read(ctx)?
                    .unwrap_or_else(|| picture.head_str().to_string()),
            ),
            _ => None,
        };
        self.finish_cleanup(ctx, head.as_deref())
    }

    fn finish_cleanup(&self, ctx: &mut Ctx, head: Option<&str>) -> Result<(), Failure> {
        let key = self.key;
        if keep::Keep::on(ctx.conn)
            .note_get(PASS_SHORT, key)?
            .is_some()
        {
            return keep::Keep::on(ctx.conn).note_del(PASS_SHORT, key);
        }
        StagedUnread::clear(ctx.conn, key)?;
        let began = keep::Keep::on(ctx.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|mark| serde_json::from_str::<Mark>(&mark).ok())
            .map(|mark| mark.at);
        Debate::of(key).pass_ended(ctx.conn, began.as_deref())?;
        if let Some(head) = head {
            PassEnded::keep(ctx.conn, key, head, ctx.now)?;
        }
        keep::Keep::on(ctx.conn).note_del(NEWS, key)?;
        keep::Keep::on(ctx.conn).note_del(RESUME, key)
    }

    pub fn news_put(&self, ctx: &mut Ctx, since: &Mark) -> Result<(), Failure> {
        let kept = serde_json::to_string(since).unwrap_or_default();
        keep::Keep::on(ctx.conn).note_put(NEWS, self.key, &kept)
    }

    pub fn news(&self, ctx: &Ctx) -> Result<Option<Mark>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(NEWS, self.key)?
            .map(|kept| serde_json::from_str(&kept).unwrap_or_default()))
    }

    pub fn ended_head(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(PASS_ENDED, self.key)
    }

    pub fn resume_next(&self, ctx: &mut Ctx, after: Option<&str>) -> Result<(), Failure> {
        match after {
            Some(after) => keep::Keep::on(ctx.conn).note_put(RESUME, self.key, after),
            None => keep::Keep::on(ctx.conn).note_del(RESUME, self.key),
        }
    }

    pub fn resumes_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let Some(after) = keep::Keep::on(ctx.conn).note_get(RESUME, self.key)? else {
            return Ok(false);
        };
        Ok(after.is_empty() || !ReviewPass::keys_in(ctx, "queued")?.contains(&after))
    }

    pub fn goes_on_next(&self, ctx: &Ctx) -> Result<bool, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(RESUME, self.key)?
            .is_some())
    }
}

impl ReviewPass<'_> {
    pub(crate) fn ending(&self, ctx: &Ctx) -> Result<Option<Ending>, Failure> {
        let machine = Machine::<Pass>::read(ctx.conn, self.key())?;
        let Some(row) = machine
            .row()
            .filter(|_| machine.state() == Some(Pass::Ending))
        else {
            return Ok(None);
        };
        let moves = MoveRow::after_last(ctx.conn, PASS, self.key(), PassEvent::End.as_str())?;
        let last = moves.last();
        Ok(Some(Ending {
            version: row.version,
            since: row.since,
            last: last
                .map_or(PassEvent::End.as_str(), |one| one.event.as_str())
                .into(),
            receipts: moves
                .iter()
                .filter(|one| {
                    matches!(
                        PassEvent::parse(&one.event),
                        Some(
                            PassEvent::LockOff
                                | PassEvent::Verdict
                                | PassEvent::Note
                                | PassEvent::Mark
                        )
                    )
                })
                .map(|one| (one.event.clone(), one.why.clone()))
                .collect(),
            failed: last
                .filter(|one| one.event == PassEvent::Fail.as_str())
                .map(|one| one.why.clone()),
        }))
    }

    pub(crate) fn receipt(
        &self,
        ctx: &mut Ctx,
        event: PassEvent,
        version: i64,
        why: &str,
    ) -> Result<i64, Failure> {
        let machine = Machine::<Pass>::read(ctx.conn, self.key())?;
        match machine
            .advance(event, Who::App)
            .why(why)
            .pinned(Some(version))
            .send(ctx.conn, ctx.reg, ctx.now)?
        {
            Moved::Moved { version, .. } | Moved::Same { version, .. } => Ok(version),
        }
    }

    pub(crate) fn keep_run(&self, ctx: &mut Ctx, claim: &Claim) {
        let findings = Runs::posted(ctx.conn, self.key()).unwrap_or_default();
        Runs::end(
            ctx,
            self.key(),
            &Ended {
                session: &claim.session,
                head: &claim.head,
                private: false,
                how: How::Finished { findings },
            },
        )
        .or_log("end review run");
    }

    pub fn end_pending(&self, ctx: &Ctx) -> bool {
        self.ending(ctx)
            .ok()
            .flatten()
            .is_some_and(|ending| ending.failed.is_none())
    }

    pub fn end_waiting(&self, ctx: &Ctx) -> Option<String> {
        let ending = self.ending(ctx).ok().flatten()?;
        Some(match ending.failed {
            None => "pass end: posting, not finished".into(),
            Some(line) => format!("pass end: failed, {line}"),
        })
    }

    pub(crate) fn done(&self, ctx: &mut Ctx, session: &str) -> Result<bool, Failure> {
        let by = match self.state(ctx)?.as_deref() {
            Some("running") => Who::Session(session),
            Some("ending") => Who::App,
            _ => return Ok(false),
        };
        self.advance(ctx, PassEvent::Done, by)?;
        Ok(true)
    }

    pub(crate) fn settle(&self, ctx: &mut Ctx, session: &str, head: &str) -> Result<(), Failure> {
        if self.done(ctx, session)? {
            WordsRead::of(self.key).onto_mark(ctx.conn)?;
            self.ended_on(ctx, head)?;
            Close::pass_ended(ctx, self.key())?;
            let word = if Runs::posted(ctx.conn, self.key())? > 0 {
                "findings"
            } else {
                "nothing"
            };
            self.review_over(ctx, word)?;
        }
        Ok(())
    }

    fn review_over(&self, ctx: &mut Ctx, word: &str) -> Result<(), Failure> {
        let Ok(pr) = PullRequest::load(ctx, self.key()) else {
            return Ok(());
        };
        let kept = pr.kept();
        if pr.is_in_review() && kept.job.starts_with("review-") && !ctx.picture(self.key())?.mine {
            PullRequest::done(ctx, self.key(), word, &kept.job)?;
        }
        Ok(())
    }
}

pub fn register(registry: &mut Registry) {
    registry.add(table());
}

fn table() -> TableDef {
    table_of::<Pass>()
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
