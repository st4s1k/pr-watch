//! A fix that is no commit: its files are outside the repo (a document written in the session's own folder), or the
//! only change is the description. Nothing is staged and no push could carry it, so the session's "fixes staged" ends
//! its job with nothing to push: the findings it fixed that way are done, and the replies it wrote go up now. With no
//! finding fixed that way, only a reply that speaks of no change goes up: one that speaks of a change would point at
//! a fix that is not on GitHub.
//!
//! A fix that is already in the pushed head (the review agreed, and the fix came with a rebase or your own push) has
//! nothing to stage either: its finding goes to Pushed, and the review reads the head again, as after a push.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_core::git::Git;
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::{Ctx, PASS_ENDED, PRIVATE};
use prw_pr::item::ItemEvent;
use prw_pr::items::{self, PrItem, FIXED_AT};
use prw_pr::picture::Thread;

use crate::fixes::Staged;
use crate::post::Post;
use crate::predit::Edited;
use prw_pr::items::ItemRow;
use prw_pr::request::PullRequest;

/// The outcome the session hears: its fixes are settled and nothing was pushed.
pub const NO_PUSH: &str = "no_push";

/// What a refusal says of a fix with nothing to stage: the word for each kind.
pub const NO_STAGE: &str = "a fix with no code: `prw settled <id> no-code`; one already in the pushed head: `prw settled <id> fixed`";

/// The pushed head of a PR (its key), as the place of a fix that needs no staging.
pub struct PushedHead<'a>(pub &'a str);

impl PushedHead<'_> {
    /// The fix is already in the pushed head: `folder` is a worktree at that head, with no change of its own.
    pub fn holds(&self, ctx: &Ctx, folder: &Path) -> Result<bool, Failure> {
        let head = ctx.picture(self.0)?.head;
        let git = Git::find().map_err(usage)?;
        let clean = git
            .run(folder, &["status", "--porcelain", "--untracked-files=no"])
            .is_ok_and(|changes| changes.is_empty());
        let at_head = git
            .run(folder, &["rev-parse", "HEAD"])
            .is_ok_and(|at| at == head);
        Ok(folder.join(".git").exists() && clean && at_head)
    }
}

/// What the session's word "fixes staged" does when nothing is staged.
pub struct NoPush;

impl NoPush {
    /// The session's word with nothing staged in `folder`: refused unless its fixes are no commit, or are in the pushed
    /// head already. Any other finding fixed in a folder of the repo needs its `git add`; a job that is not a fix
    /// session's has no such fix.
    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
        folder: &Path,
    ) -> Result<Staged, Failure> {
        let nothing = || {
            refused(format!(
                "nothing is staged in {}: `git add` the fixes first ({NO_STAGE})",
                folder.display()
            ))
        };
        if !job.starts_with("fix-") {
            return Err(nothing());
        }
        let fixed: Vec<String> = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "fixed_locally")
            .map(|row| row.item)
            .collect();
        let mut pushed: Vec<&String> = Vec::new();
        for id in &fixed {
            let place = keep::Keep::on(ctx.conn)
                .note_get(FIXED_AT, &format!("{key}/{id}"))?
                .unwrap_or_default();
            if PushedHead(key).holds(ctx, Path::new(&place))? {
                pushed.push(id);
            } else if !Self::outside_repo(&place) {
                return Err(nothing());
            }
        }
        let written = keep::Replies::on(ctx.conn).written(key)?;
        if fixed.is_empty() && written.is_empty() {
            return Err(nothing());
        }
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        if fixed.is_empty() && !Edited(key).is_kept(ctx.conn) {
            for reply in &written {
                if Self::speaks_of_change(ctx, key, &reply.thread)? {
                    return Err(refused(format!(
                        "nothing is staged in {}, and your reply to {} speaks of a change: `git add` it there (or pass --folder), then run this again",
                        folder.display(),
                        reply.thread
                    )));
                }
            }
        }
        for id in &fixed {
            let item = PrItem::of(key, id);
            if pushed.contains(&id) {
                item.advance(ctx, ItemEvent::Stage, Who::Session(job), job)?;
                item.advance(ctx, ItemEvent::Push, Who::App, job)?;
            } else {
                item.advance(ctx, ItemEvent::Applied, Who::Session(job), job)?;
            }
        }
        if !pushed.is_empty() {
            // the review confirms a fix it has not read as one: the head is no longer reviewed
            keep::Keep::on(ctx.conn).note_del(PRIVATE, key)?;
            keep::Keep::on(ctx.conn).note_del(PASS_ENDED, key)?;
        }
        for reply in &written {
            keep::Replies::on(ctx.conn).due_now(reply.id)?;
        }
        let repo = Settings::of(state_dir)
            .repo(name)
            .ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
        Post::due(ctx, &repo, key);
        let answer = PullRequest::done(ctx, key, "nothing_to_fix", job)?;
        Ok(Staged::new(answer, NO_PUSH))
    }

    /// The reply on `thread` speaks of a change: the session's word for it is no "not changed" and no "your call". A plain
    /// reply has no word.
    fn speaks_of_change(ctx: &Ctx, key: &str, thread: &str) -> Result<bool, Failure> {
        let word = keep::Keep::on(ctx.conn)
            .note_get(items::SAID, &format!("{key}/{thread}"))?
            .unwrap_or_default();
        Ok(!(word.starts_with(Thread::UNCHANGED) || word.starts_with("your call")))
    }

    /// The diff at `place` changes only files on this Mac by their absolute path, as a document written in the session's
    /// own folder does; a path of the repo does not. A folder is no diff.
    fn outside_repo(place: &str) -> bool {
        let Ok(text) = std::fs::read_to_string(place) else {
            return false;
        };
        let paths: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("+++ "))
            .map(|path| path.split('\t').next().unwrap_or(path))
            .filter(|path| *path != "/dev/null")
            .collect();
        !paths.is_empty() && paths.iter().all(|path| Self::on_this_mac(path))
    }

    /// A diff path ("b/private/tmp/x", its first folder is git's) is a file on this Mac, or was one: its first two folders
    /// exist, as those of a scratchpad do after the session deleted its file.
    fn on_this_mac(path: &str) -> bool {
        let rest = path.split_once('/').map_or(path, |(_, rest)| rest);
        let absolute = format!("/{rest}");
        if Path::new(&absolute).is_file() {
            return true;
        }
        let folders: Vec<&str> = absolute.split('/').collect();
        folders.len() > 3 && Path::new(&folders[..3].join("/")).is_dir()
    }
}
