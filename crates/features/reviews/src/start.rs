//! Starting passes: what holds a queued pass, and the turn of the queue when a worker is free. A paused pass that goes
//! on next takes the free worker before the queue does.
use prw_core::prkey::PrKey;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;

use prw_core::pass::PassEvent;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::wire::{self, Failure};
use prw_pr::engine::Ctx;
use prw_sessions::launch::{self, Started};
use prw_sessions::options::Job;
use prw_sessions::record;

use crate::closes;
use crate::holds::{self, Hold};
use crate::pass::ReviewPass;
use crate::queue::{self, Entry};
use crate::rules::{self, Rules};
use crate::startfault;
use crate::{limit, plan, time};

/// The queue the passes of other people's PRs are in.
pub const PRS: &str = "prs";
/// The queue of the private reviews of your own PRs.
pub const MINE: &str = "mine";

/// The queue a PR's pass is in: yours (private) or someone else's.
pub fn queue_of(ctx: &Ctx, key: &str) -> &'static str {
    if ctx.picture(key).is_ok_and(|picture| picture.mine) {
        MINE
    } else {
        PRS
    }
}

/// Said in every review's first words: its folder is no checkout, so the plain git and `gh` forms of the skill fail.
pub const NOT_A_CHECKOUT: &str = "Your folder is not a git repo: `git show`, `git diff` and `gh pr view` without `-R <repo>` fail there. \
Name the repo in each `gh` call (`-R {gh_repo}`), and read the change and the code with `prw read code`; a file at the PR's head: `prw read pr {repo} {number} file <path>`. \
Another watched repo's full name is the first line of `prw read log <repo>` (`gh -R <that name>`): never guess it or search for it.";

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
        not_a_checkout((repo, gh_repo), number)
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
    if let Some(reset) = plan::until(ctx.conn, now)? {
        holds.push(hold("plan", reset));
    }
    if entry.asked.is_none() {
        if let Some(begins) = time::hours_begin(rules.hours, ctx.now) {
            holds.push(hold("hours", begins));
        }
    }
    if let Some(until) = entry.quiet_until(rules.quiet).filter(|until| *until > now) {
        holds.push(hold("quiet", until));
    }
    if let Some(max) = rules.max_per_day {
        if limit::today(ctx.conn, ctx.now)? >= max {
            holds.push(hold("limit", time::midnight(ctx.now)));
        }
    }
    let passes = prw_sessions::usage::passes(ctx.conn)?;
    if let Some(held) = prw_usage::hold::check(ctx.conn, state_dir, "review", ctx.now, &passes)? {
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
    Ok(running(ctx)?
        .into_iter()
        .filter(|key| queue_of(ctx, key) == queue)
        .collect())
}

/// The sessions that work for a PR: a review, fix, conflict or check session that is starting, working or waiting for
/// approval. An idle one, a paused review's and a ticket's plan, build or chat session work for none.
const WORKING: [Kind; 4] = [Kind::Review, Kind::Fix, Kind::Conflict, Kind::Check];

/// The PRs that hold a worker: one with a pass that runs, or with a session that works. A worker is one PR's whole
/// review flow, so a PR counts once, whatever its sessions.
pub fn workers(ctx: &Ctx) -> Result<Vec<String>, Failure> {
    let mut prs = running(ctx)?;
    for (pr, _) in working_sessions(ctx)? {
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
    let sessions = record::live(ctx.conn).map_err(wire::refused)?;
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
    Ok(working_sessions(ctx)?
        .into_iter()
        .find(|(pr, _)| pr == key)
        .map(|(_, id)| id))
}

/// The PRs that hold a worker of one queue.
pub fn workers_in(ctx: &Ctx, queue: &str) -> Result<Vec<String>, Failure> {
    Ok(workers(ctx)?
        .into_iter()
        .filter(|key| queue_of(ctx, key) == queue)
        .collect())
}

/// Free workers of a queue.
pub fn free(ctx: &Ctx, state_dir: &StateDir, queue: &str) -> Result<usize, Failure> {
    Ok(rules::at_once(state_dir, queue).saturating_sub(workers_in(ctx, queue)?.len()))
}

/// Start the session of the queued pass `key`. If a newer review replaces its PR's older review session, that one is
/// closed first. `None`: dropped, or a session holds the PR; its line is logged. `Err`: a real fault.
pub fn begin(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<Option<String>, String> {
    let pr_key = key.parse::<PrKey>().map_err(|bad| bad.to_string())?;
    let (repo, number) = (pr_key.repo(), pr_key.number());
    let picture = ctx.picture(key).map_err(|why| why.line)?;
    let number = number.to_string();
    let by_hand = queue::get(ctx.conn, key)
        .map_err(|why| why.line)?
        .is_some_and(|entry| entry.asked.is_some());
    let short = crate::short::of(ctx.conn, key);
    if !by_hand
        && short.is_none()
        && !crate::act::by_itself(ctx, state_dir, &rules::read(state_dir), key)
    {
        let dropped = ReviewPass::of(key)
            .advance(ctx, PassEvent::Drop, Who::App)
            .and_then(|_| queue::del(ctx.conn, key))
            .and_then(|()| holds::clear(ctx.conn, key));
        dropped.map_err(|why| why.line)?;
        prw_core::log::action(&format!(
            "{key} is not reviewed by itself: its pass is dropped"
        ));
        return Ok(None);
    }
    let gh_repo = crate::checkspass::gh_repo(state_dir, repo);
    let words = if let Some((kind, _)) = short {
        (kind.words)(repo, &number)
    } else if picture.mine {
        crate::mine::first_words((repo, &gh_repo), &number)
    } else {
        let news = ReviewPass::of(key).news(ctx).map_err(|why| why.line)?;
        first_words((repo, &gh_repo), &number, &picture.head, (by_hand, &news))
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
            launch::start_resuming(state_dir, &job)
        } else {
            launch::start(state_dir, &job)
        }
    };
    let mut started = go()?;
    if let Started::Has(older) = &started {
        if closes::replace(ctx, state_dir, key, older).map_err(|why| why.line)? {
            started = go()?;
        }
    }
    match started {
        Started::Started(id) => {
            // a private review of your own PR: the PR is In review from its start, never from the press
            if picture.mine {
                if let Err(why) = crate::mine::take_for_review(ctx, key) {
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
                .and_then(|()| queue::del(ctx.conn, key))
                .and_then(|()| holds::clear(ctx.conn, key))
                .and_then(|()| limit::count(ctx.conn, ctx.now));
            kept.map_err(|why| why.line)?;
            if let Some((kind, _)) = short {
                record::relabel(ctx.conn, &id, kind.session)?;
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
    holds::clear(ctx.conn, key)?;
    pass.resume_next(ctx, None)?;
    tell(ctx, state_dir, key, "continue");
    Ok(())
}

/// Type `text` into the pass's session, if it has one.
pub fn tell(ctx: &Ctx, state_dir: &StateDir, key: &str, text: &str) {
    let session = ReviewPass::of(key)
        .session(ctx)
        .ok()
        .flatten()
        .and_then(|id| record::get(ctx.conn, &id).ok().flatten());
    if let Some(session) = session {
        let _ = Client::new(state_dir).send(&session.host, text);
    }
}

/// The queue's turn: every free worker takes the paused pass that goes on next, then the first queued pass nothing
/// holds. Every queued pass keeps its holds as the record says.
pub fn next(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
    let rules = rules::read(state_dir);
    let working = workers(ctx)?;
    let mut free = std::collections::HashMap::new();
    for queue in [PRS, MINE] {
        free.insert(queue, self::free(ctx, state_dir, queue)?);
    }
    for key in ReviewPass::keys_in(ctx, "paused")? {
        let workers = free.entry(queue_of(ctx, &key)).or_default();
        if *workers > 0 && ReviewPass::of(&key).resumes_next(ctx)? {
            resume(ctx, state_dir, &key)?;
            *free.entry(queue_of(ctx, &key)).or_default() -= 1;
        }
    }
    let queued = ReviewPass::keys_in(ctx, "queued")?;
    let entries: Vec<_> = queue::all(ctx.conn)?
        .into_iter()
        .filter(|(key, _)| queued.contains(key))
        .collect();
    for key in queue::in_order(entries.clone(), ctx.now, rules.max_wait) {
        let Some((_, entry)) = entries.iter().find(|(name, _)| *name == key) else {
            continue;
        };
        // background off: the pass waits queued, only one you asked for starts
        if !rules.background && entry.asked.is_none() {
            continue;
        }
        let holds = holds_for(ctx, state_dir, &rules, entry)?;
        holds::put(ctx.conn, &key, holds.clone())?;
        let workers = free.entry(queue_of(ctx, &key)).or_default();
        // a PR that holds a worker already needs no other
        let has = working.contains(&key);
        if !holds.is_empty() || (*workers == 0 && !has) {
            continue;
        }
        match begin(ctx, state_dir, &key) {
            Ok(None) => {}
            Ok(Some(id)) => {
                if !has {
                    *free.entry(queue_of(ctx, &key)).or_default() -= 1;
                }
                prw_core::log::action(&format!("{key}: the review session {id} started"));
            }
            Err(why) => {
                prw_core::log::action(&format!("{key}: the review did not start: {why}"));
                startfault::note(ctx, state_dir, &key, &why);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_review_is_told_its_folder_is_no_checkout_and_which_repo_to_name() {
        let words = first_words(
            ("api", "ghe.acme.test/acme/api"),
            "7",
            "abcdef0123",
            (false, &[]),
        );
        assert!(words.contains("not a git repo"));
        assert!(words.contains("-R ghe.acme.test/acme/api"));
        assert!(words.contains("prw read pr api 7 file <path>"));
        assert!(!words.contains("{repo}"));
    }
}
