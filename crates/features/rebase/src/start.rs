use std::path::Path;

use prw_core::git::Git;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::request::PullRequest;
use prw_store::decision::Change;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{usage, Failure};

use crate::rules::rebase::START_KEPT;
use crate::rules::start::StartRule;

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
        let value = StartRule::format_note(head, &onto, upstream);
        let key_s = key.to_string();
        lane.write(move |ctx| {
            if let Some(expected) = version {
                PullRequest::assert_version(ctx, &key_s, expected)?;
            }
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(
                ctx.conn,
                &[Change::NoteText {
                    kind: START_KEPT,
                    key: key_s,
                    value,
                }],
            )
            .map(|_| ())
            .map_err(ShellError::into_failure)
        })?
    }

    pub fn read(ctx: &Ctx, key: &str) -> Option<Start> {
        let kept = keep::Keep::on(ctx.conn)
            .note_get(START_KEPT, key)
            .ok()
            .flatten()?;
        let parsed = StartRule::parse(&kept)?;
        Some(Start {
            head: parsed.head,
            onto: parsed.onto,
            upstream: parsed.upstream,
        })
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

    #[cfg(test)]
    pub fn base_moved(&self, git: &dyn Git, folder: &Path) -> bool {
        StartRule::base_moved(git.resolve(folder, &self.upstream).as_ref(), &self.onto)
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
