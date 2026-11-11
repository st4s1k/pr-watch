//! A fix that is no commit: its files are outside the repo (a document written in the session's own folder), or the
//! only change is the description. Nothing is staged and no push could carry it, so the session's "fixes staged" ends
//! its job with nothing to push: the findings it fixed that way are done, and the replies it wrote go up now. With no
//! finding fixed that way, only a reply that speaks of no change goes up: one that speaks of a change would point at
//! a fix that is not on GitHub.
use prw_core::prkey::PrKey;
use std::path::Path;

use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_core::{keep, settings};
use prw_pr::closed::UNCHANGED;
use prw_pr::done;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{self, PrItem, FIXED_AT};

use crate::fixes::Staged;
use crate::post;
use crate::predit::Edited;

/// The outcome the session hears: its fixes are settled and nothing was pushed.
pub const NO_PUSH: &str = "no_push";

/// The session's word with nothing staged in `folder`: refused unless its fixes are no commit. A finding fixed in a
/// folder of the repo needs its `git add`; a job that is not a fix session's has no such fix.
pub fn run(
    ctx: &mut Ctx,
    state_dir: &Path,
    (key, job): (&str, &str),
    folder: &Path,
) -> Result<Staged, Failure> {
    let nothing = || {
        refused(format!(
            "nothing is staged in {}: `git add` the fixes first (a fix with no code: `prw settled <id> no-code`)",
            folder.display()
        ))
    };
    if !job.starts_with("fix-") {
        return Err(nothing());
    }
    let fixed: Vec<String> = items::list(ctx, key)?
        .into_iter()
        .filter(|row| row.state == "fixed_locally")
        .map(|row| row.item)
        .collect();
    for id in &fixed {
        let place = keep::note_get(ctx.conn, FIXED_AT, &format!("{key}/{id}"))?;
        if !place.is_some_and(|place| outside_repo(&place)) {
            return Err(nothing());
        }
    }
    let written = keep::written_replies(ctx.conn, key)?;
    if fixed.is_empty() && written.is_empty() {
        return Err(nothing());
    }
    let pr_key: PrKey = key.parse()?;
    let name = pr_key.repo();
    if fixed.is_empty() && !Edited(key).is_kept(ctx.conn) {
        for reply in &written {
            if speaks_of_change(ctx, key, &reply.thread)? {
                return Err(refused(format!(
                    "nothing is staged in {}, and your reply to {} speaks of a change: `git add` it there (or pass --folder), then run this again",
                    folder.display(),
                    reply.thread
                )));
            }
        }
    }
    for id in &fixed {
        PrItem::of(key, id).advance(ctx, ItemEvent::Applied, Who::Session(job), job)?;
    }
    for reply in &written {
        keep::reply_due(ctx.conn, reply.id)?;
    }
    let repo = settings::repo(state_dir, name)
        .ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
    post::due(ctx, &repo, key);
    let answer = done::apply(ctx, key, "nothing_to_fix", job)?;
    Ok(Staged::new(answer, NO_PUSH))
}

/// The reply on `thread` speaks of a change: the session's word for it is no "not changed" and no "your call". A plain
/// reply has no word.
fn speaks_of_change(ctx: &Ctx, key: &str, thread: &str) -> Result<bool, Failure> {
    let word =
        keep::note_get(ctx.conn, items::SAID, &format!("{key}/{thread}"))?.unwrap_or_default();
    Ok(!(word.starts_with(UNCHANGED) || word.starts_with("your call")))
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
    !paths.is_empty() && paths.iter().all(|path| on_this_mac(path))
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
