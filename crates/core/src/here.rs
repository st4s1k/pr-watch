//! What this copy of PR Watch is: the desktop app (its release folder holds `VERSION` and `UPSTREAM`, written when the
//! app was built, and it sits in a `*.app`) or a git checkout. `PRW_RELEASE_DIR` names the folder first (tests), else the
//! first folder above prw that holds one of them.
use std::fs;
use std::path::{Path, PathBuf};

use crate::changelog::Changelog;
use crate::git::{self, Git};
use crate::{GitError, HereError};

pub struct Here {
    /// The release folder: the app's `Contents/Resources/pr-watch`, or the checkout.
    pub dir: PathBuf,
    /// The `*.app` it sits in; None for a checkout.
    pub app: Option<PathBuf>,
}

impl Here {
    pub fn find() -> Result<Here, HereError> {
        let start = match std::env::var_os("PRW_RELEASE_DIR").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => std::env::current_exe().map_err(HereError::NoOwnPlace)?,
        };
        Here::find_from(&start)
    }

    /// `start` itself is followed to the real file first: prw reached through a link (`~/.local/bin/prw`) is the
    /// app's own.
    fn find_from(start: &Path) -> Result<Here, HereError> {
        let start = fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
        for dir in start.ancestors() {
            // the app's own program, `Contents/MacOS/PR Watch`: its release folder is beside it, in `Contents/Resources`
            let inside = dir.join("Resources/pr-watch");
            let dir = if inside.join("VERSION").is_file() {
                inside.as_path()
            } else {
                dir
            };
            if dir.join("VERSION").is_file() {
                let app = dir
                    .ancestors()
                    .find(|up| up.extension().is_some_and(|ext| ext == "app"))
                    .ok_or(HereError::NoApp)?;
                return Ok(Here {
                    dir: dir.into(),
                    app: Some(app.into()),
                });
            }
            if dir.join(".git").exists() {
                return Ok(Here {
                    dir: dir.into(),
                    app: None,
                });
            }
        }
        Err(HereError::NotHere)
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name))
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    /// The release this copy is: the app's `VERSION`, or the newest release tag of a checkout; "unknown" when neither.
    /// `PRW_VERSION` fixes it for tests, as `PRW_NOW` fixes the time.
    pub fn running_version() -> String {
        if let Some(fixed) = std::env::var("PRW_VERSION").ok().filter(|v| !v.is_empty()) {
            return fixed;
        }
        Here::find()
            .map(|here| here.version(here.git().ok().as_ref()))
            .unwrap_or_else(|_| "unknown".into())
    }

    /// The app's version (`VERSION`), or the newest release tag a checkout has reached.
    pub fn version(&self, git: Option<&Git>) -> String {
        if self.app.is_some() {
            return Some(self.file("VERSION"))
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "unknown".into());
        }
        git.and_then(|git| {
            git.run(
                &self.dir,
                &["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"],
            )
            .ok()
        })
        .filter(|tag| crate::version::Version::is_release(tag))
        .unwrap_or_else(|| "unknown".into())
    }

    /// (host, "owner/repo") of the releases: the app's `UPSTREAM`, or the checkout's remote when it is on GitHub.
    pub fn upstream(&self, git: Option<&Git>) -> Option<(String, String)> {
        if self.app.is_some() {
            let (host, repo) = self
                .file("UPSTREAM")
                .split_once('/')
                .map(|(h, r)| (h.to_string(), r.to_string()))?;
            return (!host.is_empty() && repo.matches('/').count() == 1).then_some((host, repo));
        }
        let url = git?.run(&self.dir, &["remote", "get-url", "origin"]).ok()?;
        place(&url)
    }

    /// (remote, branch, ref) a checkout updates from, e.g. ("origin", "main", "origin/main"): `wanted` is the setting
    /// `update_branch` (`main` or `origin/main`); empty, the branch this copy tracks.
    pub fn track(&self, git: &Git, wanted: &str) -> Result<(String, String, String), HereError> {
        let run = |args: &[&str]| {
            git.run(&self.dir, args)
                .map_err(|failed| HereError::from(GitError::Git(said(failed))))
        };
        let remotes = run(&["remote"])?;
        let wanted = if wanted.is_empty() {
            run(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
                .map_err(|_| HereError::NoUpstream)?
        } else {
            wanted.to_string()
        };
        if let Some((head, rest)) = wanted.split_once('/') {
            if !rest.is_empty() && remotes.split_whitespace().any(|remote| remote == head) {
                return Ok((head.into(), rest.into(), wanted.clone()));
            }
        }
        let current = run(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
        let remote = run(&["config", &format!("branch.{current}.remote")])
            .ok()
            .filter(|remote| !remote.is_empty())
            .unwrap_or_else(|| "origin".into());
        Ok((remote.clone(), wanted.clone(), format!("{remote}/{wanted}")))
    }

    /// The changelog as one text: CHANGELOG.md's Unreleased section, then each file of `changelog/`, newest first (a copy
    /// from before the split holds it all in CHANGELOG.md).
    pub fn changelog(&self) -> String {
        let index = fs::read_to_string(self.dir.join("CHANGELOG.md")).unwrap_or_default();
        Changelog(&index).text(None, |name| {
            fs::read_to_string(self.dir.join("changelog").join(format!("{name}.md"))).ok()
        })
    }

    pub fn git(&self) -> Result<Git, HereError> {
        Ok(Git::find()?)
    }
}

/// (host, "owner/repo") of a git remote's address: `git@host:owner/repo.git`, `https://host/owner/repo` or
/// `ssh://git@host[:port]/owner/repo.git`; None for a folder on this computer.
pub fn place(url: &str) -> Option<(String, String)> {
    let (authority, path) = match url.split_once("://") {
        Some((_, after)) => after.split_once('/')?,
        None => url
            .split_once(':')
            .filter(|(_, path)| !path.starts_with('/'))?,
    };
    let host = authority.rsplit('@').next()?.split(':').next()?;
    let repo = path.trim_matches('/').trim_end_matches(".git");
    (!host.is_empty() && repo.matches('/').count() == 1)
        .then(|| (host.to_string(), repo.to_string()))
}

/// What a failed git call says.
pub fn said(failed: git::Failed) -> String {
    git::said(failed)
}

/// The folder `fresh` sits in is the one next to the app: a rename stays on one disk.
pub fn beside(app: &Path, tail: &str) -> PathBuf {
    let name = app
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    app.with_file_name(format!(".{name}.{tail}"))
}

#[cfg(test)]
#[path = "tests/here.rs"]
mod tests;
