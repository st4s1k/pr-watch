use crate::error::IoAt;
use crate::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

pub const KEEP: usize = 2;
pub const BUILT: &str = "target/aarch64-apple-darwin/release/pr-watch-app.dSYM";
const BUNDLE: &str = "pr-watch-app.dSYM";
const FROM_GITHUB: &str = "app-symbols";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Semver {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Semver {
    fn parse(name: &str) -> Option<Self> {
        let mut parts = name.strip_prefix('v').unwrap_or(name).split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

pub struct Symbols;

impl Symbols {
    pub fn prune(names: &[String], keep: usize) -> Vec<String> {
        let mut parsed: Vec<(Semver, &str)> = names
            .iter()
            .filter_map(|name| Semver::parse(name).map(|ver| (ver, name.as_str())))
            .collect();
        parsed.sort_by_key(|(ver, _)| *ver);
        let drop_count = parsed.len().saturating_sub(keep);
        parsed
            .into_iter()
            .take(drop_count)
            .map(|(_, name)| name.to_string())
            .collect()
    }

    pub fn keep(dev_home: &Path, source: &Path, version: &str) -> Result<(), Error> {
        if !dev_home.is_dir() {
            return Ok(());
        }
        if !source.exists() {
            return Err(Error::Failed(format!("missing {}", source.display())));
        }
        let dir_name = version.strip_prefix('v').unwrap_or(version);
        let symbols_dir = dev_home.join("symbols");
        fs::create_dir_all(&symbols_dir).map_err(|err| Error::Failed(err.to_string()))?;
        let partial = symbols_dir.join(format!("{dir_name}.partial"));
        let final_dir = symbols_dir.join(dir_name);
        let _ = fs::remove_dir_all(&partial);
        fs::create_dir_all(&partial).map_err(|err| Error::Failed(err.to_string()))?;
        let dest = partial.join(BUNDLE);
        if let Err(why) = Self::copy_bundle(source, &dest) {
            let _ = fs::remove_dir_all(&partial);
            return Err(why);
        }
        if final_dir.exists() {
            let _ = fs::remove_dir_all(&final_dir);
        }
        if let Err(err) = fs::rename(&partial, &final_dir) {
            let _ = fs::remove_dir_all(&partial);
            return Err(Error::Failed(err.to_string()));
        }
        Self::prune_dir(&symbols_dir, KEEP);
        Ok(())
    }

    pub fn take_from_github(
        checkout: &Path,
        fetch: impl FnOnce(&Path) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let built = checkout.join(BUILT);
        let fetched = built.with_file_name(FROM_GITHUB);
        Self::drop_folder(&built)?;
        Self::drop_folder(&fetched)?;
        let taken = fetch(&fetched)
            .and_then(|()| Self::unpack(&fetched))
            .and_then(|()| {
                symlink(Path::new(FROM_GITHUB).join(BUNDLE), &built).at(built.display().to_string())
            });
        if taken.is_err() {
            Self::drop_folder(&fetched)?;
        }
        taken
    }

    fn unpack(folder: &Path) -> Result<(), Error> {
        let tar = folder.join(format!("{FROM_GITHUB}.tar"));
        let out = Command::new("tar")
            .arg("-C")
            .arg(folder)
            .arg("-xf")
            .arg(&tar)
            .output()
            .at("tar")?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(Error::Failed(format!("tar: {said}")));
        }
        if !folder.join(BUNDLE).is_dir() {
            return Err(Error::Failed(format!("the tar holds no {BUNDLE}")));
        }
        fs::remove_file(&tar).at(tar.display().to_string())
    }

    pub fn drop_folder(folder: &Path) -> Result<(), Error> {
        match fs::remove_dir_all(folder) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                Err(why).at(folder.display().to_string())
            }
            _ => Ok(()),
        }
    }

    fn copy_bundle(source: &Path, dest: &Path) -> Result<(), Error> {
        #[cfg(target_os = "macos")]
        let output = Command::new("ditto").arg(source).arg(dest).output();
        #[cfg(not(target_os = "macos"))]
        let output = Command::new("cp").arg("-R").arg(source).arg(dest).output();
        let output = output.map_err(|err| Error::Failed(err.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if stderr.is_empty() {
                Err(Error::Failed(format!("copy exited with {}", output.status)))
            } else {
                Err(Error::Failed(stderr))
            }
        }
    }

    fn prune_dir(symbols_dir: &Path, keep: usize) {
        let Ok(entries) = fs::read_dir(symbols_dir) else {
            return;
        };
        let names: Vec<String> = entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        for old in Self::prune(&names, keep) {
            let _ = fs::remove_dir_all(symbols_dir.join(old));
        }
    }
}
