//! An update of the app: the release's archive (a zip of the app) and its `.sha256` are downloaded with gh, the SHA-256
//! checked, the archive unpacked beside the app, its signature verified (macOS: `codesign --verify --deep --strict`,
//! by the same team when this app has a Developer ID) and its version compared, and then the new app swapped in for
//! this one between two checks. A step that fails changes nothing.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use prw_core::clock;
use prw_core::github::Github;
use prw_core::here::{self, Here};
use prw_core::statedir::StateDir;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::between::Between;
use crate::releases::Release;
use crate::saved::Saved;

/// Why an app update stopped, and at which step: `download`, `check`, `copy` or `swap`.
pub struct Refusal {
    pub step: &'static str,
    pub why: String,
}

impl Refusal {
    fn new(step: &'static str, why: impl Into<String>) -> Refusal {
        Refusal {
            step,
            why: why.into(),
        }
    }

    /// What to do about an app update that failed at this step (the Errors panel's fix hint).
    pub fn hint(&self) -> &'static str {
        match self.step {
            "download" => "Nothing was changed. Check the network and the gh login, then press Update again; an automatic update tries again in 30 min.",
            "check" => "Nothing was changed. The release's build may still be replacing its files: press Update again later; an automatic update tries again in 30 min. If it stays, say so on the release page.",
            "copy" => "Nothing was changed. Check the free disk space and that you can change the folder of the app, then press Update again.",
            _ => "Nothing was changed: this app is as it was. Check that you can change the app's folder, then press Update again.",
        }
    }
}

/// Folders removed when the update ends, whatever way it ends.
struct Sweep(Vec<PathBuf>);

impl Drop for Sweep {
    fn drop(&mut self) {
        self.0.iter().for_each(|folder| {
            let _ = fs::remove_dir_all(folder);
        });
    }
}

/// The folder an update works in, in the state folder: `.update-<time>`.
const WORK: &str = ".update-";

/// The swap of the app for one update: where the releases are, and the state folder the update works in.
pub struct AppSwap<'a> {
    state_dir: &'a StateDir,
    here: &'a Here,
    host: String,
    repo: String,
}

impl<'a> AppSwap<'a> {
    pub(crate) fn new(state_dir: &'a StateDir, here: &'a Here) -> AppSwap<'a> {
        let (host, repo) = here.upstream(None).unwrap_or_default();
        AppSwap {
            state_dir,
            here,
            host,
            repo,
        }
    }

    /// True when this copy is the desktop app: after an update `prw serve` ends and starts again from the new app.
    pub fn swapped_app() -> bool {
        Here::find().is_ok_and(|here| here.app.is_some())
    }

    /// Removes every `.update-*` folder of the state folder: the download an update that stopped half way left. Only
    /// called under the update lock, so none is in use.
    pub(crate) fn sweep(state_dir: &StateDir) {
        for left in fs::read_dir(state_dir).into_iter().flatten().flatten() {
            if left.file_name().to_string_lossy().starts_with(WORK) {
                let _ = fs::remove_dir_all(left.path());
            }
        }
    }

    fn download(
        &self,
        github: &Github,
        tag: &str,
        name: &str,
        folder: &Path,
    ) -> Result<PathBuf, Refusal> {
        github
            .download(&self.host, &self.repo, tag, name, folder)
            .map_err(|why| Refusal::new("download", format!("could not download {name}: {why}")))?;
        let file = folder.join(name);
        file.is_file()
            .then_some(file)
            .ok_or_else(|| Refusal::new("download", format!("could not download {name}")))
    }

    fn digest(file: &Path) -> Result<String, Refusal> {
        let bytes = fs::read(file)
            .map_err(|why| Refusal::new("check", format!("the download cannot be read: {why}")))?;
        Ok(Self::sha256_hex(bytes))
    }

    /// The SHA-256 of `bytes`, as lowercase hex.
    pub(crate) fn sha256_hex(bytes: impl AsRef<[u8]>) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The Developer ID team that signed an app, or None (signed ad hoc, or not at all).
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn team_of(app: &Path) -> Option<String> {
        let shown = Command::new("codesign").arg("-dv").arg(app).output().ok()?;
        String::from_utf8_lossy(&shown.stderr)
            .lines()
            .find_map(|line| line.strip_prefix("TeamIdentifier=").map(str::to_string))
            .filter(|team| team != "not set")
    }

    /// Why the unpacked app may not replace this one, or None: its signature must be whole, by this app's team when it
    /// has a Developer ID (macOS), and it must be the release it says.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn problem(app: &Path, fresh: &Path, release: &str, inside: &Path) -> Option<String> {
        if cfg!(target_os = "macos") {
            match Command::new("codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(fresh)
                .output()
            {
                Ok(out) if out.status.success() => {}
                Ok(out) => {
                    let said = String::from_utf8_lossy(&out.stderr);
                    return Some(format!(
                        "its signature does not verify ({})",
                        said.lines().next().unwrap_or("no reason")
                    ));
                }
                Err(why) => return Some(format!("codesign cannot run: {why}")),
            }
            if let Some(mine) = Self::team_of(app) {
                if Self::team_of(fresh).as_deref() != Some(mine.as_str()) {
                    return Some(format!("it is not signed by this app's team ({mine})"));
                }
            }
        }
        let inner = fs::read_to_string(fresh.join(inside).join("VERSION")).unwrap_or_default();
        (inner.trim() != release).then(|| {
            format!(
                "it is {}, not {release}",
                if inner.trim().is_empty() {
                    "no release"
                } else {
                    inner.trim()
                }
            )
        })
    }

    /// The new app of `release` in place of this one. Err: nothing was changed. Ok: the old app's folder, to remove once
    /// what comes after the swap is done.
    pub(crate) fn install(&self, release: &Release) -> Result<PathBuf, Refusal> {
        let (state_dir, here) = (self.state_dir, self.here);
        let app = here
            .app
            .as_deref()
            .ok_or_else(|| Refusal::new("swap", "this copy is no app"))?;
        let inside = here
            .dir
            .strip_prefix(app)
            .map_err(|_| Refusal::new("swap", "this copy is not inside its app"))?;
        let work = state_dir.join(format!("{WORK}{}", clock::now()));
        let unpack = here::beside(app, "unpack");
        let _sweep = Sweep(vec![work.clone(), unpack.clone()]);
        fs::create_dir_all(&work).map_err(|why| {
            Refusal::new("copy", format!("{} is not made: {why}", work.display()))
        })?;
        let github = Github::find().map_err(|why| Refusal::new("download", why.to_string()))?;
        let archive = self.download(&github, &release.version, &release.archive, &work)?;
        let sha = self.download(&github, &release.version, &release.sha, &work)?;
        let wanted = fs::read_to_string(sha)
            .unwrap_or_default()
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        if Self::digest(&archive)? != wanted {
            return Err(Refusal::new(
                "check",
                format!(
                    "the archive of {} does not match its SHA-256; nothing was changed",
                    release.version
                ),
            ));
        }
        let _ = fs::remove_dir_all(&unpack);
        let unpacked = |why: &dyn std::fmt::Display| {
            Refusal::new(
                "copy",
                format!(
                    "the archive of {} will not unpack ({why}); nothing was changed",
                    release.version
                ),
            )
        };
        let file = fs::File::open(&archive).map_err(|why| unpacked(&why))?;
        zip::ZipArchive::new(file)
            .and_then(|mut zip| zip.extract(&unpack))
            .map_err(|why| unpacked(&why))?;
        let fresh = fs::read_dir(&unpack)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "app"))
            .ok_or_else(|| {
                Refusal::new(
                    "check",
                    format!("the archive of {} holds no app", release.version),
                )
            })?;
        if let Some(why) = Self::problem(app, &fresh, &release.version, inside) {
            return Err(Refusal::new(
                "check",
                format!(
                    "the app in the archive of {}: {why}; nothing was changed",
                    release.version
                ),
            ));
        }
        if !(Between { state_dir }).wait() {
            return Err(Refusal::new(
                "swap",
                "a PR check still ran after 5 min; nothing was changed",
            ));
        }
        Saved(state_dir).remember(
            json!({"installing": {"version": release.version, "app": true, "at": clock::stamp(clock::now())}}),
        );
        let old = here::beside(app, "old.app");
        let _ = fs::remove_dir_all(&old);
        fs::rename(app, &old).map_err(|why| {
            Refusal::new("swap", format!("{} is not changed: {why}", app.display()))
        })?;
        if let Err(why) = fs::rename(&fresh, app) {
            let _ = fs::rename(&old, app);
            return Err(Refusal::new(
                "swap",
                format!("{} is not changed: {why}", app.display()),
            ));
        }
        Ok(old)
    }
}
