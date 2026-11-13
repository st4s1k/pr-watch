//! What a rebase that pushed leaves, before its job ends: the private review carried over when no patch changed, the
//! card's result, the ticket's session told and the one comment on the PR.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::PathBuf;

use prw_core::git::Git;
use prw_core::github::Github;
use prw_core::settings::Repo;
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_pr::engine::{Ctx, REBASED_SAME};
use prw_pr::picture::Picture;

use crate::note::{self, Why};
use crate::{carry, rangediff, result};

/// How a pushed rebase moved the PR, for its comment and its card.
pub struct Told<'a> {
    pub why: Why,
    /// The base's name and its ref in the clone.
    pub base: (&'a str, &'a str),
    /// The head a PR built on another left its base at (`since`), None for a PR on main.
    pub since: Option<&'a str>,
}

/// The rebase changed no patch: `new` is `old` and every head `old` was the same as. A reviewer's verdict on one of
/// them still holds for `new`, so nobody is asked to review again.
fn same_as_before(ctx: &mut Ctx, key: &str, (old, new): (&str, &str)) -> Result<(), Failure> {
    let before = keep::note_get(ctx.conn, REBASED_SAME, &format!("{key}/{old}"))?;
    let heads = [before.as_deref().unwrap_or_default(), old].join(" ");
    keep::note_put(
        ctx.conn,
        REBASED_SAME,
        &format!("{key}/{new}"),
        heads.trim(),
    )
}

/// Do all of it. A comment GitHub does not take undoes nothing: the log says so.
pub fn after(
    ctx: &mut Ctx,
    (state_dir, repo): (&StateDir, &Repo),
    (git, folder, picture): (&Git, &PathBuf, &Picture),
    told: &Told,
) -> Result<(), Failure> {
    let key = picture.key.as_str();
    let sha = |name: &str| git.run(folder, &["rev-parse", name]).unwrap_or_default();
    let (onto, now) = (sha(told.base.1), sha("HEAD"));
    let old_base = told.since.map_or_else(
        || {
            git.run(folder, &["merge-base", &picture.head, &onto])
                .unwrap_or_default()
        },
        String::from,
    );
    let compared = rangediff::compare(git, folder, (&old_base, &picture.head), (&onto, &now));
    let mut carried = false;
    if compared.same == Some(true) {
        same_as_before(ctx, key, (&picture.head, &now))?;
        carried = carry::review(ctx, git, folder, key, (&picture.head, &now))?;
        if carried {
            log::action(&format!(
                "{key}: no patch changed: its private review moved to the new head"
            ));
        }
    }
    let words = note::words(&told.why, told.base.0, (&onto, &picture.head, &now));
    let patches = note::patches(&told.why, &compared);
    let rebased = result::Rebased {
        picture,
        base: told.base.0,
        onto: &onto,
        new_head: &now,
        text: words.clone(),
        patches: compared.same,
        carried,
        told: note::session_line(&told.why, (key, told.base.0), (&onto, &now), &compared),
    };
    result::rebased(ctx, state_dir, rebased)?;
    let check = Settings::of(state_dir).rebase_check(&repo.name);
    let body = note::text(&words, &patches, &check);
    let pr_key: PrKey = key.parse()?;
    let number = pr_key.number();
    let posted =
        Github::find().and_then(|github| github.pr(repo, number).comment_once(&body).landed());
    if let Err(failed) = posted {
        log::action(&format!("{key}: no comment after the push: {failed}"));
    }
    Ok(())
}
