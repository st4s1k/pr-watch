//! What this copy of PR Watch is: the desktop app (its release folder holds `VERSION` and `UPSTREAM`, written when the
//! app was built, and it sits in a `*.app`) or a git checkout. `PRW_RELEASE_DIR` names the folder first (tests), else the
//! first folder above prw that holds one of them.
use std::fs;
use std::path::{Path, PathBuf};

use crate::git::{self, Git};

pub struct Here {
    /// The release folder: the app's `Contents/Resources/pr-watch`, or the checkout.
    pub dir: PathBuf,
    /// The `*.app` it sits in; None for a checkout.
    pub app: Option<PathBuf>,
}

impl Here {
    pub fn find() -> Result<Here, String> {
        let start = match std::env::var_os("PRW_RELEASE_DIR").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => std::env::current_exe()
                .map_err(|why| format!("prw's own place is not known: {why}"))?,
        };
        Here::find_from(&start)
    }

    /// `start` itself is followed to the real file first: prw reached through a link (`~/.local/bin/prw`) is the
    /// app's own.
    fn find_from(start: &Path) -> Result<Here, String> {
        let start = fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
        for dir in start.ancestors() {
            if dir.join("VERSION").is_file() {
                let app = dir
                    .ancestors()
                    .find(|up| up.extension().is_some_and(|ext| ext == "app"))
                    .ok_or(
                        "this copy has a VERSION file but is in no .app: it cannot swap itself",
                    )?;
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
        Err("this copy is neither the app nor a git checkout: it does not update itself".into())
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
        .filter(|tag| crate::version::is_release(tag))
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
    pub fn track(&self, git: &Git, wanted: &str) -> Result<(String, String, String), String> {
        let run = |args: &[&str]| git.run(&self.dir, args).map_err(said);
        let remotes = run(&["remote"])?;
        let wanted = if wanted.is_empty() {
            run(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).map_err(|_| {
                "the current branch has no upstream; set update_branch (e.g. main)".to_string()
            })?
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

    pub fn changelog(&self) -> String {
        fs::read_to_string(self.dir.join("CHANGELOG.md")).unwrap_or_default()
    }

    pub fn git(&self) -> Result<Git, String> {
        Git::find()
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
mod tests {
    use super::*;

    #[test]
    fn a_link_to_the_apps_prw_is_found_as_the_app() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("here-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let inside = root.join("PR Watch.app/Contents/Resources/pr-watch");
        fs::create_dir_all(inside.join("bin")).unwrap();
        fs::write(inside.join("VERSION"), "v1.0.0\n").unwrap();
        fs::write(inside.join("bin/prw"), "").unwrap();
        fs::create_dir_all(root.join("local")).unwrap();
        let link = root.join("local/prw");
        std::os::unix::fs::symlink(inside.join("bin/prw"), &link).unwrap();
        let here = Here::find_from(&link).unwrap();
        let app = here.app.unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(app.ends_with("PR Watch.app"), "{app:?}");
    }
}
