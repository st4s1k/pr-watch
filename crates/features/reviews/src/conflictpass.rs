use prw_core::git::{said, Git};
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::readat::ReadAt;
use prw_store::checkouts;
use prw_store::decision::Change;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::rules::conflictpass::{
    ConflictFileDiff, ConflictPassRule, ConflictStartSnap, CONFLICT_BASE, CONFLICT_FILES,
};
use crate::short::{Kind, CONFLICT};
use crate::shortpost::ShortPost;

const FILE: &str = "conflicts.md";

pub struct ConflictPass<'a> {
    state_dir: &'a StateDir,
    git: &'a dyn Git,
    branches: &'a dyn GitHost,
}

impl<'a> ConflictPass<'a> {
    pub fn of(state_dir: &'a StateDir, git: &'a dyn Git, branches: &'a dyn GitHost) -> Self {
        Self {
            state_dir,
            git,
            branches,
        }
    }

    fn kind() -> &'static Kind {
        &CONFLICT
    }

    fn base(&self, repo: &Repo, picture: &Picture) -> Result<String, Failure> {
        let base_merged = if picture.main.is_empty() || picture.base == picture.main {
            None
        } else {
            Some(
                self.branches
                    .base_merged(repo, &picture.base)
                    .map_err(|why| refused(format!("no answer about {}: {why}", picture.base)))?,
            )
        };
        Ok(ConflictPassRule::choose_base(
            &picture.base,
            &picture.main,
            base_merged,
        ))
    }

    fn head(
        &self,
        clone: &std::path::Path,
        picture: &Picture,
    ) -> Result<prw_types::CommitSha, Failure> {
        if let Some(sha) = picture
            .head
            .as_ref()
            .filter(|sha| self.git.has_commit(clone, sha))
        {
            return Ok(sha.clone());
        }
        let remote = format!("refs/remotes/origin/{}", picture.branch);
        self.git
            .resolve(clone, &remote)
            .ok_or_else(|| refused(format!("cannot resolve {remote}")))
    }

    pub fn start(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let number = pr.number();
        Self::kind().running(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let stop = format!(
            "PR {number} has no conflict with main now: stop with `pr-watch review conflict-end {} {number} --none`.\n",
            repo.name
        );
        if !picture.main_diff.conflicts {
            return Ok(stop);
        }
        let git = self.git;
        let onto = self.base(repo, &picture)?;
        let clone = checkouts::Checkouts::new(self.state_dir, git, self.branches)
            .clone_fetch(repo, &[&onto, &picture.branch])
            .map_err(refused)?;
        let main = format!("refs/remotes/origin/{onto}");
        let head_sha = self.head(&clone, &picture)?;
        let head = head_sha.as_str();
        let base = git
            .merge_base(&clone, &main, head)
            .map_err(|why| refused(said(why)))?;
        let (tree, files) = git
            .merge_tree(&clone, &main, head)
            .map_err(|why| refused(said(why)))?;
        if files.is_empty() {
            return Ok(stop);
        }
        let Some(read) = ReadAt::of(Some(head_sha.clone()), 0, files.clone()) else {
            return Ok(stop);
        };
        let decision = ConflictPassRule::decide_start_notes(&read, &key, &onto);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let file = Kind::file_of(self.state_dir, session, FILE);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).or_log("conflict folder");
        }
        if let Err(why) = std::fs::remove_file(&file) {
            if why.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(file = %file.display(), %why, "could not remove stale conflict file");
            }
        }
        let diffs = Self::collect_diffs(git, &clone, &tree, base.as_str(), head, &main, &files)?;
        let resolved = git.resolve(&clone, &main);
        Ok(ConflictPassRule::format_start_output(&ConflictStartSnap {
            number,
            repo_slug: repo.repo.to_string(),
            head_sha: head.to_string(),
            onto,
            onto_sha: resolved.map_or_else(String::new, |sha| sha.to_string()),
            base_sha: base.to_string(),
            head_short: head_sha.short().to_string(),
            base_short: base.short().to_string(),
            file_path: file.display().to_string(),
            files: diffs,
        }))
    }

    fn collect_diffs(
        git: &dyn Git,
        clone: &std::path::Path,
        tree: &str,
        base: &str,
        head: &str,
        main: &str,
        files: &[String],
    ) -> Result<Vec<ConflictFileDiff>, Failure> {
        let mut diffs = Vec::with_capacity(files.len());
        for name in files {
            let theirs = git
                .path_diff(clone, base, head, name)
                .map_err(|why| refused(said(why)))?;
            let ours = git
                .path_diff(clone, base, main, name)
                .map_err(|why| refused(said(why)))?;
            let merged = git.show(clone, tree, name).unwrap_or_default();
            diffs.push(ConflictFileDiff {
                name: name.clone(),
                theirs,
                ours,
                merged,
            });
        }
        Ok(diffs)
    }

    pub fn end(
        ctx: &mut Ctx,
        post: &ShortPost,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        none: bool,
    ) -> Result<String, Failure> {
        let said = Self::post(ctx, post, repo, pr, session, none)?;
        post.finish(ctx, &pr.to_string(), session)?;
        Ok(said)
    }

    fn post(
        ctx: &mut Ctx,
        post: &ShortPost,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        none: bool,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        Self::kind().running(ctx, &key)?;
        let files = keep::Keep::on(ctx.conn).note_get(CONFLICT_FILES, &key)?;
        let conflicts = if files.is_none() && !none {
            ctx.picture(&key)?.main_diff.conflicts
        } else {
            false
        };
        let onto = keep::Keep::on(ctx.conn).note_get(CONFLICT_BASE, &key)?;
        let file = Kind::file_of(post.state_dir, session, FILE);
        let text = if !none && files.is_some() {
            Some(
                std::fs::read_to_string(&file)
                    .map_err(|_| format!("no file {}: write it first", file.display())),
            )
        } else {
            None
        };
        let text_ref = match &text {
            Some(Ok(raw)) => Ok(raw.as_str()),
            Some(Err(why)) => Err(why.clone()),
            None => Err(String::new()),
        };
        let body = match ConflictPassRule::decide_end_body(
            none,
            files.as_deref(),
            conflicts,
            text_ref,
            onto.as_deref(),
        )? {
            Ok(body) => body,
            Err(early) => return Ok(early),
        };
        let said = post.replace(Self::kind(), ctx, repo, pr, &body)?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(
            ctx.conn,
            &[
                Change::Clear {
                    kind: CONFLICT_FILES,
                    key: key.clone(),
                },
                Change::Clear {
                    kind: CONFLICT_BASE,
                    key,
                },
            ],
        )
        .map_err(ShellError::into_failure)?;
        Ok(said)
    }
}

#[cfg(test)]
#[path = "tests/conflictpass.rs"]
mod tests;
