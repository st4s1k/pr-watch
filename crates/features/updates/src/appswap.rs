use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::here::{self, Here};
use prw_core::programs::{Programs, SignatureFault};
use prw_core::releasefeed::ReleaseFeed;
use prw_types::clock;
use prw_types::reposlug::RepoSlug;
use prw_types::statedir::StateDir;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::between::Between;
use crate::releases::Release;
use crate::saved::Saved;
use crate::swapops::{Exchange, SwapOps, WinSwap, OLD_PREFIX};
use crate::system::{System, UpdateSystem};

pub struct Refusal {
    pub step: &'static str,
    pub why: String,
    pub retry: bool,
}

impl Refusal {
    pub(crate) fn new(step: &'static str, why: impl Into<String>) -> Refusal {
        Refusal {
            step,
            why: why.into(),
            retry: true,
        }
    }

    pub(crate) fn permanent(step: &'static str, why: impl Into<String>) -> Refusal {
        Refusal {
            step,
            why: why.into(),
            retry: false,
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.step {
            "download" => "Nothing was changed. Check the network and your GitHub token, then press Update again; an automatic update tries again in 30 min.",
            "check" => "Nothing was changed. The release's build may still be replacing its files: press Update again later; an automatic update tries again in 30 min. If it stays, say so on the release page.",
            "copy" => "Nothing was changed. Check the free disk space and that you can change the folder of the app, then press Update again.",
            "writable" => "Nothing was changed. Move the app to a folder you can write in, or download the new release from the release page.",
            "foreign" => "Nothing was changed. Move your own files out of the app's folder, or download the new release from the release page.",
            _ => "Nothing was changed: this app is as it was. Check that you can change the app's folder, then press Update again.",
        }
    }
}

struct Sweep(Vec<PathBuf>);

impl Drop for Sweep {
    fn drop(&mut self) {
        self.0.iter().for_each(|folder| {
            let _ = fs::remove_dir_all(folder);
        });
    }
}

const WORK: &str = ".update-";
const MAC_CONTENTS: &str = "Contents";

pub fn download_verified(
    feed: &dyn ReleaseFeed,
    host: &str,
    repo: &str,
    tag: &str,
    asset: &str,
    sha: &str,
    folder: &Path,
) -> Result<PathBuf, Refusal> {
    let download = |name: &str| -> Result<PathBuf, Refusal> {
        let slug: RepoSlug = repo
            .parse()
            .map_err(|why| Refusal::new("download", format!("could not download {name}: {why}")))?;
        feed.download(host, &slug, tag, name, folder)
            .map_err(|why| Refusal::new("download", format!("could not download {name}: {why}")))?;
        let file = folder.join(name);
        file.is_file()
            .then_some(file)
            .ok_or_else(|| Refusal::new("download", format!("could not download {name}")))
    };
    let archive = download(asset)?;
    let sha_file = download(sha)?;
    let wanted = fs::read_to_string(sha_file)
        .unwrap_or_default()
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    if AppSwap::digest(&archive)? != wanted {
        return Err(Refusal::new(
            "check",
            format!("the archive of {tag} does not match its SHA-256; nothing was changed"),
        ));
    }
    Ok(archive)
}

pub struct AppSwap<'a> {
    pub state_dir: &'a StateDir,
    pub here: &'a Here,
    pub feed: &'a dyn ReleaseFeed,
    pub programs: &'a dyn Programs,
    pub system: System,
    pub ops: &'a dyn SwapOps,
}

impl AppSwap<'_> {
    pub(crate) fn sweep(state_dir: &StateDir) {
        for left in fs::read_dir(state_dir).into_iter().flatten().flatten() {
            if left.file_name().to_string_lossy().starts_with(WORK) {
                let _ = fs::remove_dir_all(left.path());
            }
        }
    }

    pub fn sweep_old(app: &Path) {
        WinSwap::sweep_old(app);
    }

    fn digest(file: &Path) -> Result<String, Refusal> {
        let bytes = fs::read(file)
            .map_err(|why| Refusal::new("check", format!("the download cannot be read: {why}")))?;
        Ok(Self::sha256_hex(bytes))
    }

    pub(crate) fn sha256_hex(bytes: impl AsRef<[u8]>) -> String {
        Sha256::digest(bytes)
            .iter()
            .fold(String::new(), |mut out, byte| {
                let _ = write!(out, "{byte:02x}");
                out
            })
    }

    fn check_ready(&self, app: &Path, check_app_dir: bool) -> Result<(), Refusal> {
        if check_app_dir {
            self.ops.check_writable(app).map_err(|why| {
                Refusal::permanent(
                    "writable",
                    format!("{} cannot be changed: {why}", app.display()),
                )
            })?;
        }
        if let Some(parent) = app.parent() {
            self.ops.check_writable(parent).map_err(|why| {
                Refusal::permanent(
                    "writable",
                    format!("{} cannot be changed: {why}", parent.display()),
                )
            })?;
        }
        if check_app_dir && self.system != System::Mac {
            for entry in fs::read_dir(app).into_iter().flatten().flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with(OLD_PREFIX) {
                    continue;
                }
                if !self.system.knows_top_entry(&name) {
                    return Err(Refusal::permanent(
                        "foreign",
                        format!(
                            "{} holds a file PR Watch does not ship ({name}); nothing was changed",
                            app.display()
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    fn problem(&self, app: &Path, fresh: &Path, release: &str, inside: &Path) -> Option<String> {
        if self.system == System::Mac {
            if let Err(fault) = self.programs.verify_signature(fresh) {
                return Some(match fault {
                    SignatureFault::Unverified(said) => format!(
                        "its signature does not verify ({})",
                        said.as_deref().unwrap_or("no reason")
                    ),
                    SignatureFault::NotRun(why) => format!("codesign cannot run: {why}"),
                });
            }
            if let Some(mine) = self.programs.team_of(app) {
                if self.programs.team_of(fresh).as_deref() != Some(mine.as_str()) {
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

    fn unpack(archive: &Path, unpack: &Path, version: &str) -> Result<(), Refusal> {
        let unpacked = |why: &dyn std::fmt::Display| {
            Refusal::new(
                "copy",
                format!("the archive of {version} will not unpack ({why}); nothing was changed"),
            )
        };
        let file = fs::File::open(archive).map_err(|why| unpacked(&why))?;
        if archive.to_string_lossy().ends_with(".tar.gz") {
            let gz = flate2::read::GzDecoder::new(file);
            tar::Archive::new(gz)
                .unpack(unpack)
                .map_err(|why| unpacked(&why))?;
        } else {
            zip::ZipArchive::new(file)
                .and_then(|mut zip| zip.extract(unpack))
                .map_err(|why| unpacked(&why))?;
        }
        Ok(())
    }

    fn find_fresh(system: System, unpack: &Path, version: &str) -> Result<PathBuf, Refusal> {
        fs::read_dir(unpack)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .find(|path| match system {
                System::Mac => path.extension().is_some_and(|ext| ext == "app"),
                System::Linux | System::Windows => path.is_dir() && path.join("VERSION").is_file(),
            })
            .ok_or_else(|| Refusal::new("check", format!("the archive of {version} holds no app")))
    }

    fn prepare(
        &self,
        app: &Path,
        release: &Release,
        inside: &Path,
        check_app_dir: bool,
    ) -> Result<(PathBuf, Sweep), Refusal> {
        self.check_ready(app, check_app_dir)?;
        let state_dir = self.state_dir;
        let work = state_dir.join(format!("{WORK}{}", clock::now()));
        let unpack = here::beside(app, "unpack");
        let sweep = Sweep(vec![work.clone(), unpack.clone()]);
        fs::create_dir_all(&work).map_err(|why| {
            Refusal::new("copy", format!("{} is not made: {why}", work.display()))
        })?;
        let (host, repo) = self.here.upstream(None).unwrap_or_default();
        let archive = download_verified(
            self.feed,
            &host,
            &repo,
            &release.version,
            &release.archive,
            &release.sha,
            &work,
        )?;
        let _ = fs::remove_dir_all(&unpack);
        Self::unpack(&archive, &unpack, &release.version)?;
        let fresh = Self::find_fresh(self.system, &unpack, &release.version)?;
        if let Some(why) = self.problem(app, &fresh, &release.version, inside) {
            return Err(Refusal::new(
                "check",
                format!(
                    "the app in the archive of {}: {why}; nothing was changed",
                    release.version
                ),
            ));
        }
        Ok((fresh, sweep))
    }

    pub(crate) fn install(&self, release: &Release) -> Result<Option<PathBuf>, Refusal> {
        let (state_dir, here) = (self.state_dir, self.here);
        let app = here
            .app
            .as_deref()
            .ok_or_else(|| Refusal::new("swap", "this copy is no app"))?;
        let inside = here
            .dir
            .strip_prefix(app)
            .map_err(|_| Refusal::new("swap", "this copy is not inside its app"))?;
        let (fresh, _sweep) = self.prepare(app, release, inside, true)?;
        if !(Between { state_dir }).wait() {
            return Err(Refusal::new(
                "swap",
                "a PR check still ran after 5 min; nothing was changed",
            ));
        }
        Saved(state_dir).remember(
            json!({"installing": {"version": release.version, "app": true, "at": clock::stamp(clock::now())}}),
        );
        match self.system {
            System::Mac => {
                let old = self.system.old_dir(app);
                Self::swap_in(
                    &app.join(MAC_CONTENTS),
                    &fresh.join(MAC_CONTENTS),
                    &old,
                    self.ops,
                )?;
                Ok(Some(old))
            }
            System::Linux => {
                let old = self.system.old_dir(app);
                Self::swap_in(app, &fresh, &old, self.ops)?;
                Ok(Some(old))
            }
            System::Windows => {
                WinSwap {
                    ops: self.ops,
                    stamp: clock::now(),
                }
                .swap(app, &fresh)?;
                Ok(None)
            }
        }
    }

    pub(crate) fn install_beside(
        &self,
        release: &Release,
        target_name: &str,
    ) -> Result<PathBuf, Refusal> {
        let here = self.here;
        let app = here
            .app
            .as_deref()
            .ok_or_else(|| Refusal::new("swap", "this copy is no app"))?;
        let inside = here
            .dir
            .strip_prefix(app)
            .map_err(|_| Refusal::new("swap", "this copy is not inside its app"))?;
        let (fresh, _sweep) = self.prepare(app, release, inside, false)?;
        let target = app.with_file_name(target_name);
        let old = self.system.old_dir(&target);
        Self::swap_in(&target, &fresh, &old, self.ops)?;
        let _ = fs::remove_dir_all(&old);
        Ok(target)
    }

    fn swap_in(target: &Path, fresh: &Path, old: &Path, ops: &dyn SwapOps) -> Result<(), Refusal> {
        let not_changed = |why: std::io::Error| {
            Refusal::new(
                "swap",
                format!("{} is not changed: {why}", target.display()),
            )
        };
        let _ = ops.remove_entry(old);
        if !target.exists() {
            ops.rename(fresh, target).map_err(not_changed)?;
            return Ok(());
        }
        match ops.exchange(target, fresh).map_err(not_changed)? {
            #[cfg(unix)]
            Exchange::Swapped => {
                let _ = ops.rename(fresh, old);
                Ok(())
            }
            Exchange::Unsupported => {
                ops.rename(target, old).map_err(not_changed)?;
                if let Err(why) = ops.rename(fresh, target) {
                    let _ = ops.rename(old, target);
                    return Err(not_changed(why));
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/appswap.rs"]
mod tests;
