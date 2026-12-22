use std::path::Path;

use prw_core::git::Git;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::request::PullRequest;
use prw_store::decision::Change;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{usage, Failure};
use prw_types::CommitSha;

use crate::rules::rebase::START_KEPT;
use crate::rules::start::StartRule;

#[derive(Debug, PartialEq, Eq)]
pub struct Start {
    pub head: String,
    pub onto: String,
    pub upstream: String,
    pub solved: Option<CommitSha>,
}

impl Start {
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
        let value = StartRule::format_note(head, &onto, upstream);
        let key_s = key.to_string();
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            Self::put(ctx, key_s, value)
        })?
    }

    pub fn keep_solved(&self, ctx: &mut Ctx, key: &str, solved: &CommitSha) -> Result<(), Failure> {
        Self::put(ctx, key.into(), StartRule::format_solved(self, solved))
    }

    fn put(ctx: &mut Ctx, key: String, value: String) -> Result<(), Failure> {
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(
            ctx.conn,
            &[Change::NoteText {
                kind: START_KEPT,
                key,
                value,
            }],
        )
        .map(|_| ())
        .map_err(ShellError::into_failure)
    }

    pub fn read(ctx: &Ctx, key: &str) -> Result<Option<Start>, Failure> {
        let kept = keep::Keep::on(ctx.conn).note_get(START_KEPT, key)?;
        Ok(kept
            .and_then(|kept| StartRule::parse(&kept))
            .map(|parsed| Start {
                head: parsed.head,
                onto: parsed.onto,
                upstream: parsed.upstream,
                solved: parsed.solved,
            }))
    }

    pub fn base(&self) -> Option<&str> {
        StartRule::base(&self.upstream)
    }

    pub fn clear(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(
            ctx.conn,
            &[Change::Clear {
                kind: START_KEPT,
                key: key.to_string(),
            }],
        )
        .map(|_| ())
        .map_err(ShellError::into_failure)
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
