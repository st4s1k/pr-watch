//! The conflict pass's two words (`bin/rebase/conflictsteps.py` is the reference): `prw review conflict-start` prints,
//! per conflicting file, the PR's change, main's change since the PR's base and the merge's conflict hunks, read in
//! prw's own clone; `prw review conflict-end` posts the session's suggestions file as ONE comment on the PR, the earlier
//! one deleted. Your own PRs get no pass: the conflict session solves theirs.

use prw_core::checkouts;
use prw_core::git::{said, Git};
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::short::Kind;

const FILE: &str = "conflicts.md";
/// The files in conflict at `conflict-start` (key: the PR), one a line: `conflict-end` wants a section for each.
const FILES: &str = "conflict-files";
/// Lines kept around each conflict hunk, and the most lines of a diff printed.
const CONTEXT: usize = 6;
const MAX_PRINT: usize = 400;
const MARKER: &str = "<!-- pr-watch:conflict-suggestions -->";

/// The conflict pass's two words and the comment they post.
pub struct ConflictPass;

impl ConflictPass {
    fn kind() -> &'static Kind {
        Kind::find("conflict").expect("the conflict kind")
    }

    /// The conflict hunks of a merged file (its `<<<<<<<` to `>>>>>>>` blocks) with `CONTEXT` lines around each.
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

    pub fn start(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let number = pr.number();
        Self::kind().running(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let stop = format!(
        "PR {number} has no conflict with main now: stop with `prw review conflict-end {} {number} --none`.\n",
        repo.name
    );
        if !picture.conflicts {
            return Ok(stop);
        }
        let git = Git::find().map_err(refused)?;
        let clone = checkouts::Checkouts::new(state_dir)
            .clone_fetch(&git, repo, &[&picture.base, &picture.branch])
            .map_err(refused)?;
        let main = format!("refs/remotes/origin/{}", picture.base);
        let head = picture.head.as_str();
        let git_text = |args: &[&str]| git.read(&clone, args, &[]).map(|(_, out)| out);
        let base = git
            .run(&clone, &["merge-base", &main, head])
            .map_err(|why| refused(said(why)))?;
        let (_, merged) = git
            .read(
                &clone,
                &[
                    "merge-tree",
                    "--write-tree",
                    "--name-only",
                    "--no-messages",
                    &main,
                    head,
                ],
                &[1],
            )
            .map_err(|why| refused(said(why)))?;
        let mut parts = merged.lines();
        let tree = parts.next().unwrap_or_default().to_string();
        let files: Vec<String> = parts
            .take_while(|line| !line.is_empty())
            .map(String::from)
            .collect();
        if files.is_empty() {
            return Ok(stop);
        }
        keep::Keep::on(ctx.conn).note_put(FILES, &key, &files.join("\n"))?;
        let file = Kind::file_of(state_dir, session, FILE);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::remove_file(&file);
        let short_sha = |sha: &str| sha[..sha.len().min(12)].to_string();
        let mut out = format!(
        "PR {number} of {}: head {}, main {}, the PR's base on main {}.\nIn conflict: {}.\nWrite the suggestions to: {}\n\n",
        repo.repo,
        short_sha(head),
        short_sha(&git.run(&clone, &["rev-parse", &main]).unwrap_or_default()),
        short_sha(&base),
        files.join(", "),
        file.display()
    );
        for name in &files {
            let theirs = git_text(&["diff", "--no-color", &format!("{base}..{head}"), "--", name])
                .map_err(|why| refused(said(why)))?;
            let ours = git_text(&["diff", "--no-color", &format!("{base}..{main}"), "--", name])
                .map_err(|why| refused(said(why)))?;
            let merged = git_text(&["show", &format!("{tree}:{name}")]).unwrap_or_default();
            let hunk = Self::hunks(&merged);
            out.push_str(&format!(
            "=== {name}\n--- the PR's change (git diff {}..{})\n{}\n--- main's change since the PR's base (git diff {}..{})\n{}\n--- the merge's conflict hunks (line numbers of the merged file)\n{}\n\n",
            &base[..base.len().min(7)],
            &head[..head.len().min(7)],
            Self::or_none(Self::cut(&theirs)),
            &base[..base.len().min(7)],
            main.rsplit('/').next().unwrap_or("main"),
            Self::or_none(Self::cut(&ours)),
            if hunk.is_empty() {
                "(the file itself conflicts: deleted on one side, or added on both)".to_string()
            } else {
                Self::cut(&hunk)
            },
        ));
        }
        Ok(out)
    }

    /// Posts the session's file (or nothing, with `--none`) and ends the pass at once.
    pub fn end(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        none: bool,
    ) -> Result<String, Failure> {
        let said = Self::post(ctx, state_dir, repo, pr, session, none)?;
        Kind::finish(ctx, state_dir, &pr.to_string(), session)?;
        Ok(said)
    }

    fn post(
        ctx: &mut Ctx,
        state_dir: &StateDir,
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
            return Ok("no conflict with main any more: nothing posted\n".into());
        };
        let file = Kind::file_of(state_dir, session, FILE);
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
        let body = format!(
        "{MARKER}\n**Conflicts with main**: suggestions to resolve them; the author decides.\n\n{text}"
    );
        let said = Self::kind().replace(ctx, state_dir, repo, pr, &body)?;
        keep::Keep::on(ctx.conn).note_del(FILES, &key)?;
        Ok(said)
    }
}
