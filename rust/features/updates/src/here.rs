//! What this copy of PR Watch is: the desktop app (its release folder holds `VERSION` and `UPSTREAM`, written when the
//! app was built, and it sits in a `*.app`) or a git checkout. `PRW_RELEASE_DIR` names the folder first (tests), else the
//! first folder above prw that holds one of them.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::git::{self, Git};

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
