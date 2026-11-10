//! The words a review session runs, as `prw review <word> <repo> <pr>`: claim, start-pass, heartbeat, threads, resolve,
//! hide, post, release, status and tidy. `end-pass` is in `endpass`. Each answers a line or more; a refusal is one line.
use std::path::Path;

use prw_core::github::{Facts, Github, Inline, Thread};
use prw_core::prkey::PrKey;
use prw_core::settings::{self, Repo};
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use serde_json::Value;

use crate::claim::{self, Claim};
use crate::{endpass, level, lock, lockleft, lockqa, pass, runs, standing};

type Said = Result<String, Failure>;

fn gh(result: Result<String, String>) -> Said {
    result.map_err(refused)
}

/// The session this call runs in.
fn held(ctx: &Ctx, key: &str, session: &str) -> Result<Claim, Failure> {
    claim::held(ctx.conn, key, ctx.now)?
        .filter(|claim| claim.session == session)
        .ok_or_else(|| refused(format!("session {session} holds no claim on {key}")))
}

/// The PR as GitHub says it, if a pass may review it: open, not yours, not a Not-reviewed one unless asked.
fn reviewable(state_dir: &Path, repo: &Repo, number: u64, full: bool) -> Result<Facts, Failure> {
    let key = PrKey::new(&repo.name, number).to_string();
    let facts = Github::find()
        .and_then(|github| github.pr(repo, number).facts())
        .map_err(refused)?;
    if !facts.open {
        return Err(refused(format!("{key} is not open")));
    }
    if !repo.me.is_empty() && facts.author.eq_ignore_ascii_case(&repo.me) {
        return Err(refused(format!(
            "{key} is your own PR: its review is private"
        )));
    }
    if level::of(state_dir, &repo.name, &facts.author).level == "none" && !full {
        return Err(refused(format!(
            "{key} is not reviewed: only Review now reviews it"
        )));
    }
    Ok(facts)
}

pub fn claim_pr(
    ctx: &mut Ctx,
    state_dir: &Path,
    repo: &Repo,
    number: u64,
    (session, head, full): (&str, Option<&str>, bool),
) -> Said {
    let key = PrKey::new(&repo.name, number).to_string();
    let facts = reviewable(state_dir, repo, number, full)?;
    let head = head.unwrap_or(&facts.head);
    claim::take(
        ctx.conn,
        &key,
        Claim::new(session, head, &facts.author, ctx.now),
        full,
    )?;
    let _ = runs::begin(ctx, &key, session, 1);
    Ok(format!("{key}: claimed at {head}\n"))
}

/// The claim, the lock and what the pass needs: the head, the lock's id, the level and what it may end with.
pub fn start_pass(
    ctx: &mut Ctx,
    state_dir: &Path,
    repo: &Repo,
    number: u64,
    (session, full): (&str, bool),
) -> Said {
    let key = PrKey::new(&repo.name, number).to_string();
    let facts = reviewable(state_dir, repo, number, full)?;
    // a pass for news takes the head its earlier pass reviewed
    let news = !pass::news(ctx, &key)?.is_empty();
    claim::take(
        ctx.conn,
        &key,
        Claim::new(session, &facts.head, &facts.author, ctx.now),
        full || news,
    )?;
    let level = level::of(state_dir, &repo.name, &facts.author);
    // the lock is a change request: it takes the place of your approval at this head, and the card offers it back
    let approved = ctx
        .picture(&key)
        .is_ok_and(|pic| pic.approved_by_me() && pic.head == facts.head);
    if approved && !level.comments_only() {
        claim::drop_approval(ctx.conn, &key, Some(&facts.head))?;
    }
    lockqa::clear(ctx.conn, &key)?;
    let mut lock = match lock::put_up(
        ctx.conn,
        (repo, number, &key),
        (session, &facts.head),
        (ctx.now, state_dir),
    ) {
        Ok(lock) => lock,
        Err(line) => {
            claim::release(ctx.conn, &key, session)?;
            return Err(refused(format!("{key}: the lock did not go up: {line}")));
        }
    };
    if let Err(why) =
        Github::find().and_then(|github| github.pr(repo, number).fold_old_reviews(&lock.id))
    {
        prw_core::log::action(&format!("{key}: older reviews not folded: {why}"));
    }
    // the old app's status loop pushes the running body at once after the lock goes up: the same two edits
    if let Err(why) = lock::refresh(
        ctx.conn,
        (repo, number, &key),
        &mut lock,
        (ctx.now, state_dir),
    ) {
        prw_core::log::action(&format!("{key}: first status not pushed: {why}"));
    }
    let _ = runs::begin(ctx, &key, session, 1);
    Ok(format!(
        "head: {}\nbase: {}\n{}author: {}\nlock: {}\nreview level: {}\nverdict: {}\npass: {}\n",
        facts.head,
        facts.base,
        standing::lines(&ctx.picture(&key).unwrap_or_default()),
        facts.author,
        lock.id,
        level.level,
        level.verdict_line(),
        if full { "a full review" } else { "a review" },
    ))
}

/// What a session says at a heartbeat: the step it is at, the words about it, what it waits for, the steps it skips
/// (`<step>=<why in a few words>`, each given again keeps the same).
pub struct Beat<'a> {
    pub session: &'a str,
    pub step: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub waiting: Option<&'a str>,
    pub skips: Vec<&'a str>,
}

fn skip_of(word: &str) -> Result<(usize, String), Failure> {
    let (step, short) = word.split_once('=').unwrap_or((word, ""));
    step.trim()
        .parse::<usize>()
        .ok()
        .filter(|step| (1..=6).contains(step))
        .map(|step| (step, short.trim().to_string()))
        .ok_or_else(|| usage(format!("{word} is not a skipped step (<1 to 6>=<why>)")))
}

pub fn heartbeat(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&Repo, u64),
    beat: &Beat,
) -> Said {
    let session = beat.session;
    let key = PrKey::new(&repo.name, number).to_string();
    held(ctx, &key, session)?;
    let mut lock = claim::lock(ctx.conn, &key)?
        .filter(|lock| lock.session == session)
        .ok_or_else(|| refused(format!("{key} has no lock of session {session}")))?;
    for word in &beat.skips {
        let (step, short) = skip_of(word)?;
        lock.skips.retain(|(one, _)| *one != step);
        lock.skips.push((step, short));
    }
    if let Some(step) = beat.step {
        lock.step = step
            .parse()
            .map_err(|_| usage(format!("{step} is not a step (1 to 6)")))?;
    }
    // a step the pass skips counts as the next one it does not
    while lock.step < 6 && lock.skips.iter().any(|(one, _)| *one == lock.step as usize) {
        lock.step += 1;
    }
    lock.detail = beat.detail.map_or(lock.detail.clone(), str::to_string);
    lock.waiting = beat.waiting.unwrap_or_default().to_string();
    lock::refresh(
        ctx.conn,
        (repo, number, &key),
        &mut lock,
        (ctx.now, state_dir),
    )
    .map_err(refused)?;
    let _ = runs::moved(ctx, &key, lock.step as usize);
    Ok(format!(
        "{key}: lock at step {} of 6\n",
        lock.step.clamp(1, 6)
    ))
}

pub fn threads(repo: &Repo, number: u64) -> Said {
    let mut out = String::new();
    for thread in gh_threads(repo, number)? {
        let state = thread
            .resolved_by
            .map_or("open".to_string(), |by| format!("resolved by {by}"));
        let outdated = if thread.outdated { " outdated" } else { "" };
        let first = thread.comments.first().map_or("", |(_, body)| body);
        out.push_str(&format!(
            "{} {state}{outdated} {} {first}\n",
            thread.id, thread.place
        ));
        for (author, body) in thread.comments.iter().skip(1) {
            out.push_str(&format!("  {author}: {body}\n"));
        }
    }
    Ok(out)
}

fn gh_threads(repo: &Repo, number: u64) -> Result<Vec<Thread>, Failure> {
    Github::find()
        .and_then(|github| github.pr(repo, number).threads())
        .map_err(refused)
}

pub fn resolve(repo: &Repo, thread: &str) -> Said {
    gh(Github::find()
        .and_then(|github| github.resolve(repo, thread).landed())
        .map(|_| format!("{thread}: resolved\n")))
}

pub fn hide(repo: &Repo, number: u64, review: &str) -> Said {
    gh(Github::find()
        .and_then(|github| github.pr(repo, number).hide_review(review))
        .map(|()| format!("review {review}: folded away\n")))
}

/// The findings of the pass, one comments review: never a change request, never an approval.
pub fn post(ctx: &mut Ctx, repo: &Repo, number: u64, session: &str, file: &str) -> Said {
    let key = PrKey::new(&repo.name, number).to_string();
    let claim = held(ctx, &key, session)?;
    let text = std::fs::read_to_string(file)
        .map_err(|why| usage(format!("{file} cannot be read: {why}")))?;
    let review: Value =
        serde_json::from_str(&text).map_err(|why| usage(format!("{file} is not JSON: {why}")))?;
    let inline: Vec<Inline> = review["comments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| Inline {
            path: one["path"].as_str().unwrap_or_default().into(),
            line: one["line"].as_u64().unwrap_or(0),
            body: one["body"].as_str().unwrap_or_default().into(),
        })
        .collect();
    let body = review["body"].as_str().unwrap_or_default();
    let id = Github::find()
        .and_then(|github| {
            let pr = github.pr(repo, number);
            pr.review("COMMENT", &claim.head, body, &inline).landed()
        })
        .map_err(refused)?;
    // a finding written in the review body, with no inline comment, is one finding too
    let findings = if inline.is_empty() && !body.trim().is_empty() {
        1
    } else {
        inline.len()
    };
    let _ = runs::commented(ctx, &key, findings);
    Ok(format!(
        "{key}: {findings} comments posted in review {id}\n"
    ))
}

/// The pass ends early: its lock comes off, its claim is free, its worker too.
pub fn release(
    ctx: &mut Ctx,
    state_dir: &Path,
    repo: &Repo,
    (number, session): (u64, &str),
) -> Said {
    let key = PrKey::new(&repo.name, number).to_string();
    let held = claim::held(ctx.conn, &key, ctx.now)?.filter(|claim| claim.session == session);
    if held.is_some() && !endpass::pending(ctx, &key) {
        runs::stopped(ctx, &key, false);
    }
    let off = match claim::lock(ctx.conn, &key)?.filter(|lock| lock.session == session) {
        Some(lock) => lock::take_off(
            ctx.conn,
            (repo, number, &key),
            &lock,
            (ctx.now, state_dir),
            true,
        ),
        None => Ok(()),
    };
    claim::release(ctx.conn, &key, session)?;
    if let Some(held) = held {
        endpass::settle(ctx, &key, session, &held.head)?;
    }
    off.map_err(refused)?;
    Ok(format!("{key}: released\n"))
}

pub fn status(ctx: &Ctx, key: &str) -> Result<String, Failure> {
    let mut parts = Vec::new();
    if let Some(head) = claim::reviewed(ctx.conn, key)? {
        parts.push(format!("reviewed {head}"));
    }
    if let Some(claim) = claim::held(ctx.conn, key, ctx.now)? {
        parts.push(format!("claimed by {} at {}", claim.session, claim.head));
    }
    Ok(format!(
        "{}\n",
        if parts.is_empty() {
            "free".to_string()
        } else {
            parts.join(" · ")
        }
    ))
}

/// Every lock: one whose pass is gone comes off with its final body; one that runs is refreshed once a minute.
/// Then the postings nobody finished are done. How many locks came off.
pub fn sweep(ctx: &mut Ctx, state_dir: &Path) -> usize {
    let mut off = 0;
    for (key, lock) in claim::locks(ctx.conn).unwrap_or_default() {
        let Some((repo, number)) = key
            .parse::<PrKey>()
            .ok()
            .and_then(|pr| Some((settings::repo(state_dir, pr.repo())?, pr.number())))
        else {
            continue;
        };
        let live = claim::held(ctx.conn, &key, ctx.now)
            .ok()
            .flatten()
            .is_some_and(|claim| claim.session == lock.session);
        if live && !endpass::pending(ctx, &key) {
            let mut lock = lock;
            if ctx.now - lock.at >= lock::REFRESH {
                let _ = lock::refresh(
                    ctx.conn,
                    (&repo, number, &key),
                    &mut lock,
                    (ctx.now, state_dir),
                );
            }
        } else if !live {
            let at = (&repo, number, key.as_str());
            match lock::take_off(ctx.conn, at, &lock, (ctx.now, state_dir), true) {
                Ok(()) => {
                    lockleft::off(state_dir, &key);
                    off += 1;
                }
                Err(why) => lockleft::still_on(state_dir, at, &why),
            }
        }
    }
    endpass::resume(ctx, state_dir);
    off
}

pub fn tidy(ctx: &mut Ctx, state_dir: &Path) -> String {
    match sweep(ctx, state_dir) {
        0 => "tidy: nothing to do\n".into(),
        1 => "tidy: 1 lock taken off\n".into(),
        many => format!("tidy: {many} locks taken off\n"),
    }
}
