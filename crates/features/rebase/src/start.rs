use std::path::Path;

use prw_core::git::said;
use prw_core::gitcli::GitCli;
use prw_core::keep;
use prw_core::wire::{usage, Failure};
use prw_pr::engine::Ctx;

const KEPT: &str = "rebase-start";

#[derive(Debug, PartialEq, Eq)]
pub struct Start {
    pub head: String,
    pub onto: String,
    pub upstream: String,
}

impl Start {
    pub fn keep_now(
        ctx: &mut Ctx,
        git: &GitCli,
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

    pub fn base(&self) -> Option<&str> {
        self.upstream.strip_prefix("refs/remotes/origin/")
    }

    pub fn clear(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(KEPT, key)
    }

    pub fn base_moved(&self, git: &GitCli, folder: &Path) -> bool {
        git.run(folder, &["rev-parse", &self.upstream])
            .map_or(true, |now| now != self.onto)
    }
}
