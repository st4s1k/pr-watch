use prw_answers::cardrun::{
    CardRunState, DidEntry, ReviewedRun, RunLock, RunProgress, RunStepInfo,
};
use prw_core::log::OrLog;
use prw_pr::engine::{Ctx, REVIEW_MOVES};
use prw_sessions::did::Done;
use prw_store::pass::PRIVATE;
use prw_store::store::Db;
use prw_store::{door, keep};
use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::lock::Lock;
use crate::lock::STEPS;
use crate::pass::ReviewPass;
use crate::passsteps::{Ending, Pass};

const COMMENTS: &str = "review-comments";
const RUNS: &str = "review-runs";
const KEEP: usize = 200;
pub const PRIVATE_FIRST: usize = 3;

pub enum How {
    Finished { findings: usize },
    Stopped { why: String },
}

pub struct Ended<'a> {
    pub session: &'a str,
    pub head: &'a str,
    pub private: bool,
    pub how: How,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RunSide {
    Theirs,
    Mine,
}

pub struct Runs;

impl Runs {
    pub(crate) fn moves(conn: &Db, key: &str) -> Result<Vec<(usize, i64)>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(REVIEW_MOVES, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    fn put_moves(conn: &mut Db, key: &str, moves: &[(usize, i64)]) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(REVIEW_MOVES, key, &json!(moves).to_string())
    }

    pub fn begin(ctx: &mut Ctx, key: &str, session: &str, first: usize) -> Result<(), Failure> {
        let now = ctx.now;
        Done::clear(ctx.conn, session).map_err(usage)?;
        Self::put_moves(ctx.conn, key, &[(first, now)])?;
        keep::Keep::on(ctx.conn).note_put(COMMENTS, key, "0")
    }

    pub fn clear(conn: &mut Db, key: &str, session: &str) -> Result<(), Failure> {
        Done::clear(conn, session).map_err(usage)?;
        keep::Keep::on(conn).note_del(REVIEW_MOVES, key)?;
        keep::Keep::on(conn).note_del(COMMENTS, key)
    }

    pub fn moved(ctx: &mut Ctx, key: &str, step: usize) -> Result<(), Failure> {
        let (now, step) = (ctx.now, step.clamp(1, STEPS.len()));
        let mut kept = Self::moves(ctx.conn, key)?;
        if kept.last().is_some_and(|(last, _)| *last != step) {
            kept.push((step, now));
            Self::put_moves(ctx.conn, key, &kept)?;
        }
        Ok(())
    }

    pub fn commented(ctx: &mut Ctx, key: &str, more: usize) -> Result<(), Failure> {
        let total = Self::posted(ctx.conn, key)? + more;
        keep::Keep::on(ctx.conn).note_put(COMMENTS, key, &total.to_string())
    }

    pub fn posted(conn: &Db, key: &str) -> Result<usize, Failure> {
        Ok(Self::counted(conn, key)?.unwrap_or_default())
    }

    pub(crate) fn counted(conn: &Db, key: &str) -> Result<Option<usize>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(COMMENTS, key)?
            .and_then(|text| text.parse().ok()))
    }

    fn plural(count: usize) -> String {
        format!("{count} finding{}", if count == 1 { "" } else { "s" })
    }

    fn built(ctx: &Ctx, key: &str, ended: &Ended) -> Result<Option<Value>, Failure> {
        let moves = Self::moves(ctx.conn, key)?;
        let began = match moves.first() {
            Some(&(_, began)) => began,
            None if matches!(ended.how, How::Stopped { .. }) => ended
                .session
                .parse()
                .ok()
                .and_then(|sid| {
                    prw_sessions::record::Record::get(ctx.conn, &sid)
                        .ok()
                        .flatten()
                })
                .map_or(ctx.now, |session| session.began),
            None => return Ok(None),
        };
        let rows = Done::of(ctx.conn, ended.session).map_err(usage)?;
        let skips: &[(usize, &str)] = if ended.private { &PRIVATE } else { &[] };
        let pass = Pass {
            moves: &moves,
            skips,
        };
        let why = match &ended.how {
            How::Stopped { why } => Some(why.clone()),
            How::Finished { .. } => None,
        };
        let (ending, findings) = match &ended.how {
            How::Stopped { .. } => (Ending::Stopped, 0),
            How::Finished { findings } => {
                let last = if ended.private {
                    PRIVATE_FIRST + 1
                } else {
                    STEPS.len()
                };
                (
                    Ending::Finished {
                        last,
                        comments: *findings,
                    },
                    *findings,
                )
            }
        };
        let (outcome, tone) = match (&ending, findings) {
            (Ending::Stopped, _) => ("stopped".to_string(), "red"),
            (_, 0) => ("nothing new".to_string(), "green"),
            (_, count) => (Self::plural(count), "amber"),
        };
        let steps = pass.steps(&rows, &ending);
        let mut built = json!({
            "kind": if ended.private { "private" } else { "full" }, "head": ended.head.chars().take(7).collect::<String>(),
            "startedAt": clock::stamp(began), "endedAt": clock::stamp(ctx.now),
            "outcome": outcome, "tone": tone, "findings": findings,
            "title": ending.title(&steps), "steps": steps, "did": pass.did(&rows),
        });
        if let Some(why) = why {
            built["why"] = json!(why);
        }
        Ok(Some(built))
    }

    fn summary(run: &Value) -> Value {
        let mut summary = json!({
            "at": run["endedAt"], "head": run["head"], "outcome": run["outcome"], "tone": run["tone"],
            "findings": run["findings"], "kind": run["kind"],
        });
        if !run["why"].is_null() {
            summary["why"] = run["why"].clone();
        }
        summary
    }

    pub fn end(ctx: &mut Ctx, key: &str, ended: &Ended) -> Result<(), Failure> {
        let Some(run) = Self::built(ctx, key, ended)? else {
            return Ok(());
        };
        let at = run["endedAt"].as_str().unwrap_or_default().to_string();
        keep::Keep::on(ctx.conn).note_put(
            keep::REVIEW_RUN,
            &format!("{key}@{at}"),
            &run.to_string(),
        )?;
        let mut listed = Self::list(ctx.conn, key)?;
        listed.retain(|one| one["at"] != run["endedAt"]);
        listed.insert(0, Self::summary(&run));
        while listed.len() > KEEP {
            let oldest = listed.iter().rposition(|one| one["findings"] == 0);
            let gone = listed.remove(oldest.unwrap_or(listed.len() - 1));
            let name = format!("{key}@{}", gone["at"].as_str().unwrap_or_default());
            keep::Keep::on(ctx.conn).note_del(keep::REVIEW_RUN, &name)?;
        }
        keep::Keep::on(ctx.conn).note_put(RUNS, key, &json!(listed).to_string())?;
        Done::clear(ctx.conn, ended.session).map_err(usage)?;
        keep::Keep::on(ctx.conn).note_del(REVIEW_MOVES, key)?;
        keep::Keep::on(ctx.conn).note_del(COMMENTS, key)
    }

    pub(crate) fn last_step(conn: &Db, key: &str) -> Option<&'static str> {
        let moves = Self::moves(conn, key).ok()?;
        let &(step, _) = moves.last()?;
        STEPS.get(step.checked_sub(1)?).copied()
    }

    pub fn stopped(ctx: &mut Ctx, key: &str, private: bool, why: &str) {
        let pass = ReviewPass::of(key);
        let session = pass.session(ctx).ok().flatten().unwrap_or_default();
        let head = pass.head_read(ctx).ok().flatten().unwrap_or_default();
        let ended = Ended {
            session: &session,
            head: &head,
            private,
            how: How::Stopped {
                why: why.to_string(),
            },
        };
        Self::end(ctx, key, &ended).or_log("end review run");
    }

    pub fn list(conn: &Db, key: &str) -> Result<Vec<Value>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(RUNS, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    pub fn one(conn: &Db, key: &str, at: &str) -> Result<Option<Value>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(keep::REVIEW_RUN, &format!("{key}@{at}"))?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }

    fn shown(mut moves: Vec<(usize, i64)>, ending: Option<i64>) -> Vec<(usize, i64)> {
        let last = moves.last().map_or(0, |&(step, _)| step);
        if let Some(at) = ending.filter(|_| last < STEPS.len()) {
            moves.push((STEPS.len(), at));
        }
        moves
    }

    #[cfg(test)]
    fn running(moves: &[(usize, i64)], rows: &[Done], private: bool) -> Vec<Value> {
        let skips: &[(usize, &str)] = if private { &PRIVATE } else { &[] };
        Pass { moves, skips }.steps(rows, &Ending::Running)
    }

    fn running_typed(moves: &[(usize, i64)], rows: &[Done], private: bool) -> Vec<RunStepInfo> {
        let skips: &[(usize, &str)] = if private { &PRIVATE } else { &[] };
        Pass { moves, skips }.steps_typed(rows, &Ending::Running)
    }

    fn progress_typed(
        conn: &Db,
        key: &str,
        ending: bool,
        private: bool,
    ) -> Result<Option<RunProgress>, Failure> {
        let kept = Self::moves(conn, key)?;
        let began = kept.last().map_or(0, |&(_, at)| at);
        let ended_at = if ending {
            let row = door::Kept::read(conn, crate::pass::PASS, key)?;
            Some(row.map_or_else(clock::now, |row| row.since))
        } else {
            None
        };
        let moves = Self::shown(kept, ended_at);
        let Some(&(step, _)) = moves.last() else {
            return Ok(None);
        };
        let session = ReviewPass::of(key).session_in(conn)?.unwrap_or_default();
        let rows = Done::of(conn, &session).map_err(usage)?;
        let steps = Self::running_typed(&moves, &rows, private);
        let pass = Pass {
            moves: &moves,
            skips: &[],
        };
        let lock = Lock::get(conn, key)?.unwrap_or_default();
        let changed = rows.last().map_or(0, |row| row.at).max(lock.at).max(began);
        let detail = if ending { String::new() } else { lock.detail };
        Ok(Some(RunProgress {
            step,
            of: STEPS.len(),
            name: STEPS[step - 1].to_string(),
            detail,
            waiting: None,
            actions: steps[step - 1].actions,
            steps,
            did: pass.did_typed(&rows),
            changed_at: clock::stamp(changed),
        }))
    }

    fn lock_of_typed(progress: &RunProgress, now: i64) -> RunLock {
        let age = clock::parse(&progress.changed_at).map_or(0, |at| (now - at).max(0));
        let state = match age {
            age if age >= clock::LOCK_STUCK => "stuck",
            age if age >= clock::LOCK_SLOW => "slow",
            _ => "ok",
        };
        RunLock {
            changed_at: progress.changed_at.clone(),
            age,
            state: state.to_string(),
            local: true,
            step: progress.step,
            of: progress.of,
            name: progress.name.clone(),
            detail: progress.detail.clone(),
            waiting: progress.waiting.clone(),
            actions: progress.actions,
            steps: progress.steps.clone(),
            did: progress.did.clone(),
        }
    }

    fn reviewed_typed(conn: &Db, key: &str) -> Result<Option<ReviewedRun>, Failure> {
        let last = Self::list(conn, key)?
            .into_iter()
            .next()
            .filter(|last| last["tone"] != "red");
        let run = match last {
            Some(last) => Self::one(conn, key, last["at"].as_str().unwrap_or_default())?,
            None => None,
        };
        Ok(run.map(|run| {
            let steps: Vec<RunStepInfo> = run["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|step| serde_json::from_value(step.clone()).ok())
                .collect();
            let did: Vec<DidEntry> = run["did"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(DidEntry::from_json)
                .collect();
            ReviewedRun {
                steps,
                title: run["title"].as_str().unwrap_or_default().to_string(),
                did,
                started_at: run["startedAt"].as_str().unwrap_or_default().to_string(),
                ended_at: run["endedAt"].as_str().unwrap_or_default().to_string(),
                head: run["head"].as_str().unwrap_or_default().to_string(),
            }
        }))
    }

    pub fn for_pr(
        conn: &Db,
        key: &str,
        reviewing: bool,
        ending: bool,
        has_past: bool,
        side: RunSide,
    ) -> Result<CardRunState, Failure> {
        let mut run = CardRunState::default();
        if reviewing {
            if let Some(progress) = Self::progress_typed(conn, key, ending, side == RunSide::Mine)?
            {
                run.lock = Some(Self::lock_of_typed(&progress, clock::now()));
                run.progress = Some(progress);
            }
        }
        if has_past {
            run.reviewed = Self::reviewed_typed(conn, key)?;
        }
        Ok(run)
    }

    fn apply_json(conn: &Db, card: &mut Value, side: RunSide) -> Result<(), Failure> {
        let number = prw_types::PrNumber::new(card["number"].as_u64().unwrap_or(0));
        let key = card["repo"]
            .as_str()
            .unwrap_or_default()
            .parse()
            .map_or_else(|_| PrKey::empty(number), |repo| PrKey::new(repo, number))
            .to_string();
        let reviewing = card["background"]["phase"] == "reviewing";
        let ending = card["background"]["ending"] == true;
        let has_past = card["past"].is_object();
        let found = Self::for_pr(conn, &key, reviewing, ending, has_past, side)?;
        if let Some(lock) = &found.lock {
            card["lock"] = lock.json();
        }
        if let Some(progress) = &found.progress {
            card["background"]["progress"] = progress.json();
        }
        if let Some(reviewed) = &found.reviewed {
            card["past"]["reviewed"] = reviewed.json();
        }
        Ok(())
    }

    pub fn on_my_prs(conn: &Db, state: &mut Value) -> Result<(), Failure> {
        for card in state["myPrs"].as_array_mut().into_iter().flatten() {
            Self::apply_json(conn, card, RunSide::Mine)?;
        }
        Ok(())
    }

    pub fn on_cards(conn: &Db, state: &mut Value) -> Result<(), Failure> {
        for list in state["repos"].as_array_mut().into_iter().flatten() {
            for card in list["prs"].as_array_mut().into_iter().flatten() {
                Self::apply_json(conn, card, RunSide::Theirs)?;
            }
        }
        Self::on_my_prs(conn, state)
    }
}

#[cfg(test)]
#[path = "tests/runs.rs"]
mod tests;
