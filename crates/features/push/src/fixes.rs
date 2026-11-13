//! `prw fixes-staged <repo> <pr> [--note <file>] [--folder <path>]`: a session ends its job with "fixes staged". The
//! fixes stay where they are staged, and its note with them (note.rs). When Private review is on and a finding of the
//! review is among them, the review reads them first; then with Auto-push on the app pushes them, with it off they
//! wait for you.
use prw_core::checkouts::Checkouts;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::done;
use prw_pr::engine::{Answer, Ctx, STAGED_UNREAD};
use prw_pr::item::ItemEvent;
use prw_pr::items::{self, PrItem};
use prw_pr::request::PullRequest;

use crate::{nopush, note, push};

/// The jobs whose done is "fixes staged", and the word each one ends with.
const STAGERS: [(&str, &str); 3] = [
    ("fix", "fixes_staged"),
    ("build", "fixes_staged"),
    ("check", "fix_staged"),
];

pub struct Staged {
    pub answer: Answer,
    /// `pushed`, `lease_lost`, `staged` (the review reads them first, or Auto-push is off) or `held` (your own
    /// checkout forbids it): the last three pushed nothing.
    pub outcome: &'static str,
    /// Why the push is held, when it is (local.rs).
    pub held: Option<String>,
}

impl Staged {
    pub(crate) fn new(answer: Answer, outcome: &'static str) -> Staged {
        Staged {
            answer,
            outcome,
            held: None,
        }
    }
}

/// The session's word that it staged its fixes in `folder` (the PR's worktree when none is said), with the text of its
/// push `note` if it wrote one. `review`: Private review reads the PR's staged findings before the push.
pub fn run(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    pr: &PrKey,
    (folder, note): (Option<&str>, Option<&str>),
    review: bool,
) -> Result<Staged, Failure> {
    let key = pr.to_string();
    let kept = PullRequest::load(ctx, &key)?.into_kept();
    let job = kept.job.clone();
    let Some((_, word)) = STAGERS
        .iter()
        .find(|(kind, _)| job.starts_with(&format!("{kind}-")))
    else {
        return Err(refused(format!(
            "no fix job runs on {key}: it is {}",
            ctx.word(&kept.state)
        )));
    };
    let folder: PathBuf =
        folder.map_or_else(|| Checkouts::new(state_dir).pr_worktree(pr), PathBuf::from);
    let git = Git::find().map_err(usage)?;
    let Some(head) = head_of(&git, &folder)? else {
        return nopush::run(ctx, state_dir, (&key, &job), &folder);
    };
    let origin = ctx.picture(&key)?;
    if !origin.head.is_empty() && origin.head != head {
        return Err(refused(format!(
            "your branch and origin have diverged: rebase onto origin/{} and stage again",
            origin.branch
        )));
    }
    keep::put_staged(ctx.conn, &key, &folder.to_string_lossy(), &head, ctx.now)?;
    if let Some(text) = note {
        note::keep_for(ctx, &key, text)?;
    }
    stage_items(ctx, &key, &job)?;
    wait_for_review(ctx, &key, review)?;
    let answer = done::apply(ctx, &key, word, &job)?;
    let Some(start) = answer.start.clone().filter(|start| start.kind == "push") else {
        return Ok(Staged::new(answer, "staged"));
    };
    if let Some(why) = push::held(ctx, state_dir, &key)? {
        return Ok(Staged {
            held: Some(why),
            ..Staged::new(answer, "held")
        });
    }
    let (outcome, answer) = push::run(ctx, state_dir, &key, &start.job)?;
    Ok(Staged::new(answer, outcome.word()))
}

/// The head the session read; none when nothing is staged on it (a fix that is no commit, nopush.rs).
fn head_of(git: &Git, folder: &Path) -> Result<Option<String>, Failure> {
    if !folder.join(".git").exists() {
        return Err(refused(format!(
            "{} is no worktree: `prw checkout` makes the PR's",
            folder.display()
        )));
    }
    if git.run(folder, &["diff", "--cached", "--quiet"]).is_ok() {
        return Ok(None);
    }
    git.run(folder, &["rev-parse", "HEAD"])
        .map(Some)
        .map_err(|why| usage(said(why)))
}

/// The review's own findings among the staged fixes wait for the review to read them; the end of a pass takes the wait
/// away (reviews' `ReviewPass::ended_on`).
fn wait_for_review(ctx: &mut Ctx, key: &str, review: bool) -> Result<(), Failure> {
    let finding_staged = items::list(ctx, key)?
        .iter()
        .any(|row| row.kind == "finding" && row.state == "staged");
    if review && finding_staged {
        keep::note_put(ctx.conn, STAGED_UNREAD, key, "1")
    } else {
        keep::note_del(ctx.conn, STAGED_UNREAD, key)
    }
}

/// Each item the session fixed is staged with them.
fn stage_items(ctx: &mut Ctx, key: &str, job: &str) -> Result<(), Failure> {
    for row in items::list(ctx, key)?
        .iter()
        .filter(|row| row.state == "fixed_locally")
    {
        PrItem::of(key, &row.item).advance(ctx, ItemEvent::Stage, Who::Session(job), job)?;
    }
    Ok(())
}
