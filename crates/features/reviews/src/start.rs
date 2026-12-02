use prw_core::claudecli::ClaudeCli;
use prw_core::notify::HostNotifier;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::{door, keep};
use prw_errors::Report;

use prw_core::pass::PassEvent;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::wire::{self, Failure};
use prw_pr::engine::{Ctx, PASS};
use prw_pr::picture::Picture;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;

use crate::act::Act;
use crate::closes::Close;
use crate::holds::Hold;
use crate::mine::PrivateReview;
use crate::pass::ReviewPass;
use crate::plan::PlanLimit;
use crate::queue::Entry;
use crate::refschange::RefsChange;
use crate::rules::Rules;
use crate::textpass::TextPass;
use crate::ticketprint::{Decided, TicketPrint};
use crate::time::Day;
use crate::Error;

pub const PRS: &str = "prs";
pub const MINE: &str = "mine";

pub const NOT_A_CHECKOUT: &str = "Your folder is not a git repo: `git show`, `git diff` and `gh pr view` without `-R <repo>` fail there. \
Name the repo in each `gh` call (`-R {gh_repo}`), and read the change and the code with `prw read code`; a file at the PR's head: `prw read pr {repo} {number} file <path>`; a search there: `prw read pr {repo} {number} grep <pattern>`. \
Another watched repo's full name is the first line of `prw read log <repo>` (`gh -R <that name>`): never guess it or search for it.";

const FAULT_KIND: &str = "pass start fault";
const FAULT_WAIT: i64 = 600;

pub struct Start;

#[derive(Clone, Copy)]
pub(crate) enum Seen {
    Short,
    Mine { text_only: bool, recheck: bool },
    Others { ended: bool, by_hand: bool },
}

impl Seen {
    fn pass(self) -> Pass {
        match self {
            Seen::Mine {
                text_only: true, ..
            } => Pass::Description,
            Seen::Mine { recheck: true, .. } => Pass::MineRecheck,
            Seen::Mine { .. } => Pass::MineFirst,
            Seen::Others {
                ended: true,
                by_hand: false,
            } => Pass::Recheck,
            Seen::Short | Seen::Others { .. } => Pass::Full,
        }
    }
}

impl Start {
    pub fn queue_of(ctx: &Ctx, key: &str) -> &'static str {
        if ctx.picture(key).is_ok_and(|picture| picture.mine) {
            MINE
        } else {
            PRS
        }
    }

    fn first_words(
        repo: &str,
        gh_repo: &str,
        number: &str,
        head: &str,
        by_hand: bool,
        news: &[String],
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
        Self::not_a_checkout(repo, gh_repo, number)
    )
    }

    pub fn not_a_checkout(repo: &str, gh_repo: &str, number: &str) -> String {
        NOT_A_CHECKOUT
            .replace("{gh_repo}", gh_repo)
            .replace("{repo}", repo)
            .replace("{number}", number)
    }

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
        if let Some(held) = prw_usage::hold::Hold::new(state_dir, &ClaudeCli, &HostNotifier)
            .check(ctx.conn, "review", ctx.now, &passes)?
        {
            holds.push(Hold {
                limit: Some(held.limit.into()),
                ..hold("usage", held.until)
            });
        }
        Ok(holds)
    }

    pub fn running(ctx: &Ctx) -> Result<Vec<String>, Failure> {
        ReviewPass::keys_in(ctx, "running")
    }

    pub fn running_in(ctx: &Ctx, queue: &str) -> Result<Vec<String>, Failure> {
        Ok(Self::running(ctx)?
            .into_iter()
            .filter(|key| Self::queue_of(ctx, key) == queue)
            .collect())
    }

    pub fn workers(ctx: &Ctx, state_dir: &StateDir) -> Result<Vec<String>, Failure> {
        let mut prs = Self::running(ctx)?;
        let paused = ReviewPass::keys_in(ctx, "paused")?;
        let host = SessionHost::new(state_dir);
        let close = Close::of(state_dir, &host, &HostPrograms);
        for session in Record::live(ctx.conn).map_err(wire::refused)? {
            let pr = session.pr;
            if !pr.is_empty()
                && !prs.contains(&pr)
                && close
                    .holders(ctx, &pr)?
                    .iter()
                    .any(|holder| holder.takes_worker(&paused, &pr))
            {
                prs.push(pr);
            }
        }
        prs.sort();
        Ok(prs)
    }

    pub fn workers_in(
        ctx: &Ctx,
        state_dir: &StateDir,
        queue: &str,
    ) -> Result<Vec<String>, Failure> {
        Ok(Self::workers(ctx, state_dir)?
            .into_iter()
            .filter(|key| Self::queue_of(ctx, key) == queue)
            .collect())
    }

    pub fn free(ctx: &Ctx, state_dir: &StateDir, queue: &str) -> Result<usize, Failure> {
        Ok(Rules::at_once(state_dir, queue)
            .saturating_sub(Self::workers_in(ctx, state_dir, queue)?.len()))
    }

    fn seen(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        by_hand: bool,
        short: bool,
    ) -> Result<Seen, Failure> {
        if short {
            return Ok(Seen::Short);
        }
        if !picture.mine {
            let ended = ReviewPass::of(key)
                .ended_head(ctx)?
                .is_some_and(|head| !head.is_empty());
            return Ok(Seen::Others { ended, by_hand });
        }
        let other = TicketPrint::marked(ctx.conn, key).is_some()
            || RefsChange::marked(ctx.conn, key).is_some();
        let decided = Decided::at(ctx.conn, key);
        let since = PrivateReview::since(picture, decided.as_deref());
        Ok(Seen::Mine {
            text_only: TextPass::text_only(ctx.conn, key, &picture.head, other),
            recheck: PrivateReview::rechecks(since, &picture.head, decided.is_some()),
        })
    }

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
            PrivateReview::first_words(repo, &gh_repo, &number)
        } else {
            let news = ReviewPass::of(key)
                .news(ctx)?
                .map(|since| picture.told_since(&picture.counted_from(since)).names())
                .unwrap_or_default();
            Self::first_words(repo, &gh_repo, &number, &picture.head, by_hand, &news)
        };
        let pass = Self::seen(ctx, key, &picture, by_hand, short.is_some())?.pass();
        let job = Job {
            kind: Kind::Review,
            repo,
            pr: &number,
            ticket: if picture.mine { &picture.ticket } else { "" },
            folder: None,
            input: &words,
            short: short.is_some(),
            pass,
        };
        let host = SessionHost::new(state_dir);
        let go = || {
            if picture.mine {
                Launcher::of(state_dir, &host, &HostPrograms).start_resuming(&job)
            } else {
                Launcher::of(state_dir, &host, &HostPrograms).start(&job)
            }
        };
        let mut started = go()?;
        if let Started::Has(older) = &started {
            if Close::of(state_dir, &host, &HostPrograms).replace(ctx, key, older)? {
                started = go()?;
            }
        }
        match started {
            Started::Started(id) => {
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

    pub fn resume(ctx: &mut Ctx, sessions: &dyn Sessions, key: &str) -> Result<(), Failure> {
        let pass = ReviewPass::of(key);
        pass.advance(ctx, PassEvent::Resume, Who::App)?;
        Hold::clear(ctx.conn, key)?;
        pass.resume_next(ctx, None)?;
        Self::tell(ctx, sessions, key, "continue");
        Ok(())
    }

    pub fn tell(ctx: &Ctx, sessions: &dyn Sessions, key: &str, text: &str) {
        let session = ReviewPass::of(key)
            .session(ctx)
            .ok()
            .flatten()
            .and_then(|id| Record::get(ctx.conn, &id).ok().flatten());
        if let Some(session) = session {
            let _ = sessions.send(&session.host, text);
        }
    }

    pub fn next(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let rules = Rules::read(state_dir);
        let working = Self::workers(ctx, state_dir)?;
        let mut free = std::collections::HashMap::new();
        for queue in [PRS, MINE] {
            free.insert(queue, Self::free(ctx, state_dir, queue)?);
        }
        let host = SessionHost::new(state_dir);
        for key in ReviewPass::keys_in(ctx, "paused")? {
            let workers = free.entry(Self::queue_of(ctx, &key)).or_default();
            if *workers > 0 && ReviewPass::of(&key).resumes_next(ctx)? {
                Self::resume(ctx, &host, &key)?;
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
            if !rules.background && entry.asked.is_none() {
                continue;
            }
            let holds = Self::holds_for(ctx, state_dir, &rules, entry)?;
            Hold::put(ctx.conn, &key, holds.clone())?;
            let workers = free.entry(Self::queue_of(ctx, &key)).or_default();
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

    fn fault_due(since: i64, now: i64, reported: Option<i64>) -> bool {
        now - since >= FAULT_WAIT && reported != Some(since)
    }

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
