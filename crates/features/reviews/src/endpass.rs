//! The end of a pass: the lock gets its final body and comes off, the verdict and the triage note go up, the head is
//! marked reviewed only when both were posted, and the claim is always released. `run` writes what is to be posted,
//! starts the posting as a program of its own and answers within `ANSWER` (its limit, `PRW_ANSWER_MS` for tests):
//! a slow GitHub does not hold the session, the posting goes on. A failed post is one line and marks nothing.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prw_core::github::{Github, Thread};
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{keep, log};
use prw_pr::engine::{Ctx, REVIEW_END};

use crate::claim;
use crate::claim::Claim;
use crate::claim::Triage;
use crate::level::Level;
use crate::lock::Lock;
use crate::lockqa::Plan;
use crate::pass::{End, ReviewPass};
use crate::view::View;
use crate::Error;

const ANSWER: Duration = Duration::from_secs(25);
/// A posting nobody finished (its program died) is taken up again by the next check after this long.
const ABANDONED: i64 = 120;

/// What a session asked end-pass for.
pub struct Ask<'a> {
    pub session: &'a str,
    pub head: &'a str,
    /// approve, request, comment or none
    pub verdict: &'a str,
    pub note: Option<String>,
    pub no_mark: bool,
}

/// The end of a pass: its posting, its verdict and its triage note.
pub struct EndPass;

impl EndPass {
    fn answer_within() -> Duration {
        std::env::var("PRW_ANSWER_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(ANSWER, Duration::from_millis)
    }

    /// Check the ask, keep what is to be posted, start the posting and wait for it, the answer's limit at most.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        ask: &Ask,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let claim = Claim::held(ctx.conn, &key, ctx.now)?
            .filter(|claim| claim.session == ask.session)
            .ok_or_else(|| refused(format!("session {} holds no claim on {key}", ask.session)))?;
        if ask.no_mark && (ask.verdict != "none" || ask.note.is_some()) {
            return Err(refused(
                "--no-mark ends a pass early: it takes no verdict and no note",
            ));
        }
        // the pass read the head it started at: a mark for another head would name content it did not read
        if !ask.no_mark && ask.head != claim.head {
            return Err(refused(format!(
            "{key}: this pass read {}, not {}: end it with --head {}, or start a new pass for the new head",
            claim.head, ask.head, claim.head
        )));
        }
        if !ask.no_mark {
            let plan = Plan::load(ctx.conn, &key)?;
            if plan.questions.is_empty() && plan.limits.is_empty() {
                return Err(refused(
                    "record what this pass checked first: prw review ask/answer, or prw review limit",
                ));
            }
            if let Some(why) = Level::of(state_dir, &repo.name, &claim.author).refuses(ask.verdict)
            {
                return Err(refused(why));
            }
            if ask.verdict == "request" && Self::only_existing(pr, repo) {
                return Err(refused(format!(
                "{key}: every open finding of yours is Already there and holds no approval: end with --verdict comment, or approve while Approve by itself is on"
            )));
            }
        }
        let end = End {
            session: ask.session.into(),
            head: ask.head.into(),
            verdict: ask.verdict.into(),
            note: ask.note.clone(),
            no_mark: ask.no_mark,
            author: claim.author,
            at: ctx.now,
            state: "pending".into(),
            line: String::new(),
        };
        let pass = ReviewPass::of(&key);
        pass.put_end(ctx, &end)?;
        Self::start(state_dir, pr)?;
        let ends = Instant::now() + Self::answer_within();
        loop {
            let now = pass.end(ctx)?.unwrap_or_default();
            match now.state.as_str() {
                "ok" => {
                    return Ok(format!(
                        "{key}: pass ended at {}, verdict {}\n",
                        ask.head, ask.verdict
                    ))
                }
                "failed" => return Err(refused(now.line)),
                _ if Instant::now() >= ends => {
                    return Ok(format!(
                        "{key}: the posting goes on, the head is marked when it is done\n"
                    ))
                }
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    /// Whether every open finding of yours on the PR is Already there; a failed read says no.
    fn only_existing(pr: &PrKey, repo: &Repo) -> bool {
        Github::find()
            .and_then(|github| github.pr(repo, pr.number()).threads())
            .is_ok_and(|threads| Thread::only_existing(&threads, &repo.me))
    }

    /// `prw review finish <repo> <pr>` as a program of its own, so it outlives the session's call.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn start(state_dir: &StateDir, pr: &PrKey) -> Result<(), Failure> {
        let program = std::env::current_exe()
            .map_err(|why| usage(format!("prw cannot find itself: {why}")))?;
        let mut command = Command::new(program);
        command
            .args(["review", "finish", pr.repo()])
            .arg(pr.number().to_string())
            .arg("--state-dir")
            .arg(state_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0208);
        command
            .spawn()
            .map(|_| ())
            .map_err(|why| usage(format!("the posting cannot start: {why}")))
    }

    /// Do the posting of `key`'s pending end. The claim is released whatever happens.
    pub fn finish(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<(), Failure> {
        let key = pr.to_string();
        let pass = ReviewPass::of(&key);
        let Some(mut end) = pass.end(ctx)?.filter(|end| end.state == "pending") else {
            return Ok(());
        };
        let outcome = Self::post_all(ctx, state_dir, repo, pr, &end);
        Claim::release(ctx.conn, &key, &end.session)?;
        match outcome {
            Ok(()) => {
                pass.keep_run(ctx, &end);
                end.state = "ok".into();
            }
            Err(line) => {
                log::action(&format!("{key}: the pass did not end: {line}"));
                end.state = "failed".into();
                end.line = line.to_string();
            }
        }
        pass.put_end(ctx, &end)?;
        View::write(ctx, state_dir)
    }

    /// Pending posts nobody is doing any more, done by the check.
    pub fn resume(ctx: &mut Ctx, state_dir: &StateDir) {
        let Ok(ends) = keep::notes(ctx.conn, REVIEW_END) else {
            return;
        };
        let settings = Settings::of(state_dir);
        for (key, text) in ends {
            let stuck = serde_json::from_str::<End>(&text)
                .is_ok_and(|end| end.state == "pending" && end.at + ABANDONED < ctx.now);
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            if let (true, Some(repo)) = (stuck, settings.repo(pr_key.repo())) {
                let _ = Self::finish(ctx, state_dir, &repo, &pr_key);
            }
        }
    }

    fn post_all(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        end: &End,
    ) -> Result<(), Error> {
        let key = pr.to_string();
        let at = (repo, pr);
        let held = Lock::get(ctx.conn, &key)?;
        if let Some(held) = held.filter(|held| held.session == end.session) {
            held.take_off(ctx.conn, at, (ctx.now, state_dir), end.no_mark)?;
        }
        let facts = Github::find()?.pr(repo, pr.number()).facts()?;
        if facts.open {
            let level = Level::of(state_dir, &repo.name, &end.author);
            let mut carried = false;
            if facts.head == end.head {
                carried = Self::verdict(ctx, at, &level, end)?;
            } else {
                log::action(&format!(
                    "{key}: the head moved to {}: no verdict for {}",
                    facts.head, end.head
                ));
            }
            if let (false, Some(text)) = (carried, &end.note) {
                Self::triage_note(ctx, at, &end.head, text)?;
            }
        }
        if !end.no_mark {
            Claim::mark(ctx.conn, &key, &end.head)?;
            ReviewPass::of(&key).settle(ctx, &end.session, &end.head)?;
        }
        Ok(())
    }

    fn verdict(
        ctx: &mut Ctx,
        (repo, pr): (&Repo, &PrKey),
        level: &Level,
        end: &End,
    ) -> Result<bool, Error> {
        let key = &pr.to_string();
        let head = end.head.as_str();
        let (event, body) = match end.verdict.as_str() {
            // The comment review is the triage: its body is the triage text.
            "comment" => (
                "COMMENT",
                Self::framed(
                    head,
                    Thread::any_open(&Github::find()?.pr(repo, pr.number()).threads()?, &repo.me),
                    end.note.as_deref().unwrap_or(""),
                ),
            ),
            "approve" => ("APPROVE", String::new()),
            // Findings that stand post nothing: the lock was the change request, and a dropped approval stays gone.
            "request" => {
                Claim::offer(ctx.conn, key, None)?;
                return Ok(false);
            }
            _ => return Ok(false),
        };
        let old = Triage::get(ctx.conn, key)?;
        let github = Github::find()?;
        let on_github = github.pr(repo, pr.number());
        let wrote = match event {
            "APPROVE" => on_github.approve(head),
            _ => on_github.review(event, head, &body, &[]),
        };
        let id = wrote.landed()?;
        let carried = end.verdict == "comment";
        if carried {
            let triage = claim::Triage { id, review: true };
            triage.put(ctx.conn, key)?;
            triage.replace(old, repo, pr)?;
        }
        let offer = (carried && !level.comments_only()).then_some(head);
        if offer.is_some() || event == "APPROVE" {
            Claim::drop_approval(ctx.conn, key, None)?;
        }
        Claim::offer(ctx.conn, key, offer)?;
        Ok(carried)
    }

    /// The note's first line is PR Watch's: the head, and "Nothing outstanding." when no thread of ours is open. The
    /// session's file goes under it.
    fn framed(head: &str, open: bool, text: &str) -> String {
        let short: String = head.chars().take(7).collect();
        let first = if open {
            format!("**Triage: head `{short}`.**")
        } else {
            format!("**Triage: head `{short}`.** Nothing outstanding.")
        };
        let text = text.trim();
        // The session may have written its own first line; the app's is the only one.
        let text = match text.starts_with("**Triage: head") {
            true => text
                .split_once('\n')
                .map_or("", |(_, rest)| rest.trim_start()),
            false => text,
        };
        match text {
            "" => first,
            under => format!("{first}\n\n{under}"),
        }
    }

    /// The triage note is the last thing on the PR; the one before it is deleted.
    fn triage_note(
        ctx: &mut Ctx,
        (repo, pr): (&Repo, &PrKey),
        head: &str,
        text: &str,
    ) -> Result<(), Error> {
        let key = &pr.to_string();
        let github = Github::find()?;
        let on_github = github.pr(repo, pr.number());
        let open = Thread::any_open(&on_github.threads()?, &repo.me);
        let old = Triage::get(ctx.conn, key)?;
        let id = on_github.note(&Self::framed(head, open, text)).landed()?;
        let triage = claim::Triage { id, review: false };
        triage.put(ctx.conn, key)?;
        triage.replace(old, repo, pr)
    }
}

#[cfg(test)]
#[path = "tests/endpass.rs"]
mod tests;
