//! What a rebase that pushed leaves, before its job ends: the private review carried over when no patch changed, the
//! card's result, the ticket's session told and the one comment on the PR.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::github::Github;
use prw_core::settings::Repo;
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_pr::engine::{Ctx, PRIVATE, REBASED_SAME};
use prw_pr::items::DETAIL;
use prw_pr::picture::Picture;

use crate::note::{self, Why};
use prw_push::rangediff::{self, Span};

use crate::{linemap, result};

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
    let compared = rangediff::compare(
        git,
        folder,
        Span {
            base: &old_base,
            head: &picture.head,
        },
        Span {
            base: &onto,
            head: &now,
        },
    );
    let mut carried = false;
    if compared.same == Some(true) {
        same_as_before(ctx, key, (&picture.head, &now))?;
        carried = carry_review(ctx, git, folder, key, (&picture.head, &now))?;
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

// A rebase that changed no patch keeps the private review of your PR: the head it read moves to the rebased head and its
// findings, marks kept, follow main's changes to their lines, so no new pass reads what it has read.
/// Move the private review of `key` from the head `old` (the one the rebase started from) to `new`. True when the
/// review had read `old` and moved; false when it had read some other head, or none.
fn carry_review(
    ctx: &mut Ctx,
    git: &Git,
    folder: &Path,
    key: &str,
    (old, new): (&str, &str),
) -> Result<bool, Failure> {
    if keep::note_get(ctx.conn, PRIVATE, key)?.as_deref() != Some(old) {
        return Ok(false);
    }
    for (item, kind) in keep::items_of(ctx.conn, key)? {
        if kind != "finding" {
            continue;
        }
        let at = format!("{key}/{item}");
        let Some(mut found) = keep::note_get(ctx.conn, DETAIL, &at)?
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        else {
            continue;
        };
        let (file, line) = (
            found["file"].as_str().unwrap_or_default().to_string(),
            found["line"].as_u64().and_then(|l| u32::try_from(l).ok()),
        );
        if let (false, Some(line)) = (file.is_empty(), line) {
            found["line"] = linemap::moved(git, folder, (old, new), (&file, line)).into();
            keep::note_put(ctx.conn, DETAIL, &at, &found.to_string())?;
        }
    }
    keep::note_put(ctx.conn, PRIVATE, key, new)?;
    Ok(true)
}
