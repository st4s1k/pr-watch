use crate::diskfull::DiskFull;
use crate::error::{Error, IoAt};
use crate::ship::hold::TURN;
use crate::warmseed::{RealSeed, WarmSeed};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

const NAME: &str = "prw-builds";
const SIZE: &str = "60g";
const VOLUME: &str = "/Volumes/prw-work";
const VOLUME_ENV: &str = "PR_WATCH_BUILDS_VOLUME";
pub const WORK_ROOT: &str = "pr-watch-work.noindex";
pub const NO_LOG: &str = ".fseventsd/no_log";
pub const NO_INDEX: &str = ".metadata_never_index";
const HDIUTIL: &str = "/usr/bin/hdiutil";
pub const WASTE_GB: f64 = 20.0;
pub const COMPACT_WANT: &str = "builds-compact.want";
const WANT_AGE: u64 = 3600;
pub const COMPACTED_MARK: &str = "builds-compacted.at";
const WANT_LOOK: Duration = Duration::from_secs(10);
pub const COMPACT_WAIT: &str = "waits for the builds disk compact";
pub const NOT_MOUNTED: &str =
    "builds volume prw-work not mounted: cargo builds on the main disk (prw-dev run setup builds)";

type Say = Box<dyn Fn(&str) + Send + Sync>;

static SAY: OnceLock<Say> = OnceLock::new();

pub struct BuildsDisk {
    image: PathBuf,
    image_mount: PathBuf,
    mount: PathBuf,
    hdiutil: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompactReport {
    pub before_gb: f64,
    pub after_gb: f64,
    pub forced_detach: bool,
    pub compact_err: Option<String>,
    pub rebuilt: bool,
}

impl CompactReport {
    pub fn given_back_gb(&self) -> f64 {
        (self.before_gb - self.after_gb).max(0.0)
    }
}

impl BuildsDisk {
    pub fn of(home: &Path) -> BuildsDisk {
        let dev = home.join(".pr-watch-dev");
        let mount = std::env::var_os(VOLUME_ENV)
            .filter(|v| !v.is_empty())
            .map_or_else(|| PathBuf::from(VOLUME), PathBuf::from);
        BuildsDisk {
            image: dev.join(format!("{NAME}.sparseimage")),
            image_mount: dev.join(NAME),
            mount,
            hdiutil: PathBuf::from(HDIUTIL),
        }
    }

    #[must_use]
    pub fn with_hdiutil(mut self, path: impl Into<PathBuf>) -> Self {
        self.hdiutil = path.into();
        self
    }

    #[must_use]
    pub fn with_volume(mut self, path: impl Into<PathBuf>) -> Self {
        self.mount = path.into();
        self
    }

    pub fn image_mount(&self) -> &Path {
        &self.image_mount
    }

    pub fn image_mounted(&self) -> bool {
        Self::mounted_at(&self.image_mount)
    }

    pub fn work_root(&self) -> PathBuf {
        self.mount.join(WORK_ROOT)
    }

    pub fn here() -> BuildsDisk {
        Self::of(&PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
    }

    pub fn config_limit() -> Option<f32> {
        let path = std::env::var_os("PR_WATCH_CONFIG")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch/config.json"))
            })?;
        let text = fs::read_to_string(path).ok()?;
        let config: serde_json::Value = serde_json::from_str(&text).ok()?;
        let raw = config
            .pointer("/testfix/load")
            .or_else(|| config.get("testfix.load"))
            .and_then(serde_json::Value::as_f64)?;
        let limit = num_traits::ToPrimitive::to_f32(&raw)?;
        (limit > 0.0).then_some(limit)
    }

    pub fn reading() -> crate::loadreading::Reading {
        let builds = Self::here();
        let df_builds = builds.mounted().then(|| {
            prw_core::process::command_output("df", &["-k", &builds.mount().to_string_lossy()])
        });
        crate::loadreading::Reading::read_with(
            prw_core::process::command_output,
            df_builds,
            Self::config_limit(),
            |name| prw_core::cli::Cli::parse(name).is_some(),
        )
    }

    pub fn mount(&self) -> &Path {
        &self.mount
    }

    pub fn image(&self) -> &Path {
        &self.image
    }

    pub fn mounted(&self) -> bool {
        Self::mounted_at(&self.mount)
    }

    fn mounted_at(mount: &Path) -> bool {
        let device = |path: &Path| fs::metadata(path).map(|m| m.dev()).ok();
        let above = mount.parent().and_then(device);
        device(mount).is_some_and(|own| above.is_some_and(|up| up != own))
    }

    pub fn want(&self) -> PathBuf {
        let dev = self.image.parent().unwrap_or(&self.image);
        dev.join("state").join(COMPACT_WANT)
    }

    pub fn want_active(want: &Path) -> bool {
        Self::age_of(want).is_some_and(|age| age < WANT_AGE)
    }

    pub fn age_of(mark: &Path) -> Option<u64> {
        let at = fs::metadata(mark).and_then(|m| m.modified()).ok()?;
        Some(at.elapsed().map_or(0, |age| age.as_secs()))
    }

    pub fn image_gb(&self) -> f64 {
        fs::metadata(&self.image).map_or(0.0, |m| DiskFull::gb(m.blocks() * 512))
    }

    pub fn waste_gb(&self) -> f64 {
        if !self.image_mounted() {
            return 0.0;
        }
        (self.image_gb() - DiskFull::used_gb(&self.image_mount)).max(0.0)
    }

    pub fn free_gb(&self) -> Option<f64> {
        self.mounted().then(|| DiskFull::free_gb(&self.mount))
    }

    pub fn say_waits_through(say: impl Fn(&str) + Send + Sync + 'static) {
        let _ = SAY.set(Box::new(say));
    }

    pub fn ready(&self, program: &Path, say: &dyn Fn(&str), mut pause: impl FnMut()) {
        let wanted = || Self::want_active(&self.want());
        if program.starts_with(&self.mount) || !wanted() {
            return;
        }
        let _wait = tracing::info_span!("wait", "for" = "builds-disk").entered();
        say(&format!("  {COMPACT_WAIT}, then runs its cargo"));
        while wanted() {
            pause();
        }
        say(&format!("  {TURN}runs its cargo"));
    }

    pub fn uses_session_target(label: &str) -> bool {
        matches!(label, "build" | "fix" | "check" | "plan" | "review")
    }

    pub fn session_target(
        label: &str,
        dir: &Path,
        work: &Path,
        dev: &str,
        fix: &str,
        lane_runner: bool,
    ) -> Option<PathBuf> {
        if !Self::uses_session_target(label) {
            return None;
        }
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let dir = real(dir);
        let work = real(work);
        if let Some(tree) = dir
            .ancestors()
            .find(|a| a.parent().is_some_and(|p| p == work))
        {
            return Some(tree.join("target"));
        }
        if lane_runner {
            let name = if label == "fix" { fix } else { dev };
            if !name.is_empty() {
                return Some(work.join(name).join("target"));
            }
        }
        None
    }

    pub fn root_of(cmd: &Command) -> Option<PathBuf> {
        let here = cmd
            .get_current_dir()
            .map(Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())?;
        let args: Vec<&OsStr> = cmd.get_args().collect();
        let named = args
            .iter()
            .enumerate()
            .find_map(|(i, arg)| match arg.to_str()? {
                "--manifest-path" => args.get(i + 1).map(PathBuf::from),
                other => other.strip_prefix("--manifest-path=").map(PathBuf::from),
            });
        match named {
            Some(manifest) => here.join(manifest).parent().map(Path::to_path_buf),
            None => Some(here),
        }
    }

    pub fn target_for(root: &Path) -> Option<PathBuf> {
        let root = fs::canonicalize(root).ok()?;
        root.ancestors()
            .any(|folder| folder.join(".git").exists())
            .then(|| root.join("target"))
    }

    pub fn seed_target(target: &Path, say: &dyn Fn(&str)) -> bool {
        let Some(top) = target
            .ancestors()
            .skip(1)
            .find(|folder| folder.join(".git").exists())
        else {
            return false;
        };
        let (Some(work), Some(folder), Ok(rel)) = (
            top.parent(),
            top.file_name().and_then(|n| n.to_str()),
            target.strip_prefix(top),
        ) else {
            return false;
        };
        let candidates = WarmSeed::candidates_in(work, rel, folder, None);
        WarmSeed::seed(
            &RealSeed::with_say(say),
            target,
            &WarmSeed::label_of(folder, rel),
            &candidates,
        )
    }

    pub fn aim(&self, cmd: &mut Command) {
        let program = std::env::current_exe().unwrap_or_default();
        let say = |line: &str| {
            if let Some(say) = SAY.get() {
                say(line);
            }
        };
        self.ready(&program, &say, || std::thread::sleep(WANT_LOOK));
        if let Some(target) = Self::root_of(cmd).and_then(|root| Self::target_for(&root)) {
            Self::seed_target(&target, &say);
        }
    }

    pub fn let_go(&self) -> Result<bool, Error> {
        if !self.image_mounted() {
            return Ok(false);
        }
        self.hdiutil(&["detach".as_ref(), self.image_mount.as_os_str()])?;
        Ok(true)
    }

    fn hdiutil(&self, args: &[&OsStr]) -> Result<(), Error> {
        let out = Command::new(&self.hdiutil)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .at("hdiutil")?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(2)..].join("; ");
        Err(Error::Failed(format!(
            "hdiutil {}: {}",
            args[0].to_string_lossy(),
            if tail.is_empty() { "failed" } else { &tail }
        )))
    }

    pub fn attach(&self) -> Result<CompactReport, Error> {
        let mut report = CompactReport {
            before_gb: self.image_gb(),
            after_gb: self.image_gb(),
            ..CompactReport::default()
        };
        if self.image_mounted() {
            return Ok(report);
        }
        if !self.image.is_file() {
            return Err(Error::Refused(format!("no {}", self.image.display())));
        }
        fs::create_dir_all(&self.image_mount).at(self.image_mount.display().to_string())?;
        report.compact_err = self
            .hdiutil(&["compact".as_ref(), self.image.as_os_str()])
            .err()
            .map(|e| e.to_string());
        report.after_gb = self.image_gb();
        self.hdiutil(&[
            "attach".as_ref(),
            "-nobrowse".as_ref(),
            "-noautoopen".as_ref(),
            "-mountpoint".as_ref(),
            self.image_mount.as_os_str(),
            self.image.as_os_str(),
        ])?;
        Ok(report)
    }

    fn detach(&self) -> Result<bool, Error> {
        let plain = ["detach".as_ref(), self.image_mount.as_os_str()];
        match self.hdiutil(&plain) {
            Ok(()) => Ok(false),
            Err(e) if e.to_string().contains("Resource busy") => self
                .hdiutil(&[
                    "detach".as_ref(),
                    "-force".as_ref(),
                    self.image_mount.as_os_str(),
                ])
                .map(|()| true),
            Err(e) => Err(e),
        }
    }

    pub fn compact_again(&self) -> Result<CompactReport, Error> {
        let forced_detach = self.detach()?;
        let mut report = self.attach()?;
        report.forced_detach = forced_detach;
        match report.compact_err.take() {
            Some(err) => Err(Error::Failed(if forced_detach {
                format!("{err}, forced detach")
            } else {
                err
            })),
            None => Ok(report),
        }
    }

    pub fn recreate(&self) -> Result<CompactReport, Error> {
        let before_gb = self.image_gb();
        let forced_detach = self.detach()?;
        fs::remove_file(&self.image).at(self.image.display().to_string())?;
        self.make()?;
        Ok(CompactReport {
            before_gb,
            after_gb: self.image_gb(),
            forced_detach,
            compact_err: None,
            rebuilt: true,
        })
    }

    pub fn make(&self) -> Result<Vec<String>, Error> {
        let mut did = vec![];
        if !self.image.is_file() {
            let _ = self.image.parent().map(fs::create_dir_all);
            let made = [
                "create", "-type", "SPARSE", "-fs", "APFS", "-size", SIZE, "-volname", NAME,
            ]
            .map(OsStr::new);
            self.hdiutil(&[made.as_slice(), &[self.image.as_os_str()]].concat())?;
            did.push(format!("made {}", self.image.display()));
        }
        if !self.image_mounted() {
            self.attach()?;
            did.push(format!("attached at {}", self.image_mount.display()));
        }
        let mount = &self.image_mount;
        if !mount.join(NO_LOG).is_file() {
            let put = |rel: &str| {
                fs::create_dir_all(mount.join(rel).parent().unwrap_or(mount))
                    .and_then(|()| fs::write(mount.join(rel), ""))
            };
            put(NO_LOG)
                .and_then(|()| put(NO_INDEX))
                .at(mount.display().to_string())?;
            self.detach()?;
            self.attach()?;
            did.push("its fsevents log off".to_string());
        }
        Ok(did)
    }
}
