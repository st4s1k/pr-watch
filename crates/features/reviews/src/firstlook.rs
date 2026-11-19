//! A repo's first look starts no review of another's PR: each open one it lists waits for its next push or its next word, as the old
//! app did ("from the next push (repo just added)"). A repo counts as looked at once a check read it, or once it
//! had PRs in the state (the old app's, folded in).
use std::collections::HashSet;

use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;

use crate::act::NOT_STARTED;

/// The card's words while a PR waits for its next push.
pub const NEXT_PUSH: &str = "from the next push (repo just added)";
const HELD: &str = "firstlook";

/// The first look at a repo just added: its open PRs are not reviewed.
pub struct FirstLook;

impl FirstLook {
    fn file(state_dir: &StateDir) -> std::path::PathBuf {
        state_dir.config().with_file_name("looked-repos.json")
    }

    fn looked(state_dir: &StateDir) -> HashSet<String> {
        std::fs::read_to_string(Self::file(state_dir))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// What a PR looks like to the hold: its head and how many people spoke and reviews are on it (a second word of
    /// one person leaves it as it was, as before words were listed one by one).
    pub(crate) fn signature(picture: &Picture) -> String {
        let speakers: HashSet<&str> = picture.said.iter().map(|said| said.by.as_str()).collect();
        format!(
            "{}|{}|{}",
            picture.head,
            speakers.len(),
            picture.reviews.len()
        )
    }

    /// After a check read `repos` (name, read well): the PRs it found in a repo not looked at before wait for a push.
    /// `known`: the repos that had PRs in the state before this check.
    pub fn mark(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[(String, bool)],
        known: &HashSet<String>,
        found: &[Picture],
    ) -> Result<(), Failure> {
        let mut done = Self::looked(state_dir);
        let before = done.len();
        for (repo, read_well) in repos {
            if !read_well || known.contains(repo) || !done.insert(repo.clone()) {
                continue;
            }
            // yours wait for no push: a PR of yours never met gets its private review at once
            for picture in found
                .iter()
                .filter(|one| PrKey::repo_of(&one.key) == Some(repo.as_str()) && !one.mine)
            {
                keep::Keep::on(ctx.conn).note_put(HELD, &picture.key, &Self::signature(picture))?;
                keep::Keep::on(ctx.conn).note_put(NOT_STARTED, &picture.key, NEXT_PUSH)?;
            }
        }
        if done.len() != before {
            let _ = std::fs::write(
                Self::file(state_dir),
                serde_json::to_string(&done).unwrap_or_default(),
            );
        }
        Ok(())
    }

    /// Whether the PR still waits for its first push or word: its head, words and reviews are as the first look left them.
    /// Any change ends the wait and the rules say what to do.
    pub fn holds(ctx: &mut Ctx, key: &str) -> Result<bool, Failure> {
        let Some(kept) = keep::Keep::on(ctx.conn).note_get(HELD, key)? else {
            return Ok(false);
        };
        if kept == Self::signature(&ctx.picture(key)?) {
            return Ok(true);
        }
        keep::Keep::on(ctx.conn).note_del(HELD, key)?;
        keep::Keep::on(ctx.conn).note_del(NOT_STARTED, key)?;
        Ok(false)
    }
}
