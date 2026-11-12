//! The end of a pass: the lock gets its final body and comes off, the verdict and the triage note go up, the head is
//! marked reviewed only when both were posted, and the claim is always released. `run` writes what is to be posted,
//! starts the posting as a program of its own and answers within `ANSWER` (its limit, `PRW_ANSWER_MS` for tests):
//! a slow GitHub does not hold the session, the posting goes on. A failed post is one line and marks nothing.
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prw_core::github::{Github, Thread};
use prw_core::pass::PassEvent;
use prw_core::settings::Repo;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{keep, log};
use prw_pr::done;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use serde::{Deserialize, Serialize};

use crate::claim;
use crate::closes;
use crate::level::{self, Level};
use crate::lock;
use crate::pass::ReviewPass;
use crate::runs::{self, Ended, How};

const END: &str = "review-end";
const ANSWER: Duration = Duration::from_secs(25);
/// A posting nobody finished (its program died) is taken up again by the next check after this long.
const ABANDONED: i64 = 120;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct End {
    session: String,
    head: String,
    verdict: String,
    note: Option<String>,
    no_mark: bool,
    author: String,
    at: i64,
    /// pending, ok or failed
    state: String,
    line: String,
}

/// What a session asked end-pass for.
pub struct Ask<'a> {
    pub session: &'a str,
    pub head: &'a str,
    /// approve, request, comment or none
    pub verdict: &'a str,
    pub note: Option<String>,
    pub no_mark: bool,
}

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
    let claim = claim::held(ctx.conn, &key, ctx.now)?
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
        if let Some(why) = level::of(state_dir, &repo.name, &claim.author).refuses(ask.verdict) {
            return Err(refused(why));
        }
        if ask.verdict == "request" && only_existing(pr, repo) {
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
    start(state_dir, pr)?;
    let ends = Instant::now() + answer_within();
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
    let program =
        std::env::current_exe().map_err(|why| usage(format!("prw cannot find itself: {why}")))?;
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
pub fn finish(ctx: &mut Ctx, state_dir: &StateDir, repo: &Repo, pr: &PrKey) -> Result<(), Failure> {
    let key = pr.to_string();
    let pass = ReviewPass::of(&key);
    let Some(mut end) = pass.end(ctx)?.filter(|end| end.state == "pending") else {
        return Ok(());
    };
    let outcome = post_all(ctx, state_dir, repo, pr, &end);
    claim::release(ctx.conn, &key, &end.session)?;
    match outcome {
        Ok(()) => {
            pass.keep_run(ctx, &end);
            end.state = "ok".into();
        }
        Err(line) => {
            log::action(&format!("{key}: the pass did not end: {line}"));
            end.state = "failed".into();
            end.line = line;
        }
    }
    pass.put_end(ctx, &end)?;
    crate::view::write(ctx, state_dir)
}

/// Pending posts nobody is doing any more, done by the check.
pub fn resume(ctx: &mut Ctx, state_dir: &StateDir) {
    let Ok(ends) = keep::notes(ctx.conn, END) else {
        return;
    };
    let settings = state_dir.settings();
    for (key, text) in ends {
        let stuck = serde_json::from_str::<End>(&text)
            .is_ok_and(|end| end.state == "pending" && end.at + ABANDONED < ctx.now);
        let Ok(pr_key) = key.parse::<PrKey>() else {
            continue;
        };
        if let (true, Some(repo)) = (stuck, settings.repo(pr_key.repo())) {
            let _ = finish(ctx, state_dir, &repo, &pr_key);
        }
    }
}

fn post_all(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    repo: &Repo,
    pr: &PrKey,
    end: &End,
) -> Result<(), String> {
    let key = pr.to_string();
    let at = (repo, pr);
    let held = claim::lock(ctx.conn, &key).map_err(|why| why.line)?;
    if let Some(held) = held.filter(|held| held.session == end.session) {
        lock::take_off(ctx.conn, at, &held, (ctx.now, state_dir), end.no_mark)?;
    }
    let facts = Github::find()?.pr(repo, pr.number()).facts()?;
    if facts.open {
        let level = level::of(state_dir, &repo.name, &end.author);
        let mut carried = false;
        if facts.head == end.head {
            carried = verdict(ctx, at, &level, end)?;
        } else {
            log::action(&format!(
                "{key}: the head moved to {}: no verdict for {}",
                facts.head, end.head
            ));
        }
        if let (false, Some(text)) = (carried, &end.note) {
            triage_note(ctx, at, &end.head, text)?;
        }
    }
    if !end.no_mark {
        claim::mark(ctx.conn, &key, &end.head).map_err(|why| why.line)?;
        ReviewPass::of(&key)
            .settle(ctx, &end.session, &end.head)
            .map_err(|why| why.line)?;
    }
    Ok(())
}

fn verdict(
    ctx: &mut Ctx,
    (repo, pr): (&Repo, &PrKey),
    level: &Level,
    end: &End,
) -> Result<bool, String> {
    let key = &pr.to_string();
    let head = end.head.as_str();
    let (event, body) = match end.verdict.as_str() {
        // The comment review is the triage: its body is the triage text.
        "comment" => (
            "COMMENT",
            framed(
                head,
                Thread::any_open(&Github::find()?.pr(repo, pr.number()).threads()?, &repo.me),
                end.note.as_deref().unwrap_or(""),
            ),
        ),
        "approve" => ("APPROVE", String::new()),
        // Findings that stand post nothing: the lock was the change request, and a dropped approval stays gone.
        "request" => {
            claim::offer(ctx.conn, key, None).map_err(|why| why.line)?;
            return Ok(false);
        }
        _ => return Ok(false),
    };
    let old = claim::note(ctx.conn, key).map_err(|why| why.line)?;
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
        claim::put_note(ctx.conn, key, &triage).map_err(|why| why.line)?;
        triage.replace(old, repo, pr)?;
    }
    let offer = (carried && !level.comments_only()).then_some(head);
    if offer.is_some() || event == "APPROVE" {
        claim::drop_approval(ctx.conn, key, None).map_err(|why| why.line)?;
    }
    claim::offer(ctx.conn, key, offer).map_err(|why| why.line)?;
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
    match text.trim() {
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
) -> Result<(), String> {
    let key = &pr.to_string();
    let github = Github::find()?;
    let on_github = github.pr(repo, pr.number());
    let open = Thread::any_open(&on_github.threads()?, &repo.me);
    let old = claim::note(ctx.conn, key).map_err(|why| why.line)?;
    let id = on_github.note(&framed(head, open, text)).landed()?;
    let triage = claim::Triage { id, review: false };
    claim::put_note(ctx.conn, key, &triage).map_err(|why| why.line)?;
    triage.replace(old, repo, pr)
}

/// The pass's end, as the session asked for it and as posting it went.
impl ReviewPass<'_> {
    fn end(&self, ctx: &Ctx) -> Result<Option<End>, Failure> {
        let key = self.key();
        keep::note_get(ctx.conn, END, key)?
            .map(|text| {
                serde_json::from_str(&text).map_err(|why| usage(format!("{END} of {key}: {why}")))
            })
            .transpose()
    }

    fn put_end(&self, ctx: &mut Ctx, end: &End) -> Result<(), Failure> {
        let text = serde_json::to_string(end).map_err(|why| usage(format!("{END}: {why}")))?;
        keep::note_put(ctx.conn, END, self.key(), &text)
    }

    /// The run the pass was: finished with the comments it posted, or stopped when it was ended early.
    fn keep_run(&self, ctx: &mut Ctx, end: &End) {
        let findings = runs::posted(ctx.conn, self.key()).unwrap_or_default();
        let how = if end.no_mark {
            How::Stopped
        } else {
            How::Finished { findings }
        };
        let _ = runs::end(
            ctx,
            self.key(),
            &Ended {
                session: &end.session,
                head: &end.head,
                private: false,
                how,
            },
        );
    }

    /// A posting for the PR is on its way.
    pub fn end_pending(&self, ctx: &Ctx) -> bool {
        self.end(ctx)
            .ok()
            .flatten()
            .is_some_and(|end| end.state == "pending")
    }

    /// What the pass end still has to do, in a line: a posting on its way, or one that failed and waits for the
    /// session to end the pass again.
    pub fn end_waiting(&self, ctx: &Ctx) -> Option<String> {
        let end = self.end(ctx).ok().flatten()?;
        match end.state.as_str() {
            "pending" => Some("pass end: posting, not finished".into()),
            "failed" => Some(format!("pass end: failed, {}", end.line)),
            _ => None,
        }
    }

    /// The pass is over: its worker is free and it does not start again for this head.
    pub(crate) fn settle(&self, ctx: &mut Ctx, session: &str, head: &str) -> Result<(), Failure> {
        if self.state(ctx)?.as_deref() == Some("running") {
            self.advance(ctx, PassEvent::Done, Who::Session(session))?;
            self.ended_on(ctx, head)?;
            closes::pass_ended(ctx, self.key())?;
            let word = if runs::posted(ctx.conn, self.key())? > 0 {
                "findings"
            } else {
                "nothing"
            };
            self.review_over(ctx, word)?;
        }
        Ok(())
    }

    /// The PR's In review job ends with the pass: the PR goes where its picture says. A private review of yours ends
    /// its job with `self-end`.
    fn review_over(&self, ctx: &mut Ctx, word: &str) -> Result<(), Failure> {
        let Ok(pr) = PullRequest::load(ctx, self.key()) else {
            return Ok(());
        };
        let kept = pr.kept();
        if pr.is_in_review() && kept.job.starts_with("review-") && !ctx.picture(self.key())?.mine {
            done::apply(ctx, self.key(), word, &kept.job)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::framed;

    #[test]
    fn the_triage_note_starts_with_the_line_pr_watch_builds_and_the_sessions_file_goes_under_it() {
        let head = "abc1234def5678";
        assert_eq!(
            framed(head, false, "Fixed in `def5678`.\n"),
            "**Triage: head `abc1234`.** Nothing outstanding.\n\nFixed in `def5678`."
        );
        assert_eq!(
            framed(head, false, ""),
            "**Triage: head `abc1234`.** Nothing outstanding."
        );
        assert_eq!(
            framed(head, true, "Fix the guard."),
            "**Triage: head `abc1234`.**\n\nFix the guard."
        );
    }

    #[test]
    fn the_built_first_line_passes_the_writing_check() {
        for open in [true, false] {
            let note = framed("abc1234def", open, "");
            let (lines, _) = prw_writing::report("note", &note);
            assert!(
                !lines.iter().any(|l| l.contains("unslop 13")),
                "{note}: {lines:?}"
            );
        }
    }
}
