use crate::diskfull::DiskFull;
use crate::error::{Error, IoAt};
use crate::ship::hold::TURN;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

const NAME: &str = "prw-builds";
const SIZE: &str = "200g";
const NO_LOG: &str = ".fseventsd/no_log";
const NO_INDEX: &str = ".metadata_never_index";
const HDIUTIL: &str = "/usr/bin/hdiutil";
const SHARED: &str = "tools-shared";
pub const WASTE_GB: f64 = 50.0;
const WANT_AGE: u64 = 3600;
pub const COMPACTED_MARK: &str = "builds-compacted.at";
const WANT_LOOK: Duration = Duration::from_secs(10);
pub const COMPACT_WAIT: &str = "waits for the builds disk compact";
pub const NOT_MOUNTED: &str =
    "builds disk not mounted: cargo builds on the main disk (prw-dev run setup builds)";

type Say = Box<dyn Fn(&str) + Send + Sync>;

static SAY: OnceLock<Say> = OnceLock::new();

pub struct BuildsDisk {
    image: PathBuf,
    mount: PathBuf,
}

impl BuildsDisk {
    pub fn of(home: &Path) -> BuildsDisk {
        let dev = home.join(".pr-watch-dev");
        BuildsDisk {
            image: dev.join(format!("{NAME}.sparseimage")),
            mount: dev.join(NAME),
        }
    }

    pub fn here() -> BuildsDisk {
        Self::of(&PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
    }

    pub fn mount(&self) -> &Path {
        &self.mount
    }

    pub fn mounted(&self) -> bool {
        let device = |path: &Path| fs::metadata(path).map(|m| m.dev()).ok();
        let above = self.mount.parent().and_then(device);
        device(&self.mount).is_some_and(|own| above.is_some_and(|up| up != own))
    }

    pub fn want(&self) -> PathBuf {
        let dev = self.image.parent().unwrap_or(&self.image);
        dev.join("state/builds-compact.want")
    }

    pub fn age_of(mark: &Path) -> Option<u64> {
        let at = fs::metadata(mark).and_then(|m| m.modified()).ok()?;
        Some(at.elapsed().map_or(0, |age| age.as_secs()))
    }

    pub fn image_gb(&self) -> f64 {
        fs::metadata(&self.image).map_or(0.0, |m| DiskFull::gb(m.blocks() * 512))
    }

    pub fn waste_gb(&self) -> f64 {
        if !self.mounted() {
            return 0.0;
        }
        (self.image_gb() - DiskFull::used_gb(&self.mount)).max(0.0)
    }

    pub fn say_waits_through(say: impl Fn(&str) + Send + Sync + 'static) {
        let _ = SAY.set(Box::new(say));
    }

    pub fn ready(&self, program: &Path, say: &dyn Fn(&str), mut pause: impl FnMut()) {
        let wanted = || Self::age_of(&self.want()).is_some_and(|age| age < WANT_AGE);
        if program.starts_with(&self.mount) || !wanted() {
            return;
        }
        say(&format!("  {COMPACT_WAIT}, then runs its cargo"));
        while wanted() {
            pause();
        }
        say(&format!("  {TURN}runs its cargo"));
    }

    pub fn twin(&self, folder: &Path) -> PathBuf {
        let name = folder.file_name().unwrap_or_default();
        if Self::is_tools_worker(name) {
            return self.mount.join(SHARED);
        }
        self.mount.join(name)
    }

    fn is_tools_worker(name: &OsStr) -> bool {
        let Some(name) = name.to_str() else {
            return false;
        };
        name == "tools"
            || name
                .strip_prefix("tools-")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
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

    pub fn target_for(&self, root: &Path) -> Option<PathBuf> {
        let root = fs::canonicalize(root).ok()?;
        let top = root
            .ancestors()
            .find(|folder| folder.join(".git").exists())?;
        Some(
            self.twin(top)
                .join(root.strip_prefix(top).ok()?)
                .join("target"),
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
        if !self.mounted() {
            return;
        }
        if let Some(target) = Self::root_of(cmd).and_then(|root| self.target_for(&root)) {
            cmd.env("CARGO_TARGET_DIR", target);
        }
    }

    fn hdiutil(args: &[&OsStr]) -> Result<(), Error> {
        let out = Command::new(HDIUTIL)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .at("hdiutil")?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        Err(Error::Failed(format!(
            "hdiutil {}: {}",
            args[0].to_string_lossy(),
            said.lines().last().unwrap_or("failed")
        )))
    }

    pub fn attach(&self) -> Result<(), Error> {
        if self.mounted() {
            return Ok(());
        }
        if !self.image.is_file() {
            return Err(Error::Refused(format!("no {}", self.image.display())));
        }
        fs::create_dir_all(&self.mount).at(self.mount.display().to_string())?;
        let _ = Self::hdiutil(&["compact".as_ref(), self.image.as_os_str()]);
        Self::hdiutil(&[
            "attach".as_ref(),
            "-nobrowse".as_ref(),
            "-noautoopen".as_ref(),
            "-mountpoint".as_ref(),
            self.mount.as_os_str(),
            self.image.as_os_str(),
        ])
    }

    fn detach(&self) -> Result<(), Error> {
        Self::hdiutil(&["detach".as_ref(), self.mount.as_os_str()])
    }

    pub fn compact_again(&self) -> Result<(), Error> {
        self.detach()?;
        self.attach()
    }

    pub fn make(&self) -> Result<Vec<String>, Error> {
        let mut did = vec![];
        if !self.image.is_file() {
            let _ = self.image.parent().map(fs::create_dir_all);
            let made = [
                "create", "-type", "SPARSE", "-fs", "APFS", "-size", SIZE, "-volname", NAME,
            ]
            .map(OsStr::new);
            Self::hdiutil(&[made.as_slice(), &[self.image.as_os_str()]].concat())?;
            did.push(format!("made {}", self.image.display()));
        }
        if !self.mounted() {
            self.attach()?;
            did.push(format!("attached at {}", self.mount.display()));
        }
        if !self.mount.join(NO_LOG).is_file() {
            let put = |rel: &str| {
                fs::create_dir_all(self.mount.join(rel).parent().unwrap_or(&self.mount))
                    .and_then(|()| fs::write(self.mount.join(rel), ""))
            };
            put(NO_LOG)
                .and_then(|()| put(NO_INDEX))
                .at(self.mount.display().to_string())?;
            self.detach()?;
            self.attach()?;
            did.push("its fsevents log off".to_string());
        }
        Ok(did)
    }
}
