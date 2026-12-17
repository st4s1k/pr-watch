use prw_core::git::{said, Git};
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_store::checkouts;
use prw_store::keep;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use std::fmt::Write as _;

use crate::short::{Kind, CONFLICT};
use crate::shortpost::ShortPost;

const FILE: &str = "conflicts.md";
const FILES: &str = "conflict-files";
const BASE: &str = "conflict-base";
const CONTEXT: usize = 6;
const MAX_PRINT: usize = 400;
const MARKER: &str = "<!-- pr-watch:conflict-suggestions -->";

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

    fn hunks(text: &str) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let mut keep = std::collections::BTreeSet::new();
        for (at, line) in lines.iter().enumerate() {
            if line.starts_with("<<<<<<<") {
                let end = (at..lines.len())
                    .find(|n| lines[*n].starts_with(">>>>>>>"))
                    .unwrap_or(lines.len() - 1);
                keep.extend(at.saturating_sub(CONTEXT)..(end + CONTEXT + 1).min(lines.len()));
            }
        }
        let mut shown: Vec<String> = Vec::new();
        let mut last: Option<usize> = None;
        for at in keep {
            if last.is_some_and(|before| at != before + 1) {
                shown.push("...".into());
            }
            shown.push(format!("{:>5}  {}", at + 1, lines[at]));
            last = Some(at);
        }
        shown.join("\n")
    }

    fn cut(text: &str) -> String {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() <= MAX_PRINT {
            return text.trim_end().to_string();
        }
        format!(
            "{}\n... {} more lines",
            lines[..MAX_PRINT].join("\n"),
            lines.len() - MAX_PRINT
        )
    }

    fn or_none(text: String) -> String {
        if text.trim().is_empty() {
            "(none)".into()
        } else {
            text
        }
    }

    fn base(&self, repo: &Repo, picture: &Picture) -> Result<String, Failure> {
        if picture.main.is_empty() || picture.base == picture.main {
            return Ok(picture.base.clone());
        }
        let merged = self
            .branches
            .base_merged(repo, &picture.base)
            .map_err(|why| refused(format!("no answer about {}: {why}", picture.base)))?;
        Ok(if merged {
            picture.main.clone()
        } else {
            picture.base.clone()
        })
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
        let keep = keep::Keep::on(ctx.conn);
        keep.note_put(FILES, &key, &files.join("\n"))?;
        keep.note_put(BASE, &key, &onto)?;
        let file = Kind::file_of(self.state_dir, session, FILE);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).or_log("conflict folder");
        }
        let _ = std::fs::remove_file(&file);
        let short_sha = |sha: &str| sha[..sha.len().min(12)].to_string();
        let resolved = git.resolve(&clone, &main);
        let mut out = format!(
        "PR {number} of {}: head {}, {onto} {}, the PR's base on {onto} {}.\nIn conflict: {}.\nWrite the suggestions to: {}\n\n",
        repo.repo,
        short_sha(head),
        short_sha(resolved.as_ref().map_or("", prw_types::CommitSha::as_str)),
        short_sha(base.as_str()),
        files.join(", "),
        file.display()
    );
        for name in &files {
            let theirs = git
                .path_diff(&clone, base.as_str(), head, name)
                .map_err(|why| refused(said(why)))?;
            let ours = git
                .path_diff(&clone, base.as_str(), &main, name)
                .map_err(|why| refused(said(why)))?;
            let merged = git.show(&clone, &tree, name).unwrap_or_default();
            let hunk = Self::hunks(&merged);
            let _ = writeln!(out, "=== {name}\n--- the PR's change (git diff {}..{})\n{}\n--- {onto}'s change since the PR's base (git diff {}..{onto})\n{}\n--- the merge's conflict hunks (line numbers of the merged file)\n{}\n",
            base.short(),
            head_sha.short(),
            Self::or_none(Self::cut(&theirs)),
            base.short(),
            Self::or_none(Self::cut(&ours)),
            if hunk.is_empty() {
                "(the file itself conflicts: deleted on one side, or added on both)".to_string()
            } else {
                Self::cut(&hunk)
            });
        }
        Ok(out)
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
        if none {
            return Ok("conflict pass ended; nothing posted\n".into());
        }
        let Some(files) = keep::Keep::on(ctx.conn).note_get(FILES, &key)? else {
            if ctx.picture(&key)?.main_diff.conflicts {
                return Err(refused(
                    "no conflicting files recorded: run conflict-start first, or pass --none",
                ));
            }
            return Ok("no conflict with main any more: nothing posted\n".into());
        };
        let file = Kind::file_of(post.state_dir, session, FILE);
        let text = std::fs::read_to_string(&file)
            .map_err(|_| refused(format!("no file {}: write it first", file.display())))?;
        let text = text.trim();
        if text.is_empty() {
            return Err(refused("the suggestions file is empty"));
        }
        let named: Vec<String> = text
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .map(|name| name.trim().trim_matches('`').to_string())
            .collect();
        let missing: Vec<&str> = files
            .lines()
            .filter(|name| !named.iter().any(|n| n == name))
            .collect();
        if !missing.is_empty() {
            return Err(refused(format!(
                "no \"## <path>\" section for {}",
                missing.join(", ")
            )));
        }
        let onto = keep::Keep::on(ctx.conn)
            .note_get(BASE, &key)?
            .unwrap_or_else(|| "main".into());
        let body = format!(
        "{MARKER}\n**Conflicts with {onto}**: suggestions to resolve them; the author decides.\n\n{text}"
    );
        let said = post.replace(Self::kind(), ctx, repo, pr, &body)?;
        let keep = keep::Keep::on(ctx.conn);
        keep.note_del(FILES, &key)?;
        keep.note_del(BASE, &key)?;
        Ok(said)
    }
}

#[cfg(test)]
#[path = "tests/conflictpass.rs"]
mod tests;
