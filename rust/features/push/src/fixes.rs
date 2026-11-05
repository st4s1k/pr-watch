//! `prw fixes-staged <repo> <pr> [--note <file>] [--folder <path>]`: a session ends its job with "fixes staged". The
//! fixes stay where they are staged, and its note with them (note.rs); with Auto-push on the app pushes them at once,
//! with it off they wait for you.
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::wire::{refused, usage, Failure};
use prw_core::{checkouts, keep};
use prw_pr::done;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::items;

use crate::{note, push};

/// The jobs whose done is "fixes staged", and the word each one ends with.
const STAGERS: [(&str, &str); 3] = [
    ("fix", "fixes_staged"),
    ("build", "fixes_staged"),
    ("check", "fix_staged"),
];

pub struct Staged {
    pub answer: Answer,
    /// `pushed`, `lease_lost`, `staged` (Auto-push is off) or `held` (your own checkout forbids it): the last two
    /// pushed nothing.
    pub outcome: &'static str,
    /// Why the push is held, when it is (local.rs).
    pub held: Option<String>,
}

impl Staged {
    fn new(answer: Answer, outcome: &'static str) -> Staged {
        Staged {
            answer,
            outcome,
            held: None,
        }
    }
}

/// The session's word that it staged its fixes in `folder` (the PR's worktree when none is said), with the text of its
/// push `note` if it wrote one.
pub fn run(
    ctx: &mut Ctx,
    state_dir: &Path,
    repo: &str,
    number: u64,
    folder: Option<&str>,
    note: Option<&str>,
) -> Result<Staged, Failure> {
    let key = crate::key_of(repo, number);
    let (kept, _) = ctx.row(&key)?;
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
    let folder: PathBuf = folder.map_or_else(
        || checkouts::worktree(state_dir, repo, number),
        PathBuf::from,
    );
    let git = Git::find().map_err(usage)?;
    let head = head_of(&git, &folder)?;
    keep::put_staged(ctx.conn, &key, &folder.to_string_lossy(), &head, ctx.now)?;
    if let Some(text) = note {
        note::keep_for(ctx, &key, text)?;
    }
    stage_items(ctx, &key, &job)?;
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

/// The head the session read, and a check that something is staged on it.
fn head_of(git: &Git, folder: &Path) -> Result<String, Failure> {
    if !folder.join(".git").exists() {
        return Err(refused(format!(
            "{} is no worktree: `prw checkout` makes the PR's",
            folder.display()
        )));
    }
    if git.run(folder, &["diff", "--cached", "--quiet"]).is_ok() {
        return Err(refused(format!(
            "nothing is staged in {}: `git add` the fixes first",
            folder.display()
        )));
    }
    git.run(folder, &["rev-parse", "HEAD"])
        .map_err(|why| usage(said(why)))
}

/// Each item the session fixed is staged with them.
fn stage_items(ctx: &mut Ctx, key: &str, job: &str) -> Result<(), Failure> {
    let by = format!("session:{job}");
    for row in items::list(ctx, key)?
        .iter()
        .filter(|row| row.state == "fixed_locally")
    {
        items::mov(ctx, key, &row.item, "stage", &by, job, None)?;
    }
    Ok(())
}
