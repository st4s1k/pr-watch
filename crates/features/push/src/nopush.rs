use prw_core::config::Settings;
use prw_core::state::State;
use prw_types::hostpath::HostPath;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::System;
use std::path::{Component, Path, PathBuf};

use prw_core::git::Git;
use prw_pr::engine::Ctx;
use prw_pr::items::{self, ItemRow, FIXED_AT};
use prw_pr::request::PullRequest;
use prw_store::door;
use prw_store::keep::{self, Say};
use prw_store::shell::{Shell, ShellError};
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};

use crate::fixes::Staged;
use crate::post::Post;
use crate::predit::Edited;
use crate::rules::nopush::{FixedItemSnap, NoPushAction, NoPushRule, NoPushSnap, ReplyChangeSnap};

pub const NO_PUSH: &str = "no_push";

pub const NO_STAGE: &str = "a fix with no code: `ticket-workflow settled <id> no-code`; one already in the pushed head: `ticket-workflow settled <id> fixed`";

pub struct PushedHead<'a> {
    pub key: &'a str,
    pub git: &'a dyn Git,
}

impl PushedHead<'_> {
    pub fn holds(&self, ctx: &Ctx, folder: &Path) -> Result<bool, Failure> {
        let head = ctx.picture(self.key)?.head;
        let clean = self.git.clean(folder);
        let at_head = self
            .git
            .head(folder)
            .is_ok_and(|at| head.as_ref() == Some(&at));
        Ok(folder.join(".git").exists() && clean && at_head)
    }
}

pub struct NoPush<'a> {
    pub(crate) git: &'a dyn Git,
    pub(crate) post: Post<'a>,
}

impl NoPush<'_> {
    pub fn run(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
        folder: &Path,
    ) -> Result<Staged, Failure> {
        let mut fixed = Vec::new();
        for row in ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "fixed_locally")
        {
            let place = keep::Keep::on(ctx.conn)
                .note_get(FIXED_AT, &format!("{key}/{}", row.item))?
                .unwrap_or_default();
            let head = PushedHead { key, git: self.git };
            let in_pushed_head = head.holds(ctx, Path::new(&place))?;
            let outside_repo = !in_pushed_head && Self::outside_repo(&place);
            fixed.push(FixedItemSnap {
                id: row.item,
                version: row.version,
                in_pushed_head,
                outside_repo,
            });
        }
        let mut written = Vec::new();
        for reply in keep::Replies::on(ctx.conn).written(key)? {
            let speaks_of_change = Self::speaks_of_change(ctx.conn, key, &reply.thread)?;
            let version = door::Kept::read(ctx.conn, Say::TABLE, &Say::reply_key(key, reply.id))?
                .map_or(0, |kept| kept.version);
            written.push(ReplyChangeSnap {
                id: reply.id,
                thread: reply.thread,
                version,
                speaks_of_change,
            });
        }
        let pr_key: PrKey = key.parse()?;
        let repo = pr_key
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo_with_login(&name, self.post.account()));
        let decision = NoPushRule::decide(&NoPushSnap {
            key: key.to_string(),
            job: job.to_string(),
            folder_display: folder.display().to_string(),
            edited: Edited(key).is_kept(ctx.conn),
            has_repo: repo.is_some(),
            fixed,
            written,
        })?;
        let repo = repo.ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let mut answer = None;
        for action in decision.actions {
            match action {
                NoPushAction::PostDue => {
                    self.post.due(ctx, &repo, key);
                }
                NoPushAction::DonePr { job } => {
                    answer = Some(PullRequest::done(ctx, key, "nothing_to_fix", &job)?);
                }
            }
        }
        Ok(Staged::new(
            answer.ok_or_else(|| refused(format!("{key}: nothing moved")))?,
            NO_PUSH,
        ))
    }

    pub(crate) fn speaks_of_change(conn: &Db, key: &str, thread: &str) -> Result<bool, Failure> {
        let word = keep::Keep::on(conn).note_get(items::SAID, &format!("{key}/{thread}"))?;
        Ok(NoPushRule::speaks_of_change(word.as_deref()))
    }

    fn outside_repo(place: &str) -> bool {
        let Ok(text) = std::fs::read_to_string(place) else {
            return false;
        };
        let paths = NoPushRule::outside_paths(&text);
        !paths.is_empty() && paths.iter().all(|path| Self::on_this_mac(path))
    }

    fn on_this_mac(path: &str) -> bool {
        let system = System::current();
        let parts = HostPath::parts(system, path);
        let unprefixed = parts.get(1..).unwrap_or_default().join("/");
        Self::is_here(path) || (!HostPath::is_whole(system, path) && Self::is_here(&unprefixed))
    }

    fn is_here(path: &str) -> bool {
        let absolute = if HostPath::is_whole(System::current(), path) {
            path.to_string()
        } else {
            format!("/{path}")
        };
        let target = Path::new(&absolute);
        if target.is_file() {
            return true;
        }
        let mut prefix = PathBuf::new();
        let mut normal = 0usize;
        for part in target.components() {
            if matches!(part, Component::Normal(_)) {
                normal += 1;
            }
            if normal <= 2 {
                prefix.push(part);
            }
        }
        normal > 2 && prefix.is_dir()
    }
}

#[cfg(test)]
#[path = "tests/nopush.rs"]
mod tests;
