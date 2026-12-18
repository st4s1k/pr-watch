use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_store::checkouts::Checkouts;
use prw_store::sessionreads::SessionReads;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;

use crate::arg::Arg;

const COMMITS: usize = 30;
const FOUND: usize = 200;

fn under(path: Option<&str>) -> Result<Option<String>, Failure> {
    let path = path.map(|path| Arg(path).path()).transpose()?;
    Ok(path.map(String::from))
}

pub(crate) struct CodeText<'a> {
    pub(crate) repo: &'a Repo,
    pub(crate) git: &'a dyn Git,
    pub(crate) checkouts: Checkouts<'a>,
    pub(crate) commit: Option<&'a str>,
    pub(crate) watched: bool,
    pub(crate) reads: SessionReads<'a>,
}

impl CodeText<'_> {
    pub(crate) fn range(&self, n: &str, old: &str, new: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let (old, new) = (Self::commit(old)?, Self::commit(new)?);
        let clone = self.range_clone(n, old, new)?;
        self.git
            .diff_range(&clone, old, new)
            .map_err(|why| usage(said(why)))
    }

    pub(crate) fn file(&self, n: &str, path: &str, at: Option<&str>) -> Result<String, Failure> {
        let (n, path) = (Arg(n).number()?, Arg(path).path()?);
        let (clone, rev) = self.pr_rev(n, at)?;
        self.git
            .show(&clone, &rev, path)
            .map_err(|why| usage(said(why)))
    }

    pub(crate) fn diff_at(&self, n: &str, at: &str, base: &str) -> Result<String, Failure> {
        let (n, base) = (Arg(n).number()?, Arg(base).path()?);
        let (clone, rev) = self.pr_rev(n, Some(at))?;
        self.checkouts
            .clone_read(self.repo, &[base])
            .map_err(usage)?;
        let base_sha = self
            .git
            .merge_base(&clone, &format!("origin/{base}"), &rev)
            .map_err(|why| usage(said(why)))?;
        self.git
            .diff_range(&clone, &base_sha.to_string(), &rev)
            .map_err(|why| usage(said(why)))
    }

    pub(crate) fn save(
        &self,
        n: &str,
        path: &str,
        file: &str,
        at: Option<&str>,
    ) -> Result<String, Failure> {
        let (n, path) = (Arg(n).number()?, Arg(path).path()?);
        let (clone, rev) = self.pr_rev(n, at)?;
        self.git
            .save(&clone, &rev, path, Path::new(file))
            .map_err(|why| usage(said(why)))?;
        Ok(format!("{}\n{file}: saved {path}\n", self.repo.gh_arg()))
    }

    pub(crate) fn log(&self, path: Option<&str>) -> Result<String, Failure> {
        let path = under(path)?;
        let (clone, rev) = self.main_clone()?;
        self.git
            .log(&clone, &rev, COMMITS, path)
            .map(|out| format!("{}\n{out}\n", self.repo.gh_arg()))
            .map_err(|why| usage(said(why)))
    }

    pub(crate) fn code(&self, pattern: &str, path: Option<&str>) -> Result<String, Failure> {
        let pattern = Arg(pattern).pattern()?;
        let path = under(path)?;
        let (clone, rev) = self.main_clone()?;
        let noted = path.clone().unwrap_or_else(|| ".".into());
        let found = self.grep(&clone, &rev, pattern, path)?;
        self.noted(&clone, &rev, &noted);
        Ok(found)
    }

    pub(crate) fn pr_grep(
        &self,
        n: &str,
        pattern: &str,
        at: Option<&str>,
    ) -> Result<String, Failure> {
        let (n, pattern) = (Arg(n).number()?, Arg(pattern).pattern()?);
        let (clone, rev) = self.pr_rev(n, at)?;
        self.grep(&clone, &rev, pattern, None)
    }

    pub(crate) fn show(&self, path: &str) -> Result<String, Failure> {
        let path = Arg(path).path()?;
        let (clone, rev) = self.main_clone()?;
        let shown = self
            .git
            .show(&clone, &rev, path)
            .map_err(|why| usage(said(why)))?;
        self.noted(&clone, &rev, path);
        Ok(shown)
    }

    fn pr_clone(&self, n: prw_types::PrNumber) -> Result<PathBuf, Failure> {
        self.checkouts.clone_fetch_pr(self.repo, n).map_err(usage)
    }

    fn holds(&self, clone: &Path, sha: &str) -> bool {
        sha.parse()
            .is_ok_and(|sha| self.git.has_commit(clone, &sha))
    }

    fn range_clone(
        &self,
        n: prw_types::PrNumber,
        old: &str,
        new: &str,
    ) -> Result<PathBuf, Failure> {
        let clone = self.checkouts.clone_dir(self.repo);
        if self.holds(&clone, old) && self.holds(&clone, new) {
            return Ok(clone);
        }
        self.pr_clone(n)
    }

    fn pr_rev(
        &self,
        n: prw_types::PrNumber,
        at: Option<&str>,
    ) -> Result<(PathBuf, String), Failure> {
        let at = at.map(Self::commit).transpose()?;
        let Some(at) = at else {
            let clone = self.checkouts.clone_read_pr(self.repo, n).map_err(usage)?;
            return Ok((clone, format!("refs/remotes/pr/{n}")));
        };
        let clone = self.checkouts.clone_dir(self.repo);
        if self.holds(&clone, at) {
            return Ok((clone, at.to_string()));
        }
        let clone = self.pr_clone(n)?;
        if at
            .parse()
            .is_ok_and(|sha| !self.git.has_commit(&clone, &sha))
        {
            self.git.fetch(&clone, &[at.to_string()]).map_err(|why| {
                usage(format!(
                    "the pass's head {at} is gone from GitHub: {}",
                    said(why)
                ))
            })?;
        }
        Ok((clone, at.to_string()))
    }

    fn commit(sha: &str) -> Result<&str, Failure> {
        if sha.is_empty() || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(usage(format!("{sha:?} is not a commit")));
        }
        Ok(sha)
    }

    fn main_clone(&self) -> Result<(PathBuf, String), Failure> {
        let (clone, branch) = if self.watched {
            let clone = self
                .checkouts
                .clone_read(self.repo, &["main"])
                .map_err(usage)?;
            (clone, "main".to_string())
        } else {
            self.checkouts
                .clone_read_default(self.repo)
                .map_err(usage)?
        };
        let Some(at) = self.commit else {
            return Ok((clone, format!("origin/{branch}")));
        };
        if !self.holds(&clone, at) {
            self.git.fetch(&clone, &[at.to_string()]).map_err(|why| {
                usage(format!(
                    "{at} is not in {}: {}",
                    self.repo.gh_arg(),
                    said(why)
                ))
            })?;
        }
        Ok((clone, at.to_string()))
    }

    fn noted(&self, clone: &Path, rev: &str, path: &str) {
        if self.watched {
            return;
        }
        if let Some(sha) = self.git.resolve(clone, rev) {
            self.reads
                .noted(&self.repo.gh_arg(), sha.as_str(), &[path.to_string()]);
        }
    }

    fn grep(
        &self,
        clone: &Path,
        rev: &str,
        pattern: &str,
        path: Option<String>,
    ) -> Result<String, Failure> {
        let out = self
            .git
            .grep(clone, rev, pattern, path)
            .map_err(|why| usage(said(why)))?;
        let prefix = format!("{rev}:");
        let lines: Vec<&str> = out.lines().collect();
        let mut shown: String = lines
            .iter()
            .take(FOUND)
            .fold(String::new(), |mut out, line| {
                let _ = writeln!(
                    out,
                    "{}",
                    line.strip_prefix(prefix.as_str()).unwrap_or(line)
                );
                out
            });
        if lines.len() > FOUND {
            let _ = writeln!(shown, "[cut at {FOUND} of {} matches]", lines.len());
        }
        if shown.is_empty() {
            shown.push_str("no match\n");
        }
        Ok(format!("{}\n{shown}", self.repo.gh_arg()))
    }
}

#[cfg(test)]
#[path = "tests/codetext.rs"]
mod tests;
