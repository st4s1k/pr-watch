//! The end of a pass: the lock gets its final body and comes off, the verdict and the triage note go up, the head is
//! marked reviewed only when both were posted, and the claim is released when the whole end is done. `run` writes what is to be posted,
//! starts the posting as a program of its own and answers within `ANSWER` (its limit, `PRW_ANSWER_MS` for tests):
//! a slow GitHub does not hold the session, the posting goes on. A failed post is one line and marks nothing.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prw_core::github::{Github, Thread, Wrote};
use prw_core::log;
use prw_core::pass::PassEvent;
use prw_core::settings::Repo;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use serde_json::Value;

use crate::claim::{Claim, EndAsk, Triage};
use crate::level::Level;
use crate::lock::{Lock, Off};
use crate::lockqa::Plan;
use crate::pass::{Ending, ReviewPass, CARRIED};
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
            if ask.verdict == "approve"
                && Self::holds_approval(ask.note.as_deref(), &Self::threads_or_none(repo, pr))
            {
                return Err(refused(format!(
                    "{key}: the note lists an open ask: it holds the approval: end with --verdict comment; another reviewer's question goes under Other reviewers"
                )));
            }
            if ask.verdict == "approve" && Self::off_default_base(repo, pr) {
                return Err(refused(format!(
                    "{key}: Base is not the default branch: no approval: end with --verdict comment"
                )));
            }
            if ask.verdict == "request" && Self::only_existing(pr, repo) {
                return Err(refused(format!(
                "{key}: every open finding of yours is Already there and holds no approval: end with --verdict comment, or approve while Approve by itself is on"
            )));
            }
        }
        let pass = ReviewPass::of(&key);
        let new_ask = EndAsk {
            verdict: ask.verdict.into(),
            note: ask.note.clone(),
            no_mark: ask.no_mark,
        };
        // an end that is Ending keeps its ask while it posts; one that failed takes the session's new ask
        let ending = pass.ending(ctx)?;
        let same = claim.end.as_ref().is_some_and(|end| {
            end.verdict == new_ask.verdict
                && end.note == new_ask.note
                && end.no_mark == new_ask.no_mark
        });
        match ending {
            None => {
                Claim::ask_end(ctx.conn, &key, &claim.session, &new_ask)?;
                pass.advance(ctx, PassEvent::End, Who::Session(&claim.session))?;
            }
            Some(ending) if !same && ending.failed.is_some() => {
                // a new ask starts the end again: the receipts of the old ask no longer count
                Claim::ask_end(ctx.conn, &key, &claim.session, &new_ask)?;
                pass.advance(ctx, PassEvent::End, Who::Session(&claim.session))?;
            }
            Some(_) if !same => {
                return Err(refused(format!(
                    "{key}: the end is posting with its first ask: wait for it, then end again"
                )));
            }
            Some(_) => {}
        }
        let began = pass.ending(ctx)?.map_or(0, |ending| ending.version);
        Self::start(state_dir, pr)?;
        let ends = Instant::now() + Self::answer_within();
        loop {
            if pass.state(ctx)?.as_deref() == Some("ended") {
                return Ok(format!(
                    "{key}: pass ended at {}, verdict {}\n",
                    claim.head, ask.verdict
                ));
            }
            if let Some(line) = pass
                .ending(ctx)?
                .filter(|ending| ending.version > began)
                .and_then(|ending| ending.failed)
            {
                return Err(refused(line));
            }
            if Instant::now() >= ends {
                return Ok(format!(
                    "{key}: the posting goes on, the head is marked when it is done\n"
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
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

    /// Do the posting of `key`'s end. One poster takes it (a move pinned to the version it read); a second, or a first
    /// that is still going, does nothing. The claim is released when the whole end is done, and stays when it failed.
    pub fn finish(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<(), Failure> {
        let key = pr.to_string();
        let pass = ReviewPass::of(&key);
        let Some(mut ending) = pass.ending(ctx)? else {
            return Ok(());
        };
        let open =
            matches!(ending.last.as_str(), "end" | "fail") || ending.since + ABANDONED < ctx.now;
        if !open {
            return Ok(());
        }
        let Ok(version) = pass.receipt(ctx, PassEvent::Take, ending.version, "take") else {
            return Ok(());
        };
        ending.version = version;
        let Some((claim, ask)) = Claim::held(ctx.conn, &key, ctx.now)?
            .and_then(|claim| Some((claim.clone(), claim.end?)))
        else {
            // its session died: the claim went stale, nothing is left to post
            log::action(&format!(
                "{key}: the end has no claim to post for: it is let go"
            ));
            pass.receipt(ctx, PassEvent::Done, ending.version, "no claim")?;
            return Ok(());
        };
        match Self::post_all(ctx, state_dir, repo, pr, &claim, &ask, &mut ending) {
            Ok(()) => {
                pass.keep_run(ctx, &claim, ask.no_mark);
                if ask.no_mark {
                    // ended early: the pass is done, it is no finished review
                    pass.advance(ctx, PassEvent::Done, Who::App)?;
                } else {
                    pass.settle(ctx, &claim.session, &claim.head)?;
                }
                Claim::release(ctx.conn, &key, &claim.session)?;
            }
            Err(line) => {
                log::action(&format!("{key}: the pass did not end: {line}"));
                let _ = pass.receipt(ctx, PassEvent::Fail, ending.version, &line.to_string());
            }
        }
        View::write(ctx, state_dir)
    }

    /// Ends nobody is posting any more (their poster died, or they failed), done again by the check.
    pub fn resume(ctx: &mut Ctx, state_dir: &StateDir) {
        let settings = Settings::of(state_dir);
        for key in ReviewPass::keys_in(ctx, "ending").unwrap_or_default() {
            let stuck = ReviewPass::of(&key)
                .ending(ctx)
                .ok()
                .flatten()
                .is_some_and(|ending| ending.since + ABANDONED < ctx.now);
            let Ok(pr_key) = key.parse::<PrKey>() else {
                continue;
            };
            if let (true, Some(repo)) = (stuck, settings.repo(pr_key.repo())) {
                let _ = Self::finish(ctx, state_dir, &repo, &pr_key);
            }
        }
    }

    /// The four effects, each skipped when its receipt is there and followed by its own: the lock off, the verdict, the
    /// triage note and the head's mark (the mark only when verdict and note went).
    fn post_all(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        claim: &Claim,
        ask: &EndAsk,
        ending: &mut Ending,
    ) -> Result<(), Error> {
        let key = pr.to_string();
        let at = (repo, pr);
        let facts = Github::find()?.pr(repo, pr.number()).facts()?;
        let level = Level::of(state_dir, &repo.name, &claim.author);
        if !ending.has(PassEvent::LockOff) {
            let held = Lock::get(ctx.conn, &key)?;
            if let Some(held) = held.filter(|held| held.session == claim.session) {
                let off = if ask.no_mark {
                    Off::Early
                } else {
                    // A moved head posts no verdict and offers nothing: no reason is true then.
                    let current = facts.open && facts.head == claim.head;
                    Off::Reviewed(
                        current
                            .then(|| Self::no_approval(&level, ask, facts.to_default()))
                            .flatten(),
                    )
                };
                held.take_off(ctx.conn, at, (ctx.now, state_dir), off)?;
            }
            ending.receipt(ctx, &key, PassEvent::LockOff, "lock off")?;
        }
        let mut carried = ending.carried();
        if !ending.has(PassEvent::Verdict) {
            let mut why = "none";
            if facts.open {
                if facts.head == claim.head {
                    carried = Self::verdict(ctx, at, &level, (claim, ask), facts.to_default())?;
                    why = if carried { CARRIED } else { "posted" };
                } else {
                    log::action(&format!(
                        "{key}: the head moved to {}: no verdict for {}",
                        facts.head, claim.head
                    ));
                    why = "head moved";
                }
            }
            ending.receipt(ctx, &key, PassEvent::Verdict, why)?;
        }
        if !ending.has(PassEvent::Note) {
            if let (true, false, Some(text)) = (facts.open, carried, &ask.note) {
                Self::triage_note(ctx, at, &claim.head, text)?;
            }
            ending.receipt(ctx, &key, PassEvent::Note, "note")?;
        }
        if !ask.no_mark && !ending.has(PassEvent::Mark) {
            Claim::mark(ctx.conn, &key, &claim.head)?;
            ending.receipt(ctx, &key, PassEvent::Mark, "mark")?;
        }
        Ok(())
    }

    /// Why a pass that ends with a comment gives no approval, for its "Reviewed" line: its level, or a base that is not
    /// the default branch (post.md's rule).
    fn no_approval(level: &Level, ask: &EndAsk, to_default: bool) -> Option<&'static str> {
        if ask.verdict != "comment" {
            return None;
        }
        if !level.comments_only() && !to_default {
            return Some("Base is not the default branch: no approval");
        }
        level.no_approval()
    }

    /// True when the PR's base is known not to be the default branch (unreadable facts: false, the end reads them again).
    fn off_default_base(repo: &Repo, pr: &PrKey) -> bool {
        Github::find()
            .and_then(|github| github.pr(repo, pr.number()).facts())
            .is_ok_and(|facts| !facts.to_default())
    }

    /// The PR's threads, or none when they cannot be read: the raw note then holds the approval, the safe side.
    fn threads_or_none(repo: &Repo, pr: &PrKey) -> Vec<Thread> {
        Github::find()
            .and_then(|github| github.pr(repo, pr.number()).threads())
            .unwrap_or_default()
    }

    /// Whether the note lists an ask of ours that is still open: lines of resolved threads do not count.
    fn holds_approval(note: Option<&str>, threads: &[Thread]) -> bool {
        note.is_some_and(|text| Self::lists(&Self::without_resolved(text, threads), &Self::OURS))
    }

    /// The heads of the note's asks of ours. Another reviewer's question goes under `OTHERS` and is theirs.
    const OURS: [&'static str; 3] = ["spec", "standards", "still open"];
    const OTHERS: &'static str = "other reviewers";

    /// Whether the note has a line that is only one of the heads (bold, a heading or with a colon).
    fn lists(text: &str, heads: &[&str]) -> bool {
        text.lines().any(|line| {
            let plain = line.trim_start_matches(['*', '#', '_', ' ']).to_lowercase();
            heads
                .iter()
                .filter_map(|head| plain.strip_prefix(head))
                .any(|rest| {
                    let rest = rest.trim_matches(['*', '_', ' ']);
                    rest.is_empty() || rest.starts_with(':')
                })
        })
    }

    fn verdict(
        ctx: &mut Ctx,
        (repo, pr): (&Repo, &PrKey),
        level: &Level,
        (claim, ask): (&Claim, &EndAsk),
        to_default: bool,
    ) -> Result<bool, Error> {
        let key = &pr.to_string();
        let head = claim.head.as_str();
        let (event, body) = match ask.verdict.as_str() {
            // The comment review is the triage: its body is the triage text.
            "comment" => (
                "COMMENT",
                Self::note_body(
                    head,
                    &Github::find()?.pr(repo, pr.number()).threads()?,
                    &repo.me,
                    ask.note.as_deref().unwrap_or(""),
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
        let id = Self::found_if_unsure(wrote, || {
            let first = body.lines().next().unwrap_or_default();
            let reviews = on_github.reviews().ok()?;
            Self::newest(&reviews, &repo.me, |one| {
                one["state"] == "COMMENTED"
                    && one["commit_id"] == head
                    && one["body"]
                        .as_str()
                        .is_some_and(|text| text.starts_with(first))
            })
        })?;
        let carried = ask.verdict == "comment";
        if carried {
            let triage = Triage { id, review: true };
            triage.put(ctx.conn, key)?;
            triage.replace(old, repo, pr)?;
        }
        let offer = (carried
            && !level.comments_only()
            && to_default
            && !Self::holds_approval(ask.note.as_deref(), &Self::threads_or_none(repo, pr)))
        .then_some(head);
        if offer.is_some() || event == "APPROVE" {
            Claim::drop_approval(ctx.conn, key, None)?;
        }
        Claim::offer(ctx.conn, key, offer)?;
        Ok(carried)
    }

    /// A post that may have landed (`Unsure`) is looked for before any retry: its id when it is there, else the error,
    /// and the retry posts it again.
    fn found_if_unsure(
        wrote: Wrote,
        find: impl FnOnce() -> Option<String>,
    ) -> Result<String, Error> {
        if matches!(wrote, Wrote::Unsure(_)) {
            if let Some(id) = find() {
                return Ok(id);
            }
        }
        Ok(wrote.landed()?)
    }

    /// The id of the newest of `me`'s entries that `wanted` takes.
    fn newest(entries: &[Value], me: &str, wanted: impl Fn(&Value) -> bool) -> Option<String> {
        entries
            .iter()
            .filter(|one| one["user"]["login"] == me && wanted(one))
            .filter_map(|one| one["id"].as_i64())
            .max()
            .map(|id| id.to_string())
    }

    /// The note as it goes up, from the threads read now: lines that link only resolved threads are left out, and
    /// anything open (a thread of ours, or a listed ask) keeps "Nothing outstanding." off.
    fn note_body(head: &str, threads: &[Thread], me: &str, text: &str) -> String {
        let text = Self::without_resolved(text, threads);
        let open = Thread::any_open(threads, me)
            || Self::lists(&text, &Self::OURS)
            || Self::lists(&text, &[Self::OTHERS]);
        Self::framed(head, open, &text)
    }

    /// The note without the lines that link only resolved threads, and without a head left with nothing under it.
    fn without_resolved(text: &str, threads: &[Thread]) -> String {
        let is_head =
            |line: &str| Self::lists(line, &Self::OURS) || Self::lists(line, &[Self::OTHERS]);
        let mut kept: Vec<&str> = Vec::new();
        // Index in `kept` of the last head, and whether it lost a line.
        let mut head: Option<(usize, bool)> = None;
        let emptied = |kept: &mut Vec<&str>, head: Option<(usize, bool)>| {
            if let Some((at, true)) = head {
                if kept[at + 1..].iter().all(|line| line.trim().is_empty()) {
                    kept.truncate(at);
                }
            }
        };
        for line in text.lines() {
            if is_head(line) {
                emptied(&mut kept, head);
                head = Some((kept.len(), false));
            } else if Thread::all_resolved(threads, line) {
                if let Some((_, lost)) = head.as_mut() {
                    *lost = true;
                }
                continue;
            }
            kept.push(line);
        }
        emptied(&mut kept, head);
        kept.join("\n")
    }

    /// The note's first line is PR Watch's: the head, and "Nothing outstanding." when nothing is open. The
    /// session's file goes under it.
    fn framed(head: &str, open: bool, text: &str) -> String {
        let short: String = head.chars().take(7).collect();
        let first = if open {
            format!("**Triage: head `{short}`.**")
        } else {
            format!("**Triage: head `{short}`.** Nothing outstanding.")
        };
        // The session may have written its own head line; the app's is the only one.
        let text = Self::without_head_line(text.trim());
        // With no thread of ours open the app's line already says it.
        let text = match open {
            true => text,
            false => text
                .strip_prefix("Nothing outstanding.")
                .map_or(text, str::trim_start),
        };
        match text {
            "" => first,
            under => format!("{first}\n\n{under}"),
        }
    }

    /// The text without its first line when that line names the head: "Triage: head" or "Head", bold or not, the
    /// sha a link, in backticks or bare.
    fn without_head_line(text: &str) -> &str {
        let first = text.lines().next().unwrap_or_default();
        let plain = first.trim_start_matches(['*', '_', ' ']).to_lowercase();
        let rest = plain
            .strip_prefix("triage: head")
            .or_else(|| plain.strip_prefix("head"));
        let names_head = rest.is_some_and(|rest| {
            rest.trim_start_matches([':', ' ', '*', '_'])
                .starts_with(|c: char| c.is_ascii_hexdigit() || c == '`' || c == '[')
                && !rest.starts_with(|c: char| c.is_alphabetic())
        });
        match names_head {
            true => text
                .split_once('\n')
                .map_or("", |(_, rest)| rest.trim_start()),
            false => text,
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
        let old = Triage::get(ctx.conn, key)?;
        let body = Self::note_body(head, &on_github.threads()?, &repo.me, text);
        let id = Self::found_if_unsure(on_github.note(&body), || {
            let first = body.lines().next().unwrap_or_default();
            let notes = on_github.conversation().ok()?;
            Self::newest(&notes, &repo.me, |one| {
                one["body"]
                    .as_str()
                    .is_some_and(|text| text.starts_with(first))
            })
        })?;
        let triage = Triage { id, review: false };
        triage.put(ctx.conn, key)?;
        triage.replace(old, repo, pr)
    }
}

#[cfg(test)]
#[path = "tests/endpass.rs"]
mod tests;
