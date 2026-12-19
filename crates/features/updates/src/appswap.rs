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
}

impl AppSwap<'_> {
    pub(crate) fn sweep(state_dir: &StateDir) {
        for left in fs::read_dir(state_dir).into_iter().flatten().flatten() {
            if left.file_name().to_string_lossy().starts_with(WORK) {
                let _ = fs::remove_dir_all(left.path());
            }
        }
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

    fn problem(&self, app: &Path, fresh: &Path, release: &str, inside: &Path) -> Option<String> {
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

    fn prepare(
        &self,
        app: &Path,
        release: &Release,
        inside: &Path,
    ) -> Result<(PathBuf, Sweep), Refusal> {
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
        let (fresh, _sweep) = self.prepare(app, release, inside)?;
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
        Self::swap_in(app, &fresh, &old)?;
        Ok(old)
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
        let (fresh, _sweep) = self.prepare(app, release, inside)?;
        let target = app.with_file_name(target_name);
        let old = here::beside(&target, "old.app");
        Self::swap_in(&target, &fresh, &old)?;
        let _ = fs::remove_dir_all(&old);
        Ok(target)
    }

    fn swap_in(target: &Path, fresh: &Path, old: &Path) -> Result<(), Refusal> {
        #[cfg(unix)]
        {
            Self::swap_in_with(target, fresh, old, Self::exchange_dirs)
        }
        #[cfg(not(unix))]
        {
            Self::swap_in_with(target, fresh, old, |_, _| Ok(Exchange::Unsupported))
        }
    }

    fn swap_in_with(
        target: &Path,
        fresh: &Path,
        old: &Path,
        exchange: impl FnOnce(&Path, &Path) -> Result<Exchange, std::io::Error>,
    ) -> Result<(), Refusal> {
        let not_changed = |why: std::io::Error| {
            Refusal::new(
                "swap",
                format!("{} is not changed: {why}", target.display()),
            )
        };
        let _ = fs::remove_dir_all(old);
        if !target.exists() {
            fs::rename(fresh, target).map_err(not_changed)?;
            return Ok(());
        }
        match exchange(target, fresh).map_err(not_changed)? {
            #[cfg(unix)]
            Exchange::Swapped => {
                let _ = fs::rename(fresh, old);
                Ok(())
            }
            Exchange::Unsupported => {
                fs::rename(target, old).map_err(not_changed)?;
                if let Err(why) = fs::rename(fresh, target) {
                    let _ = fs::rename(old, target);
                    return Err(not_changed(why));
                }
                Ok(())
            }
        }
    }

    #[cfg(unix)]
    fn exchange_dirs(target: &Path, fresh: &Path) -> Result<Exchange, std::io::Error> {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        use rustix::io::Errno;

        match renameat_with(CWD, target, CWD, fresh, RenameFlags::EXCHANGE) {
            Ok(()) => Ok(Exchange::Swapped),
            Err(err)
                if err == Errno::INVAL
                    || err == Errno::OPNOTSUPP
                    || err == Errno::NOTSUP
                    || err == Errno::NOSYS =>
            {
                Ok(Exchange::Unsupported)
            }
            Err(err) => Err(std::io::Error::from(err)),
        }
    }
}

enum Exchange {
    #[cfg(unix)]
    Swapped,
    Unsupported,
}

#[cfg(test)]
#[path = "tests/appswap.rs"]
mod tests;
