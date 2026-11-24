//! The words a review session runs, as `prw review <word> <repo> <pr>`: claim, start-pass, heartbeat, threads, resolve,
//! hide, post, release, status and tidy. `end-pass` is in `endpass`. Each answers a line or more; a refusal is one line.

use prw_core::claude;
use prw_core::config::Settings;
use prw_core::github::{Facts, Github, Inline, Thread};
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Failure};
use prw_errors::Report;
use prw_pr::engine::Ctx;
use serde_json::Value;

use crate::claim::Claim;
use crate::endpass::EndPass;
use crate::level::Level;
use crate::lock;
use crate::lock::{Lock, Off};
use crate::lockqa::Plan;
use crate::newslines::NewsLines;
use crate::pass::ReviewPass;
use crate::rebaseline::RebaseLine;
use crate::runs::Runs;
use crate::standing::Standing;

type Said = Result<String, Failure>;

/// What a session says at a heartbeat: the step it is at, the words about it, what it waits for, the steps it skips
/// (`<step>=<why in a few words>`, each given again keeps the same).
pub struct Beat<'a> {
    pub session: &'a str,
    pub step: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub waiting: Option<&'a str>,
    pub skips: Vec<&'a str>,
}

/// The words a review session runs; each answers a line or more.
pub struct SessionWords;

impl SessionWords {
    fn gh(result: Result<String, prw_core::GithubError>) -> Said {
        result.map_err(|e| refused(e.to_string()))
    }

    /// The session this call runs in.
    fn held(ctx: &Ctx, key: &str, session: &str) -> Result<Claim, Failure> {
        Claim::held(ctx.conn, key, ctx.now)?
            .filter(|claim| claim.session == session)
            .ok_or_else(|| refused(format!("session {session} holds no claim on {key}")))
    }

    /// The PR as GitHub says it, if a pass may review it: open, not yours, not a Not-reviewed one unless asked.
    fn reviewable(
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        full: bool,
    ) -> Result<Facts, Failure> {
        let key = pr.to_string();
        let facts = Github::find()
            .and_then(|github| github.pr(repo, pr.number()).facts())
            .map_err(|e| refused(e.to_string()))?;
        if !facts.open {
            return Err(refused(format!("{key} is not open")));
        }
        if !repo.me.is_empty() && facts.author.eq_ignore_ascii_case(&repo.me) {
            return Err(refused(format!(
                "{key} is your own PR: its review is private"
            )));
        }
        if Level::of(state_dir, &repo.name, &facts.author).level == "none" && !full {
            return Err(refused(format!(
                "{key} is not reviewed: only Review now reviews it"
            )));
        }
        Ok(facts)
    }

    pub fn claim_pr(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        head: Option<&str>,
        full: bool,
    ) -> Said {
        let key = pr.to_string();
        let facts = Self::reviewable(state_dir, repo, pr, full)?;
        let head = head.unwrap_or(&facts.head);
        Claim::take(
            ctx.conn,
            &key,
            Claim::new(session, head, &facts.author, ctx.now),
            full,
        )?;
        let _ = Runs::begin(ctx, &key, session, 1);
        Ok(format!("{key}: claimed at {head}\n"))
    }

    /// The claim, the lock and what the pass needs: the head, the lock's id, the level and what it may end with.
    pub fn start_pass(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        full: bool,
    ) -> Said {
        let key = pr.to_string();
        let facts = Self::reviewable(state_dir, repo, pr, full)?;
        // a pass for news takes the head its earlier pass reviewed
        let since = ReviewPass::of(&key).news(ctx)?;
        let news = since.is_some();
        Claim::take(
            ctx.conn,
            &key,
            Claim::new(session, &facts.head, &facts.author, ctx.now),
            full || news,
        )?;
        let level = Level::of(state_dir, &repo.name, &facts.author);
        // the lock is a change request: it takes the place of your approval at this head, and the card offers it back
        let approved = ctx
            .picture(&key)
            .is_ok_and(|pic| pic.approved_by_me() && pic.head == facts.head);
        if approved && !level.comments_only() {
            Claim::drop_approval(ctx.conn, &key, Some(&facts.head))?;
        }
        Plan::clear(ctx.conn, &key)?;
        let mut lock =
            match Lock::put_up(ctx.conn, repo, pr, session, &facts.head, ctx.now, state_dir) {
                Ok(lock) => lock,
                Err(line) => {
                    Claim::release(ctx.conn, &key, session)?;
                    return Err(refused(format!("{key}: the lock did not go up: {line}")));
                }
            };
        if let Err(why) = Github::find()
            .and_then(|github| github.pr(repo, pr.number()).fold_old_reviews(&lock.id))
        {
            prw_core::log::action(&format!("{key}: older reviews not folded: {why}"));
        }
        // the old app's status loop pushes the running body at once after the lock goes up: the same two edits
        if let Err(why) = lock.refresh(ctx.conn, repo, pr, ctx.now, state_dir) {
            prw_core::log::action(&format!("{key}: first status not pushed: {why}"));
        }
        let _ = Runs::begin(ctx, &key, session, 1);
        let picture = ctx.picture(&key).unwrap_or_default();
        let told = since.map_or_else(String::new, |since| {
            NewsLines(&picture.told_since(&picture.counted_from(since))).printed()
        });
        let rebase = match ReviewPass::of(&key).ended_head(ctx)? {
            Some(old) if !full && old != facts.head => {
                RebaseLine::of(state_dir, repo, pr.number(), &facts, &old).unwrap_or_default()
            }
            _ => String::new(),
        };
        Ok(format!(
            "head: {}\nbase: {}\n{}author: {}\nlock: {}\nreview level: {}\nverdict: {}\npass: {}\n{told}{rebase}",
            facts.head,
            facts.base,
            Standing(&picture).lines(),
            facts.author,
            lock.id,
            level.level,
            level.verdict_line(),
            if full { "a full review" } else { "a review" },
        ))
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
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        beat: &Beat,
    ) -> Said {
        let session = beat.session;
        let key = pr.to_string();
        Self::held(ctx, &key, session)?;
        let mut lock = Lock::get(ctx.conn, &key)?
            .filter(|lock| lock.session == session)
            .ok_or_else(|| refused(format!("{key} has no lock of session {session}")))?;
        for word in &beat.skips {
            let (step, short) = Self::skip_of(word)?;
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
        lock.refresh(ctx.conn, repo, pr, ctx.now, state_dir)
            .map_err(refused)?;
        let _ = Runs::moved(ctx, &key, lock.step as usize);
        let step = lock.step.clamp(1, 6);
        let checklist = if step == 6 {
            Self::checklist()
        } else {
            String::new()
        };
        Ok(format!("{key}: lock at step {step} of 6\n{checklist}"))
    }

    fn checklist() -> String {
        claude::skills_folder()
            .map(|folder| folder.join("prw-pr-review/references/checklist.md"))
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default()
    }

    pub fn threads(repo: &Repo, pr: &PrKey) -> Said {
        let mut out = String::new();
        for thread in Self::gh_threads(repo, pr)? {
            let state = thread
                .resolved_by
                .map_or("open".to_string(), |by| format!("resolved by {by}"));
            let outdated = if thread.outdated { " outdated" } else { "" };
            let (began, first) = thread
                .comments
                .first()
                .map_or(("", ""), |(author, body)| (author, body));
            let link = if thread.link.is_empty() {
                String::new()
            } else {
                format!(" {}", thread.link)
            };
            out.push_str(&format!(
                "{} {state}{outdated}{link} {} {began}: {first}\n",
                thread.id, thread.place
            ));
            for (author, body) in thread.comments.iter().skip(1) {
                out.push_str(&format!("  {author}: {body}\n"));
            }
        }
        Ok(out)
    }

    fn gh_threads(repo: &Repo, pr: &PrKey) -> Result<Vec<Thread>, Failure> {
        Github::find()
            .and_then(|github| github.pr(repo, pr.number()).threads())
            .map_err(|e| refused(e.to_string()))
    }

    pub fn resolve(repo: &Repo, thread: &str) -> Said {
        Self::gh(
            Github::find()
                .and_then(|github| github.resolve(repo, thread).landed())
                .map(|_| format!("{thread}: resolved\n")),
        )
    }

    /// `resolve` for a review session: only a thread the session's own login began.
    pub fn resolve_own(repo: &Repo, thread: &str) -> Said {
        let began = Github::find()
            .and_then(|github| github.thread_starter(repo, thread))
            .map_err(|e| refused(e.to_string()))?;
        match began {
            Some(author) if author == repo.me => Self::resolve(repo, thread),
            Some(author) => Err(refused(format!(
                "{thread} was begun by {author}, not by {}: only its author closes it",
                repo.me
            ))),
            None => Err(refused(format!("{thread} is not a thread on GitHub"))),
        }
    }

    pub fn hide(repo: &Repo, pr: &PrKey, review: &str) -> Said {
        Self::gh(
            Github::find()
                .and_then(|github| github.pr(repo, pr.number()).hide_review(review).landed())
                .map(|_| format!("review {review}: folded away\n")),
        )
    }

    /// The findings of the pass, one comments review: never a change request, never an approval.
    pub fn post(ctx: &mut Ctx, repo: &Repo, pr: &PrKey, session: &str, file: &str) -> Said {
        let key = pr.to_string();
        let claim = Self::held(ctx, &key, session)?;
        let text = std::fs::read_to_string(file)
            .map_err(|why| usage(format!("{file} cannot be read: {why}")))?;
        let review: Value = serde_json::from_str(&text)
            .map_err(|why| usage(format!("{file} is not JSON: {why}")))?;
        let inline: Vec<Inline> = review["comments"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| Inline {
                path: one["path"].as_str().unwrap_or_default().into(),
                line: one["line"].as_u64().unwrap_or(0),
                body: Self::said_body(one),
            })
            .collect();
        let body = review["body"].as_str().unwrap_or_default();
        let id = Github::find()
            .and_then(|github| {
                let on_github = github.pr(repo, pr.number());
                on_github
                    .review("COMMENT", &claim.head, body, &inline)
                    .landed()
            })
            .map_err(|e| refused(e.to_string()))?;
        // a finding written in the review body, with no inline comment, is one finding too
        let findings = if inline.is_empty() && !body.trim().is_empty() {
            1
        } else {
            inline.len()
        };
        let _ = Runs::commented(ctx, &key, findings);
        Ok(format!(
            "{key}: {findings} comments posted in review {id}\n"
        ))
    }

    /// The text of an inline comment; one on a line the PR did not change starts with "Already there".
    fn said_body(one: &Value) -> String {
        let body = one["body"].as_str().unwrap_or_default();
        if one["existing"] == true {
            format!("{}{body}", Thread::EXISTING)
        } else {
            body.into()
        }
    }

    /// The pass ends early: its lock comes off, its claim is free, its worker too.
    pub fn release(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
    ) -> Said {
        let key = pr.to_string();
        let held = Claim::held(ctx.conn, &key, ctx.now)?.filter(|claim| claim.session == session);
        if held.is_some() && !ReviewPass::of(&key).end_pending(ctx) {
            Runs::stopped(ctx, &key, false);
        }
        let off = match Lock::get(ctx.conn, &key)?.filter(|lock| lock.session == session) {
            Some(lock) => lock.take_off(ctx.conn, repo, pr, ctx.now, state_dir, Off::Early),
            None => Ok(()),
        };
        Claim::release(ctx.conn, &key, session)?;
        if let Some(held) = held {
            ReviewPass::of(&key).settle(ctx, session, &held.head)?;
        }
        off.map_err(refused)?;
        Ok(format!("{key}: released\n"))
    }

    pub fn status(ctx: &Ctx, key: &str) -> Result<String, Failure> {
        let mut parts = Vec::new();
        if let Some(head) = Claim::reviewed(ctx.conn, key)? {
            parts.push(format!("reviewed {head}"));
        }
        if let Some(claim) = Claim::held(ctx.conn, key, ctx.now)? {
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

    /// Every lock: one whose pass is gone comes off with its final body (a lock with no id is adopted first: its post may
    /// have landed); one that runs is refreshed once a minute.
    /// Then the postings nobody finished are done. How many locks came off.
    pub fn sweep(ctx: &mut Ctx, state_dir: &StateDir) -> usize {
        let mut off = 0;
        let settings = Settings::of(state_dir);
        for (key, lock) in Lock::all(ctx.conn).unwrap_or_default() {
            let Some((repo, pr)) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| Some((settings.repo(pr.repo())?, pr)))
            else {
                continue;
            };
            let live = Claim::held(ctx.conn, &key, ctx.now)
                .ok()
                .flatten()
                .is_some_and(|claim| claim.session == lock.session);
            if live && !ReviewPass::of(&key).end_pending(ctx) {
                let mut lock = lock;
                if ctx.now - lock.at >= lock::REFRESH {
                    let _ = lock.refresh(ctx.conn, &repo, &pr, ctx.now, state_dir);
                }
            } else if !live {
                match lock.take_off(ctx.conn, &repo, &pr, ctx.now, state_dir, Off::Early) {
                    Ok(()) => {
                        Self::lock_recovered(state_dir, &key);
                        off += 1;
                    }
                    Err(why) => Self::lock_still_on(state_dir, &repo, &pr, &why.to_string()),
                }
            }
        }
        EndPass::resume(ctx, state_dir);
        off
    }

    pub fn tidy(ctx: &mut Ctx, state_dir: &StateDir) -> String {
        match Self::sweep(ctx, state_dir) {
            0 => "tidy: nothing to do\n".into(),
            1 => "tidy: 1 lock taken off\n".into(),
            many => format!("tidy: {many} locks taken off\n"),
        }
    }

    // A reviewing lock a pass could not take off holds the merge. The sweep tries it again at each check; while GitHub still
    // refuses, it is one error in Errors, per PR, with the PR's link, and it works again once the lock is off.

    fn lock_error_source(key: &str) -> String {
        format!("end-pass:{key}:lock")
    }

    /// The one more try failed: the lock still blocks the merge.
    fn lock_still_on(state_dir: &StateDir, repo: &Repo, pr: &PrKey, why: &str) {
        let (key, number) = (&pr.to_string(), pr.number());
        let what = format!("{} PR {number}", repo.name);
        let mut error = Report::new(
            &Self::lock_error_source(key),
            "critical",
            &format!("{what}: reviewing lock still on after one more try: {why}"),
        );
        error.fix_hint = Some(format!(
            "It blocks the merge: dismiss that review on the PR (the link), as {}.",
            repo.me
        ));
        error.link = Some(format!("https://{}/{}/pull/{number}", repo.host, repo.repo));
        error.repo = Some(repo.name.clone());
        error.pr = i64::try_from(number).ok();
        error.send(state_dir);
        log::action(&format!(
            "{what}: the lock end-pass left is still on after one more try"
        ));
    }

    /// The lock is off: its error works again.
    fn lock_recovered(state_dir: &StateDir, key: &str) {
        prw_errors::Record::recovered(state_dir, &Self::lock_error_source(key));
    }
}
