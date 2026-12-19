use std::path::Path;

use prw_core::git::Git;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::failure::{usage, Failure};

const KEPT: &str = "rebase-start";

#[derive(Debug, PartialEq, Eq)]
pub struct Start {
    pub head: String,
    pub onto: String,
    pub upstream: String,
}

impl Start {
    #[cfg(test)]
    pub fn keep_now(
        ctx: &mut Ctx,
        git: &dyn Git,
        folder: &Path,
        key: &str,
        head: &str,
        upstream: &str,
    ) -> Result<(), Failure> {
        Self::keep_in(
            &prw_pr::lane::DirectCtx::on(ctx),
            git,
            folder,
            key,
            head,
            upstream,
            None,
        )
    }

    pub fn keep_in(
        lane: &impl CtxLane,
        git: &dyn Git,
        folder: &Path,
        key: &str,
        head: &str,
        upstream: &str,
        version: Option<i64>,
    ) -> Result<(), Failure> {
        let onto = git
            .resolve(folder, upstream)
            .ok_or_else(|| usage(format!("no {upstream} in the checkout")))?;
        let (key_s, value) = (key.to_string(), format!("{head} {onto} {upstream}"));
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            keep::Keep::on(ctx.conn).note_put(KEPT, &key_s, &value)
        })?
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

    pub fn base_moved(&self, git: &dyn Git, folder: &Path) -> bool {
        git.resolve(folder, &self.upstream)
            .as_ref()
            .map(prw_types::CommitSha::as_str)
            != Some(self.onto.as_str())
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
