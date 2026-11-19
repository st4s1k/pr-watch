//! Starting passes: what holds a queued pass, and the turn of the queue when a worker is free. A paused pass that goes
//! on next takes the free worker before the queue does.
use prw_core::prkey::PrKey;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::{door, keep};
use prw_errors::Report;

use prw_core::pass::PassEvent;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::wire::{self, Failure};
use prw_pr::engine::{Ctx, PASS};
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::record::Record;

use crate::act::Act;
use crate::closes::Close;
use crate::holds::Hold;
use crate::mine::PrivateReview;
use crate::pass::ReviewPass;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::rules::Rules;
use crate::time::Day;
use crate::Error;

/// The queue the passes of other people's PRs are in.
pub const PRS: &str = "prs";
/// The queue of the private reviews of your own PRs.
pub const MINE: &str = "mine";

/// Said in every review's first words: its folder is no checkout, so the plain git and `gh` forms of the skill fail.
pub const NOT_A_CHECKOUT: &str = "Your folder is not a git repo: `git show`, `git diff` and `gh pr view` without `-R <repo>` fail there. \
Name the repo in each `gh` call (`-R {gh_repo}`), and read the change and the code with `prw read code`; a file at the PR's head: `prw read pr {repo} {number} file <path>`; a search there: `prw read pr {repo} {number} grep <pattern>`. \
Another watched repo's full name is the first line of `prw read log <repo>` (`gh -R <that name>`): never guess it or search for it.";

/// The sessions that work for a PR: a review, fix, conflict or check session that is starting, working or waiting for
/// approval. An idle one, a paused review's and a ticket's plan, build or chat session work for none.
const WORKING: [Kind; 4] = [Kind::Review, Kind::Fix, Kind::Conflict, Kind::Check];

const FAULT_KIND: &str = "pass start fault";
const FAULT_WAIT: i64 = 600;

/// The passes of the queue: who holds a worker, who starts next, and what a started pass is told.
pub struct Start;

impl Start {
    /// The queue a PR's pass is in: yours (private) or someone else's.
    pub fn queue_of(ctx: &Ctx, key: &str) -> &'static str {
        if ctx.picture(key).is_ok_and(|picture| picture.mine) {
            MINE
        } else {
            PRS
        }
    }

    /// The first words of another person's review: the head, and a new pass; `--full` when it was asked for by hand, so
    /// `start-pass` does not refuse a Not reviewed PR or a head reviewed before. A pass for news says so, so it is not
    /// taken for a duplicate.
    fn first_words(
        (repo, gh_repo): (&str, &str),
        number: &str,
        head: &str,
        (by_hand, news): (bool, &[String]),
    ) -> String {
        let since = if news.is_empty() {
            String::new()
        } else {
            format!(
            " It is for what came since your review of {}: {} (a reply, a review or a resolved thread), not a duplicate. Read that, then end as usual, also when it asks for nothing.",
            &head[..head.len().min(7)],
            news.join(", ")
        )
        };
        format!(
        "The PR is at head {head}. Run a new pass: `prw review start-pass {repo} {number}{}`.{since} {}",
        if by_hand { " --full" } else { "" },
        Self::not_a_checkout((repo, gh_repo), number)
    )
    }

    /// `NOT_A_CHECKOUT` for one PR: `repo` is its short name, `gh_repo` what `gh -R` takes.
    pub fn not_a_checkout((repo, gh_repo): (&str, &str), number: &str) -> String {
        NOT_A_CHECKOUT
            .replace("{gh_repo}", gh_repo)
            .replace("{repo}", repo)
            .replace("{number}", number)
    }

    /// Why `entry` cannot start now: Claude's plan limit, outside the working hours (a Review now ignores them), the day's
    /// limit, the author's quiet time and the limits of Settings › Usage.
    pub fn holds_for(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        rules: &Rules,
        entry: &Entry,
    ) -> Result<Vec<Hold>, Failure> {
        let mut holds = Vec::new();
        let now = ctx.now;
        let hold = |reason: &str, until| Hold {
            reason: reason.into(),
            since: now,
            until: Some(until),
            limit: None,
        };
        // Claude's plan has no room until its reset, for a pass you asked for too
        if let Some(reset) = PlanLimit::until(ctx.conn, now)? {
            holds.push(hold("plan", reset));
        }
        if entry.asked.is_none() {
            if let Some(begins) = Day::hours_begin(rules.hours, ctx.now) {
                holds.push(hold("hours", begins));
            }
        }
        if let Some(until) = entry.quiet_until(rules.quiet).filter(|until| *until > now) {
            holds.push(hold("quiet", until));
        }
        if let Some(max) = rules.max_per_day {
            if Day::started(ctx.conn, ctx.now)? >= max {
                holds.push(hold("limit", Day::midnight(ctx.now)));
            }
        }
        let passes = prw_sessions::usage::SessionUsage::passes(ctx.conn)?;
        if let Some(held) =
            prw_usage::hold::Held::check(ctx.conn, state_dir, "review", ctx.now, &passes)?
        {
            holds.push(Hold {
                limit: Some(held.limit.into()),
                ..hold("usage", held.until)
            });
        }
        Ok(holds)
    }

    /// The passes that run now, in every queue.
    pub fn running(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        ReviewPass::keys_in(ctx, "running")
    }

    /// The passes that run now in one queue.
    pub fn running_in(ctx: &Ctx, queue: &str) -> Result<Vec<String>, Failure> {
        Ok(Self::running(ctx)?
            .into_iter()
            .filter(|key| Self::queue_of(ctx, key) == queue)
            .collect())
    }

    /// The PRs that hold a worker: one with a pass that runs, or with a session that works. A worker is one PR's whole
    /// review flow, so a PR counts once, whatever its sessions.
    pub fn workers(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        let mut prs = Self::running(ctx)?;
        for (pr, _) in Self::working_sessions(ctx)? {
            if !prs.contains(&pr) {
                prs.push(pr);
            }
        }
        prs.sort();
        Ok(prs)
    }

    /// The sessions that work for a PR, as (the PR's key, the session's id).
    fn working_sessions(ctx: &Ctx) -> Result<Vec<(String, String)>, Failure> {
        let paused = ReviewPass::keys_in(ctx, "paused")?;
        let sessions = Record::live(ctx.conn).map_err(wire::refused)?;
        Ok(sessions
            .into_iter()
            .filter(|session| {
                WORKING.contains(&session.kind)
                    && matches!(
                        session.state.as_str(),
                        "starting" | "working" | "waits_for_approval"
                    )
                    && !session.pr.is_empty()
                    && !(session.kind == Kind::Review && paused.contains(&session.pr))
            })
            .map(|session| (session.pr, session.id))
            .collect())
    }

    /// The session that works for `key` and so holds its worker, if one does.
    pub fn holder(ctx: &Ctx, key: &str) -> Result<Option<String>, Failure> {
        Ok(Self::working_sessions(ctx)?
            .into_iter()
            .find(|(pr, _)| pr == key)
            .map(|(_, id)| id))
    }

    /// The PRs that hold a worker of one queue.
    pub fn workers_in(ctx: &Ctx, queue: &str) -> Result<Vec<String>, Failure> {
        Ok(Self::workers(ctx)?
            .into_iter()
            .filter(|key| Self::queue_of(ctx, key) == queue)
            .collect())
    }

    /// Free workers of a queue.
    pub fn free(ctx: &Ctx, state_dir: &StateDir, queue: &str) -> Result<usize, Failure> {
        Ok(Rules::at_once(state_dir, queue).saturating_sub(Self::workers_in(ctx, queue)?.len()))
    }

    /// Start the session of the queued pass `key`. If a newer review replaces its PR's older review session, that one is
    /// closed first. `None`: dropped, or a session holds the PR; its line is logged. `Err`: a real fault.
    pub fn begin(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<Option<String>, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let picture = ctx.picture(key)?;
        let number = number.to_string();
        let by_hand = Entry::get(ctx.conn, key)?.is_some_and(|entry| entry.asked.is_some());
        let short = crate::short::Kind::of(ctx.conn, key);
        if !by_hand
            && short.is_none()
            && !Act::by_itself(ctx, state_dir, &Rules::read(state_dir), key)
        {
            let dropped = ReviewPass::of(key)
                .advance(ctx, PassEvent::Drop, Who::App)
                .and_then(|_| Entry::del(ctx.conn, key))
                .and_then(|()| Hold::clear(ctx.conn, key));
            dropped?;
            prw_core::log::action(&format!(
                "{key} is not reviewed by itself: its pass is dropped"
            ));
            return Ok(None);
        }
        let gh_repo = crate::checkspass::ChecksPass::gh_repo(state_dir, repo);
        let words = if let Some((kind, _)) = short {
            (kind.words)(repo, &number)
        } else if picture.mine {
            PrivateReview::first_words((repo, &gh_repo), &number)
        } else {
            let news = ReviewPass::of(key)
                .news(ctx)?
                .map(|since| picture.told_since(&picture.counted_from(since)).names())
                .unwrap_or_default();
            Self::first_words((repo, &gh_repo), &number, &picture.head, (by_hand, &news))
        };
        let job = Job {
            kind: Kind::Review,
            repo,
            pr: &number,
            // the old app names a review of another's PR `review-<repo>-<PR>`; the ticket is in the name of your own
            ticket: if picture.mine { &picture.ticket } else { "" },
            folder: None,
            input: &words,
            short: short.is_some(),
        };
        let go = || {
            if picture.mine {
                Launcher::of(state_dir).start_resuming(&job)
            } else {
                Launcher::of(state_dir).start(&job)
            }
        };
        let mut started = go()?;
        if let Started::Has(older) = &started {
            if Close::replace(ctx, state_dir, key, older)? {
                started = go()?;
            }
        }
        match started {
            Started::Started(id) => {
                // a private review of your own PR: the PR is In review from its start, never from the press
                if picture.mine {
                    if let Err(why) = PrivateReview::take_for_review(ctx, key) {
                        prw_core::log::action(&format!(
                            "{key}: not moved In review at the start: {}",
                            why.line
                        ));
                    }
                }
                let pass = ReviewPass::of(key);
                let kept = pass
                    .advance(ctx, PassEvent::Start, Who::App)
                    .and_then(|_| pass.started(ctx, &id, by_hand))
                    .and_then(|()| Entry::del(ctx.conn, key))
                    .and_then(|()| Hold::clear(ctx.conn, key))
                    .and_then(|()| Day::count_start(ctx.conn, ctx.now));
                kept?;
                if let Some((kind, _)) = short {
                    Record::relabel(ctx.conn, &id, kind.session)?;
                }
                Ok(Some(id))
            }
            Started::Has(id) => {
                prw_core::log::action(&format!(
                    "{key}: the review did not start: {id} holds {key}"
                ));
                Ok(None)
            }
        }
    }

    /// A paused pass goes on: its session hears "continue".
    pub fn resume(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        pass.advance(ctx, PassEvent::Resume, Who::App)?;
        Hold::clear(ctx.conn, key)?;
        pass.resume_next(ctx, None)?;
        Self::tell(ctx, state_dir, key, "continue");
        Ok(())
    }

    /// Type `text` into the pass's session, if it has one.
    pub fn tell(ctx: &Ctx, state_dir: &StateDir, key: &str, text: &str) {
        let session = ReviewPass::of(key)
            .session(ctx)
            .ok()
            .flatten()
            .and_then(|id| Record::get(ctx.conn, &id).ok().flatten());
        if let Some(session) = session {
            let _ = Client::new(state_dir).send(&session.host, text);
        }
    }

    /// The queue's turn: every free worker takes the paused pass that goes on next, then the first queued pass nothing
    /// holds. Every queued pass keeps its holds as the record says.
    pub fn next(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        let working = Self::workers(ctx)?;
        let mut free = std::collections::HashMap::new();
        for queue in [PRS, MINE] {
            free.insert(queue, Self::free(ctx, state_dir, queue)?);
        }
        for key in ReviewPass::keys_in(ctx, "paused")? {
            let workers = free.entry(Self::queue_of(ctx, &key)).or_default();
            if *workers > 0 && ReviewPass::of(&key).resumes_next(ctx)? {
                Self::resume(ctx, state_dir, &key)?;
                *free.entry(Self::queue_of(ctx, &key)).or_default() -= 1;
            }
        }
        let queued = ReviewPass::keys_in(ctx, "queued")?;
        let entries: Vec<_> = Entry::all(ctx.conn)?
            .into_iter()
            .filter(|(key, _)| queued.contains(key))
            .collect();
        for key in Entry::in_order(entries.clone(), ctx.now, rules.max_wait) {
            let Some((_, entry)) = entries.iter().find(|(name, _)| *name == key) else {
                continue;
            };
            // background off: the pass waits queued, only one you asked for starts
            if !rules.background && entry.asked.is_none() {
                continue;
            }
            let holds = Self::holds_for(ctx, state_dir, &rules, entry)?;
            Hold::put(ctx.conn, &key, holds.clone())?;
            let workers = free.entry(Self::queue_of(ctx, &key)).or_default();
            // a PR that holds a worker already needs no other
            let has = working.contains(&key);
            if !holds.is_empty() || (*workers == 0 && !has) {
                continue;
            }
            match Self::begin(ctx, state_dir, &key) {
                Ok(None) => {}
                Ok(Some(id)) => {
                    if !has {
                        *free.entry(Self::queue_of(ctx, &key)).or_default() -= 1;
                    }
                    prw_core::log::action(&format!("{key}: the review session {id} started"));
                }
                Err(why) => {
                    prw_core::log::action(&format!("{key}: the review did not start: {why}"));
                    Self::note_fault(ctx, state_dir, &key, &why.to_string());
                }
            }
        }
        Ok(())
    }

    /// Whether a pass queued since `since` has waited `FAULT_WAIT` at `now` and is not reported yet (`reported`: the `since`
    /// of the pass that was). A hold is no fault: only a real failure of `begin` comes here. No timer: the pass row's stamp
    /// is the clock.
    fn fault_due(since: i64, now: i64, reported: Option<i64>) -> bool {
        now - since >= FAULT_WAIT && reported != Some(since)
    }

    /// The turn's failure `why` to start the pass of `key`, queued `FAULT_WAIT` ago: the one record in Errors (once per pass,
    /// never at each turn).
    fn note_fault(ctx: &mut Ctx, state_dir: &StateDir, key: &str, why: &str) {
        let Some(since) = door::Kept::read(ctx.conn, PASS, key)
            .ok()
            .flatten()
            .map(|kept| kept.since)
        else {
            return;
        };
        let reported = keep::Keep::on(ctx.conn)
            .note_get(FAULT_KIND, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok());
        if !Self::fault_due(since, ctx.now, reported) {
            return;
        }
        let mut error = Report::new(
            &format!("review-start:{key}"),
            "error",
            &format!("{key}: the review has not started for 10 minutes"),
        );
        error.detail = Some(why.to_string());
        error.send(state_dir);
        let _ = keep::Keep::on(ctx.conn).note_put(FAULT_KIND, key, &since.to_string());
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
