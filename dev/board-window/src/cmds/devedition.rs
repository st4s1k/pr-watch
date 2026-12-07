use crate::cmds::devhome::DevHome;
use crate::Error;
use prw_adapters::github::GhCli;
use prw_core::branches::Branches;
use prw_updates::{download_verified, Edition, Release};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const NAME: &str = "PR Watch (Dev)";
const OLD_ID: &str = "local.pr-watch.devboard";
const EXECUTABLE: &str = "PR Watch (Dev)";

pub const ARGS: &str = "[--restart] [--open]";
pub const HELP: &str = "installs or updates /Applications/PR Watch (Dev).app from the newest release's dev DMG; --restart relaunches it, --open opens it.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Install,
    Open,
    Restart,
}

impl Mode {
    pub fn parse(args: &[String]) -> Result<Self, Error> {
        let mut mode = Mode::Install;
        for arg in args {
            match arg.as_str() {
                "--open" => mode = Mode::Open,
                "--restart" => mode = Mode::Restart,
                other => {
                    return Err(Error::Usage(format!(
                        "unknown option {other} (usage: prw-dev run dev-edition {ARGS})"
                    )));
                }
            }
        }
        Ok(mode)
    }
}

pub trait DevEditionWorld {
    fn upstream(&self, tools: &Path) -> Result<(String, String), Error>;
    fn install_dmg(&self, dmg: &Path, apps: &Path) -> Result<PathBuf, Error>;
    fn open_app(&self, app: &Path) -> Result<(), Error>;
    fn restart_app(&self, app: &Path) -> Result<(), Error>;
    fn dev_home(&self) -> DevHome;
    fn extra_cleanup_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

pub struct RealDevEdition;

impl DevEditionWorld for RealDevEdition {
    fn upstream(&self, tools: &Path) -> Result<(String, String), Error> {
        let place = DevEdition::upstream_of(&DevEdition::repo(tools))
            .ok_or_else(|| Error::Failed("this copy does not say where its releases are".into()))?;
        let Some((host, repo)) = place.split_once('/') else {
            return Err(Error::Failed(format!(
                "cannot read host and repo from {place}"
            )));
        };
        Ok((host.to_string(), repo.to_string()))
    }

    fn install_dmg(&self, dmg: &Path, apps: &Path) -> Result<PathBuf, Error> {
        DevEdition::install_from_dmg(dmg, apps)
    }

    fn open_app(&self, app: &Path) -> Result<(), Error> {
        let exe = app.join("Contents/MacOS").join(EXECUTABLE);
        if !exe.is_file() {
            return Err(Error::Failed(format!(
                "{} is not installed yet",
                app.display()
            )));
        }
        let status = Command::new("open").arg(app).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::Failed(format!("could not open {}", app.display())))
        }
    }

    fn restart_app(&self, app: &Path) -> Result<(), Error> {
        let own = i32::try_from(std::process::id()).unwrap_or(0);
        let table = crate::reader::procs::ps().unwrap_or_default();
        let (is_self, others) = DevEdition::restart_targets(&table, app, own);
        for &pid in &others {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        if !is_self && !others.is_empty() {
            for _ in 0..20 {
                let table = crate::reader::procs::ps().unwrap_or_default();
                if DevEdition::restart_targets(&table, app, own).1.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if is_self {
            let exe = app.join("Contents/MacOS").join(EXECUTABLE);
            if !exe.is_file() {
                return Err(Error::Failed(format!(
                    "{} is not installed yet",
                    app.display()
                )));
            }
            let status = Command::new("open").arg("-n").arg(app).status()?;
            if status.success() {
                Ok(())
            } else {
                Err(Error::Failed(format!("could not open {}", app.display())))
            }
        } else {
            self.open_app(app)
        }
    }

    fn dev_home(&self) -> DevHome {
        DevHome::mac()
    }

    fn extra_cleanup_dirs(&self) -> Vec<PathBuf> {
        DevEdition::user_apps().into_iter().collect()
    }
}

pub struct DevEdition;

impl DevEdition {
    fn repo(tools: &Path) -> PathBuf {
        tools.parent().unwrap_or(tools).to_path_buf()
    }

    pub fn app_path(apps: &Path) -> PathBuf {
        apps.join(format!("{NAME}.app"))
    }

    pub fn installed_version(apps: &Path) -> Option<String> {
        let file = Self::app_path(apps).join("Contents/Resources/pr-watch/VERSION");
        let text = fs::read_to_string(file).ok()?;
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }

    pub fn restart_targets(
        table: &[crate::reader::procs::Proc],
        app: &Path,
        own_pid: i32,
    ) -> (bool, Vec<i32>) {
        let target = app
            .join("Contents/MacOS")
            .join(EXECUTABLE)
            .to_string_lossy()
            .into_owned();
        let matching: Vec<i32> = table
            .iter()
            .filter(|row| row.command.contains(&target))
            .filter_map(|row| row.pid.parse().ok())
            .collect();
        let is_self = matching.contains(&own_pid);
        let others = matching.into_iter().filter(|&pid| pid != own_pid).collect();
        (is_self, others)
    }

    fn user_apps() -> Option<PathBuf> {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"))
    }

    fn remove_old(dir: &Path) {
        for name in ["PR Watch (Devboard).app", "Devboard.dmg"] {
            let path = dir.join(name);
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else if path.exists() {
                let _ = fs::remove_file(&path);
            }
        }
        let legacy = dir.join("Devboard.app");
        if fs::read_to_string(legacy.join("Contents/Info.plist")).is_ok_and(|p| p.contains(OLD_ID))
        {
            let _ = fs::remove_dir_all(&legacy);
        }
    }

    fn upstream_of(repo: &Path) -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["remote", "get-url", "origin"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let trimmed = raw.strip_suffix(".git").unwrap_or(&raw);
        let parsed = if let Some(rest) = trimmed
            .strip_prefix("https://")
            .or_else(|| trimmed.strip_prefix("http://"))
        {
            rest.to_string()
        } else {
            let no_user = trimmed.strip_prefix("ssh://").unwrap_or(trimmed);
            let no_git = no_user.strip_prefix("git@").unwrap_or(no_user);
            no_git.replacen(':', "/", 1)
        };
        (parsed.matches('/').count() == 2).then_some(parsed)
    }

    pub fn install_from_dmg(dmg: &Path, apps: &Path) -> Result<PathBuf, Error> {
        let mount = apps.join(format!(".{NAME}.mount.{}", std::process::id()));
        let _ = fs::remove_dir_all(&mount);
        fs::create_dir_all(&mount)?;
        let attach = Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
            .arg(&mount)
            .arg(dmg)
            .output()?;
        if !attach.status.success() {
            let _ = fs::remove_dir_all(&mount);
            let err = String::from_utf8_lossy(&attach.stderr).trim().to_string();
            return Err(Error::Failed(if err.is_empty() {
                format!("hdiutil attach failed for {}", dmg.display())
            } else {
                err
            }));
        }
        let copied = Self::copy_from_mount(&mount, apps);
        let _ = Command::new("hdiutil")
            .args(["detach", "-quiet"])
            .arg(&mount)
            .status();
        let _ = fs::remove_dir_all(&mount);
        copied
    }

    fn copy_from_mount(mount: &Path, apps: &Path) -> Result<PathBuf, Error> {
        let src = mount.join(format!("{NAME}.app"));
        if !src.is_dir() {
            return Err(Error::Failed(format!("the DMG holds no {NAME}.app")));
        }
        let final_app = Self::app_path(apps);
        let stage = apps.join(format!(".{NAME}.new.app"));
        let old = apps.join(format!(".{NAME}.old.app"));
        let _ = fs::remove_dir_all(&stage);
        let _ = fs::remove_dir_all(&old);
        let status = Command::new("ditto").arg(&src).arg(&stage).status()?;
        if !status.success() {
            let _ = fs::remove_dir_all(&stage);
            return Err(Error::Failed(format!(
                "could not copy {NAME}.app from the DMG"
            )));
        }
        if final_app.exists() {
            fs::rename(&final_app, &old)?;
        }
        if let Err(why) = fs::rename(&stage, &final_app) {
            if old.exists() {
                let _ = fs::rename(&old, &final_app);
            }
            return Err(why.into());
        }
        let _ = fs::remove_dir_all(&old);
        Ok(final_app)
    }

    pub fn run_with(
        branches: &dyn Branches,
        world: &dyn DevEditionWorld,
        tools: &Path,
        apps: &Path,
        mode: Mode,
    ) -> Result<String, Error> {
        let (host, repo) = world.upstream(tools)?;
        let entries =
            Release::list(branches, &host, &repo).map_err(|why| Error::Failed(why.to_string()))?;
        let release = match Release::dmg(&entries, Edition::Dev) {
            Ok(release) => release,
            Err(Some(tag)) => {
                return Err(Error::Failed(format!(
                    "release {tag} has no developer edition DMG"
                )));
            }
            Err(None) => {
                return Err(Error::Failed("no shipped release tag found".into()));
            }
        };
        let app = Self::app_path(apps);
        let current = Self::installed_version(apps);
        let installed = if current.as_deref() == Some(release.version.as_str()) {
            false
        } else {
            let work = apps.join(format!(".{NAME}.download.{}", std::process::id()));
            let _ = fs::remove_dir_all(&work);
            fs::create_dir_all(&work)?;
            let outcome = (|| {
                let dmg = download_verified(
                    branches,
                    &host,
                    &repo,
                    &release.version,
                    &release.archive,
                    &release.sha,
                    &work,
                )
                .map_err(|why| Error::Failed(why.why))?;
                world.install_dmg(&dmg, apps)
            })();
            let _ = fs::remove_dir_all(&work);
            let _ = outcome?;
            Self::remove_old(apps);
            for dir in world.extra_cleanup_dirs() {
                Self::remove_old(&dir);
            }
            true
        };
        world.dev_home().save_tools(tools)?;
        match mode {
            Mode::Open => world.open_app(&app)?,
            Mode::Restart => world.restart_app(&app)?,
            Mode::Install => {}
        }
        Ok(if installed {
            format!("installed {NAME} {}", release.version)
        } else {
            format!("{NAME} already at {}", release.version)
        })
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let mode = Mode::parse(args)?;
        let gh = GhCli::find().map_err(|why| Error::Failed(why.to_string()))?;
        Self::run_with(
            &gh,
            &RealDevEdition,
            tools,
            Path::new("/Applications"),
            mode,
        )
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        match Self::run(tools, args) {
            Ok(said) => {
                if !said.is_empty() {
                    println!("{said}");
                }
                0
            }
            Err(why) => {
                eprintln!("{why}");
                why.exit_code()
            }
        }
    }
}
