//! What a rebase started from: the PR's head and the head of what it rebases onto, kept from the start until the
//! push. The check refreshes the PR's picture every minute, so a rebase that waits for the conflict session must not
//! read its heads from there: a push is made only onto the heads the rebase started from.
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::keep;
use prw_core::wire::{usage, Failure};
use prw_pr::engine::Ctx;

const KEPT: &str = "rebase-start";

/// The heads a rebase started from.
#[derive(Debug, PartialEq, Eq)]
pub struct Start {
    /// The PR's head: what the push leases on.
    pub head: String,
    /// The head of the branch it rebases onto, and that branch's ref in the clone.
    pub onto: String,
    pub upstream: String,
}

impl Start {
    /// Keep the heads a rebase of `key` starts from: the PR's `head` and where `upstream` is now.
    pub fn keep_now(
        ctx: &mut Ctx,
        git: &Git,
        folder: &Path,
        key: &str,
        head: &str,
        upstream: &str,
    ) -> Result<(), Failure> {
        let onto = git
            .run(folder, &["rev-parse", upstream])
            .map_err(|why| usage(said(why)))?;
        keep::Keep::on(ctx.conn).note_put(KEPT, key, &format!("{head} {onto} {upstream}"))
    }

    /// The heads kept for `key`; none for a job kept before PR Watch kept them.
    pub fn read(ctx: &Ctx, key: &str) -> Option<Start> {
        let kept = keep::Keep::on(ctx.conn)
            .note_get(KEPT, key)
            .ok()
            .flatten()?;
        let mut words = kept.split_whitespace().map(String::from);
        let (head, onto, upstream) = (words.next()?, words.next()?, words.next()?);
        Some(Start {
            head,
            onto,
            upstream,
        })
    }

    /// The rebase is over: nothing is kept.
    pub fn clear(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(KEPT, key)
    }

    /// True when the base is not where the rebase started: pushing would put the PR on a base that has moved.
    pub fn base_moved(&self, git: &Git, folder: &Path) -> bool {
        git.run(folder, &["rev-parse", &self.upstream])
            .map_or(true, |now| now != self.onto)
    }
}
