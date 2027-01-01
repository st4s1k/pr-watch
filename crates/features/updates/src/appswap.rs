use std::fs;
use std::path::{Path, PathBuf};

use prw_core::here::Here;
use prw_core::log;
use prw_core::programs::{Programs, SignatureFault};
use prw_core::releasefeed::ReleaseFeed;
use prw_types::clock;
use prw_types::reposlug::RepoSlug;
use prw_types::statedir::StateDir;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::archive::Archive;
use crate::between::Between;
use crate::checksumsig::ChecksumTrust;
use crate::releases::Release;
use crate::saved::Saved;
use crate::swapops::{log_remove_err, remove_dir_logged, Exchange, SwapOps, WinSwap, OLD_PREFIX};
use crate::system::{System, UpdateSystem, Verified};
use crate::unpackdir::UnpackDir;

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
        for folder in &self.0 {
            remove_dir_logged(folder, "update staging folder");
        }
    }
}

const WORK: &str = ".update-";
const MAC_CONTENTS: &str = "Contents";

pub(crate) struct Swapped {
    pub(crate) old: Option<PathBuf>,
    pub(crate) verified: Verified,
}

pub(crate) struct InstalledBeside {
    pub(crate) path: PathBuf,
    pub(crate) verified: Verified,
}

struct Downloaded {
    archive: Vec<u8>,
    checksum_sig: bool,
}

struct Prepared {
    fresh: PathBuf,
    checksum_sig: bool,
    _sweep: Sweep,
}

struct AssetRequest<'a> {
    host: &'a str,
    repo: &'a str,
    tag: &'a str,
    asset: &'a str,
    sha: &'a str,
    sig: Option<&'a str>,
}

pub fn download_verified(
    feed: &dyn ReleaseFeed,
    host: &str,
    repo: &str,
    tag: &str,
    asset: &str,
    sha: &str,
    folder: &Path,
) -> Result<Vec<u8>, Refusal> {
    let sig = format!("{sha}.sig");
    let request = AssetRequest {
        host,
        repo,
        tag,
        asset,
        sha,
        sig: Some(&sig),
    };
    download_verified_with_trust(feed, &request, &ChecksumTrust::embedded(), folder)
        .map(|done| done.archive)
}

fn download_verified_with_trust(
    feed: &dyn ReleaseFeed,
    request: &AssetRequest<'_>,
    trust: &ChecksumTrust,
    folder: &Path,
) -> Result<Downloaded, Refusal> {
    let download = |name: &str| -> Result<Vec<u8>, Refusal> {
        let slug: RepoSlug = request
            .repo
            .parse()
            .map_err(|why| Refusal::new("download", format!("could not download {name}: {why}")))?;
        feed.download(request.host, &slug, request.tag, name, folder)
            .map_err(|why| Refusal::new("download", format!("could not download {name}: {why}")))?;
        fs::read(folder.join(name))
            .map_err(|why| Refusal::new("download", format!("could not download {name}: {why}")))
    };
    let (sha_bytes, checksum_sig) = match trust {
        ChecksumTrust::Misconfigured(why) => {
            return Err(Refusal::new(
                "check",
                format!("the update verifying key is invalid ({why}); nothing was changed"),
            ));
        }
        ChecksumTrust::Required(key) => {
            let Some(sig_name) = request.sig else {
                return Err(Refusal::new(
                    "check",
                    format!(
                        "the release {} has no checksum signature ({}.sig); nothing was changed",
                        request.tag, request.sha
                    ),
                ));
            };
            let sha_bytes = download(request.sha)?;
            let sig_bytes = download(sig_name)?;
            key.verify(&sha_bytes, &sig_bytes).map_err(|why| {
                Refusal::new(
                    "check",
                    format!(
                        "the checksum signature of {} failed ({why}); nothing was changed",
                        request.tag
                    ),
                )
            })?;
            (sha_bytes, true)
        }
        ChecksumTrust::Disabled => (download(request.sha)?, false),
    };
    let wanted = parse_checksum_line(&sha_bytes, request.asset, checksum_sig, request.tag)?;
    let archive = download(request.asset)?;
    if AppSwap::sha256_hex(&archive) != wanted {
        return Err(Refusal::new(
            "check",
            format!(
                "the archive of {} does not match its SHA-256; nothing was changed",
                request.tag
            ),
        ));
    }
    Ok(Downloaded {
        archive,
        checksum_sig,
    })
}

fn parse_checksum_line(
    sha_bytes: &[u8],
    expected_asset: &str,
    require_asset: bool,
    tag: &str,
) -> Result<String, Refusal> {
    let text = std::str::from_utf8(sha_bytes).map_err(|_| {
        Refusal::new(
            "check",
            format!("the checksum of {tag} is not valid UTF-8; nothing was changed"),
        )
    })?;
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let Some(line) = lines.next() else {
        return Err(Refusal::new(
            "check",
            format!("the checksum of {tag} is empty; nothing was changed"),
        ));
    };
    if lines.next().is_some() {
        return Err(Refusal::new(
            "check",
            format!("the checksum of {tag} must hold one line; nothing was changed"),
        ));
    }
    let mut parts = line.split_whitespace();
    let Some(digest) = parts.next() else {
        return Err(Refusal::new(
            "check",
            format!("the checksum of {tag} is empty; nothing was changed"),
        ));
    };
    let asset_token = parts.next();
    if parts.next().is_some() {
        return Err(Refusal::new(
            "check",
            format!("the checksum of {tag} has unexpected fields; nothing was changed"),
        ));
    }
    match asset_token {
        Some(token) => {
            let asset = token.strip_prefix('*').unwrap_or(token);
            if asset != expected_asset {
                return Err(Refusal::new(
                    "check",
                    format!(
                        "the checksum of {tag} is for {asset}, not {expected_asset}; nothing was changed"
                    ),
                ));
            }
        }
        None if require_asset => {
            return Err(Refusal::new(
                "check",
                format!(
                    "the checksum of {tag} does not name {expected_asset}; nothing was changed"
                ),
            ));
        }
        None => {}
    }
    Ok(digest.to_lowercase())
}

pub struct AppSwap<'a> {
    pub state_dir: &'a StateDir,
    pub here: &'a Here,
    pub feed: &'a dyn ReleaseFeed,
    pub programs: &'a dyn Programs,
    pub system: System,
    pub ops: &'a dyn SwapOps,
    pub trust: ChecksumTrust,
}

impl AppSwap<'_> {
    pub(crate) fn sweep(state_dir: &StateDir) {
        for left in fs::read_dir(state_dir).into_iter().flatten().flatten() {
            if left.file_name().to_string_lossy().starts_with(WORK) {
                remove_dir_logged(&left.path(), "leftover update folder");
            }
        }
    }

    pub fn sweep_old(app: &Path) {
        WinSwap::sweep_old(app);
    }

    pub(crate) fn sha256_hex(bytes: impl AsRef<[u8]>) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        Sha256::digest(bytes)
            .into_iter()
            .flat_map(|b| {
                [
                    HEX[usize::from(b >> 4)] as char,
                    HEX[usize::from(b & 0x0f)] as char,
                ]
            })
            .collect()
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

    fn signing_problem(
        &self,
        app: &Path,
        fresh: &Path,
        version: &str,
        checksum_sig: bool,
    ) -> Result<bool, Refusal> {
        let refuse = |why: String| {
            Refusal::new(
                "check",
                format!("the app in the archive of {version}: {why}; nothing was changed"),
            )
        };
        if let Err(fault) = self.programs.verify_signature(fresh) {
            return Err(refuse(match fault {
                SignatureFault::Unverified(said) => format!(
                    "its signature does not verify ({})",
                    said.as_deref().unwrap_or("no reason")
                ),
                SignatureFault::NotRun(why) => format!("codesign cannot run: {why}"),
            }));
        }
        let Some(mine) = self.programs.team_of(app) else {
            if checksum_sig {
                return Ok(false);
            }
            return Err(refuse("this app's team cannot be read".into()));
        };
        if self.programs.team_of(fresh).as_deref() != Some(mine.as_str()) {
            return Err(refuse(format!(
                "it is not signed by this app's team ({mine})"
            )));
        }
        Ok(true)
    }

    fn verify(
        &self,
        app: &Path,
        fresh: &Path,
        release: &Release,
        inside: &Path,
        checksum_sig: bool,
    ) -> Result<Verified, Refusal> {
        let app_team = if self.system == System::Mac {
            self.signing_problem(app, fresh, &release.version, checksum_sig)?
        } else {
            false
        };
        let inner = fs::read_to_string(fresh.join(inside).join("VERSION")).unwrap_or_default();
        if inner.trim() != release.version {
            let found = if inner.trim().is_empty() {
                "no release"
            } else {
                inner.trim()
            };
            return Err(Refusal::new(
                "check",
                format!(
                    "the app in the archive of {}: it is {found}, not {}; nothing was changed",
                    release.version, release.version
                ),
            ));
        }
        Ok(Verified {
            checksum_sig,
            app_team,
        })
    }

    fn unpack(archive: &Archive, unpack: &Path, version: &str) -> Result<(), Refusal> {
        archive.unpack(unpack).map_err(|why| {
            Refusal::new(
                "copy",
                format!("the archive of {version} will not unpack ({why}); nothing was changed"),
            )
        })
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
        check_app_dir: bool,
    ) -> Result<Prepared, Refusal> {
        self.check_ready(app, check_app_dir)?;
        let state_dir = self.state_dir;
        let work = state_dir.join(format!("{WORK}{}", clock::now()));
        let mut sweep = Sweep(vec![work.clone()]);
        fs::create_dir_all(&work).map_err(|why| {
            Refusal::new("copy", format!("{} is not made: {why}", work.display()))
        })?;
        let (host, repo) = self.here.upstream(None).unwrap_or_default();
        let request = AssetRequest {
            host: &host,
            repo: &repo,
            tag: &release.version,
            asset: &release.archive,
            sha: &release.sha,
            sig: release.sig.as_deref(),
        };
        let downloaded = download_verified_with_trust(self.feed, &request, &self.trust, &work)?;
        let unpack = UnpackDir::create(app).map_err(|why| {
            Refusal::new(
                "copy",
                format!("the folder to unpack into is not made: {why}"),
            )
        })?;
        sweep.0.push(unpack.clone());
        let archive = Archive {
            bytes: &downloaded.archive,
            name: &release.archive,
        };
        Self::unpack(&archive, &unpack, &release.version)?;
        let fresh = Self::find_fresh(self.system, &unpack, &release.version)?;
        Ok(Prepared {
            fresh,
            checksum_sig: downloaded.checksum_sig,
            _sweep: sweep,
        })
    }

    pub(crate) fn install(&self, release: &Release) -> Result<Swapped, Refusal> {
        let (state_dir, here) = (self.state_dir, self.here);
        let app = here
            .app
            .as_deref()
            .ok_or_else(|| Refusal::new("swap", "this copy is no app"))?;
        let inside = here
            .dir
            .strip_prefix(app)
            .map_err(|_| Refusal::new("swap", "this copy is not inside its app"))?;
        let prepared = self.prepare(app, release, true)?;
        if !(Between { state_dir }).wait() {
            return Err(Refusal::new(
                "swap",
                "a PR check still ran after 5 min; nothing was changed",
            ));
        }
        let verified = self.verify(app, &prepared.fresh, release, inside, prepared.checksum_sig)?;
        Saved(state_dir).remember(
            json!({"installing": {"version": release.version, "app": true, "at": clock::stamp(clock::now())}}),
        );
        match self.system {
            System::Mac => {
                let old = self.system.old_dir(app);
                Self::swap_in(
                    &app.join(MAC_CONTENTS),
                    &prepared.fresh.join(MAC_CONTENTS),
                    &old,
                    self.ops,
                )?;
                Ok(Swapped {
                    old: Some(old),
                    verified,
                })
            }
            System::Linux => {
                let old = self.system.old_dir(app);
                Self::swap_in(app, &prepared.fresh, &old, self.ops)?;
                Ok(Swapped {
                    old: Some(old),
                    verified,
                })
            }
            System::Windows => {
                WinSwap {
                    ops: self.ops,
                    stamp: clock::now(),
                }
                .swap(app, &prepared.fresh)?;
                Ok(Swapped {
                    old: None,
                    verified,
                })
            }
        }
    }

    pub(crate) fn install_beside(
        &self,
        release: &Release,
        target_name: &str,
    ) -> Result<InstalledBeside, Refusal> {
        let here = self.here;
        let app = here
            .app
            .as_deref()
            .ok_or_else(|| Refusal::new("swap", "this copy is no app"))?;
        let inside = here
            .dir
            .strip_prefix(app)
            .map_err(|_| Refusal::new("swap", "this copy is not inside its app"))?;
        let prepared = self.prepare(app, release, false)?;
        let verified = self.verify(app, &prepared.fresh, release, inside, prepared.checksum_sig)?;
        let target = app.with_file_name(target_name);
        let old = self.system.old_dir(&target);
        Self::swap_in(&target, &prepared.fresh, &old, self.ops)?;
        remove_dir_logged(&old, "previous app copy");
        Ok(InstalledBeside {
            path: target,
            verified,
        })
    }

    fn swap_in(target: &Path, fresh: &Path, old: &Path, ops: &dyn SwapOps) -> Result<(), Refusal> {
        let not_changed = |why: std::io::Error| {
            Refusal::new(
                "swap",
                format!("{} is not changed: {why}", target.display()),
            )
        };
        log_remove_err(old, "previous app copy", ops.remove_entry(old));
        if !target.exists() {
            ops.rename(fresh, target).map_err(not_changed)?;
            return Ok(());
        }
        match ops.exchange(target, fresh).map_err(not_changed)? {
            #[cfg(unix)]
            Exchange::Swapped => {
                if let Err(why) = ops.rename(fresh, old) {
                    log::action(&format!(
                        "moving previous app {} -> {}: {why}",
                        fresh.display(),
                        old.display()
                    ));
                }
                Ok(())
            }
            Exchange::Unsupported => {
                ops.rename(target, old).map_err(not_changed)?;
                if let Err(why) = ops.rename(fresh, target) {
                    if let Err(rollback) = ops.rename(old, target) {
                        log::action(&format!(
                            "rolling back app swap {} -> {}: {rollback}",
                            old.display(),
                            target.display()
                        ));
                    }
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
