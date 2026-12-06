use crate::program::Program;
use crate::slow;
use crate::Error;
use icns::{IconFamily, IconType, PixelFormat};
use image::imageops::{resize, FilterType};
use std::cmp::Reverse;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

const NAME: &str = "PR Watch (Dev)";
const ID: &str = "local.pr-watch.dev-edition";
const OLD_ID: &str = "local.pr-watch.devboard";
const EXECUTABLE: &str = "PR Watch (Dev)";
const ICON: &[u8] = include_bytes!("../../assets/devboard-app-icon.png");

pub const ARGS: &str = "[--restart] [--open]";
pub const HELP: &str = "builds or updates /Applications/PR Watch (Dev).app from the newest shipped release tag (never main); --restart relaunches it, --open opens it.";

const TYPES: &[(IconType, u32)] = &[
    (IconType::RGBA32_16x16, 16),
    (IconType::RGBA32_16x16_2x, 32),
    (IconType::RGBA32_32x32, 32),
    (IconType::RGBA32_32x32_2x, 64),
    (IconType::RGBA32_128x128, 128),
    (IconType::RGBA32_128x128_2x, 256),
    (IconType::RGBA32_256x256, 256),
    (IconType::RGBA32_256x256_2x, 512),
    (IconType::RGBA32_512x512, 512),
    (IconType::RGBA32_512x512_2x, 1024),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Build,
    Open,
    Restart,
}

impl Mode {
    pub fn parse(args: &[String]) -> Result<Self, Error> {
        let mut mode = Mode::Build;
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
    fn release_tags(&self, tools: &Path) -> Result<Vec<String>, Error>;
    fn checkout_tag(&self, tools: &Path, worktree: &Path, tag: &str) -> Result<(), Error>;
    fn build_and_stage(
        &self,
        worktree: &Path,
        tools: &Path,
        tag: &str,
        apps: &Path,
    ) -> Result<PathBuf, Error>;
    fn open_app(&self, app: &Path) -> Result<(), Error>;
    fn restart_app(&self, app: &Path) -> Result<(), Error>;
    fn extra_cleanup_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

pub struct RealDevEdition;

impl DevEditionWorld for RealDevEdition {
    fn release_tags(&self, tools: &Path) -> Result<Vec<String>, Error> {
        let repo = DevEdition::repo(tools);
        let prw = DevEdition::prw_bin(&repo)?;
        let out = Command::new(&prw)
            .args(["update", "releases", "--json"])
            .env("PRW_RELEASE_DIR", &repo)
            .current_dir(&repo)
            .stdin(Stdio::null())
            .output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        if !stdout.trim().is_empty() {
            return DevEdition::parse_releases(&stdout);
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let why = if stderr.is_empty() {
            format!(
                "prw update releases exited {}",
                out.status.code().unwrap_or(1)
            )
        } else {
            stderr
        };
        Err(Error::Failed(why))
    }

    fn checkout_tag(&self, tools: &Path, worktree: &Path, tag: &str) -> Result<(), Error> {
        let repo = DevEdition::repo(tools);
        let repo_str = repo.to_string_lossy().into_owned();
        slow::ran(
            &[
                "git".into(),
                "-C".into(),
                repo_str.clone(),
                "fetch".into(),
                "origin".into(),
                "tag".into(),
                tag.to_string(),
                "--no-tags".into(),
            ],
            &repo,
            Duration::from_secs(60),
        )?;
        if worktree.join(".git").exists() {
            let wt = worktree.to_string_lossy().into_owned();
            slow::ran(
                &[
                    "git".into(),
                    "-C".into(),
                    wt.clone(),
                    "checkout".into(),
                    "--detach".into(),
                    tag.to_string(),
                ],
                worktree,
                Duration::from_secs(30),
            )?;
            slow::ran(
                &[
                    "git".into(),
                    "-C".into(),
                    wt,
                    "reset".into(),
                    "--hard".into(),
                    tag.to_string(),
                ],
                worktree,
                Duration::from_secs(30),
            )?;
        } else {
            if let Some(parent) = worktree.parent() {
                fs::create_dir_all(parent)?;
            }
            let _ = Command::new("git")
                .args(["-C", &repo_str, "worktree", "prune"])
                .status();
            let wt = worktree.to_string_lossy().into_owned();
            slow::ran(
                &[
                    "git".into(),
                    "-C".into(),
                    repo_str,
                    "worktree".into(),
                    "add".into(),
                    "--detach".into(),
                    wt,
                    tag.to_string(),
                ],
                &repo,
                Duration::from_secs(60),
            )?;
        }
        Ok(())
    }

    fn build_and_stage(
        &self,
        worktree: &Path,
        tools: &Path,
        tag: &str,
        apps: &Path,
    ) -> Result<PathBuf, Error> {
        let target_dir = worktree.join("target");
        let out = Command::new(Program::cargo())
            .args([
                "build",
                "--release",
                "--locked",
                "-p",
                "prw",
                "-p",
                "prw-host",
                "--features",
                "dev",
                "--manifest-path",
            ])
            .arg(worktree.join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &target_dir)
            .env("PRW_BUILT_FOR", tag)
            .current_dir(worktree)
            .output()?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(Error::Failed(if err.is_empty() {
                "cargo build --features dev failed".into()
            } else {
                err
            }));
        }
        DevEdition::assemble_bundle(worktree, tools, &target_dir.join("release"), tag, apps)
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

    fn extra_cleanup_dirs(&self) -> Vec<PathBuf> {
        DevEdition::user_apps().into_iter().collect()
    }
}

pub struct DevEdition;

impl DevEdition {
    fn repo(tools: &Path) -> PathBuf {
        tools.parent().unwrap_or(tools).to_path_buf()
    }

    pub fn worktree(tools: &Path) -> PathBuf {
        let repo = Self::repo(tools);
        repo.parent()
            .unwrap_or(&repo)
            .join("pr-watch-work.noindex/dev-edition")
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

    pub fn prw_bin_in(repo: &Path, apps: &Path, home: Option<&Path>) -> Result<PathBuf, Error> {
        let mut candidates = vec![
            repo.join("bin/prw"),
            repo.join("target/release/prw"),
            Self::app_path(apps).join("Contents/Resources/pr-watch/bin/prw"),
            apps.join("PR Watch.app/Contents/Resources/pr-watch/bin/prw"),
        ];
        if let Some(home) = home {
            candidates.push(home.join(".local/bin/prw"));
        }
        if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
            return Ok(found);
        }
        Err(Error::Failed(
            "could not find prw binary to query releases".into(),
        ))
    }

    fn prw_bin(repo: &Path) -> Result<PathBuf, Error> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        Self::prw_bin_in(repo, Path::new("/Applications"), home.as_deref())
    }

    fn parse_version(tag: &str) -> Option<[u64; 3]> {
        let mut parts = tag.strip_prefix('v')?.split('.');
        let mut nums = [0_u64; 3];
        for slot in &mut nums {
            *slot = parts.next()?.parse().ok()?;
        }
        parts.next().is_none().then_some(nums)
    }

    pub fn pick_tag(tags: &[String]) -> Result<String, Error> {
        let mut parsed: Vec<([u64; 3], &str)> = tags
            .iter()
            .filter_map(|t| Self::parse_version(t).map(|v| (v, t.as_str())))
            .collect();
        parsed.sort_by_key(|(v, _)| Reverse(*v));
        parsed
            .first()
            .map(|(_, t)| (*t).to_string())
            .ok_or_else(|| Error::Failed("no shipped release tag found".into()))
    }

    pub fn parse_releases(text: &str) -> Result<Vec<String>, Error> {
        let answer: serde_json::Value =
            serde_json::from_str(text).map_err(|e| Error::Failed(e.to_string()))?;
        if answer["ok"] == false {
            let why = answer["message"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("prw update releases failed");
            return Err(Error::Failed(why.to_string()));
        }
        let Some(items) = answer["releases"].as_array() else {
            return Err(Error::Failed("releases list is missing".into()));
        };
        Ok(items
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect())
    }

    pub fn newest_release(tools: &Path) -> Option<String> {
        let tags = RealDevEdition.release_tags(tools).ok()?;
        Self::pick_tag(&tags).ok()
    }

    pub fn has_update(tools: &Path, apps: &Path) -> bool {
        if !Self::app_path(apps).exists() {
            return false;
        }
        let Some(tag) = Self::newest_release(tools) else {
            return false;
        };
        Self::installed_version(apps).as_deref() != Some(tag.as_str())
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

    fn escaped(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    fn plist(short: &str, tools: &Path) -> String {
        let pairs = [
            ("CFBundleName", NAME),
            ("CFBundleDisplayName", NAME),
            ("CFBundleIdentifier", ID),
            ("CFBundleExecutable", EXECUTABLE),
            ("CFBundleIconFile", "AppIcon"),
            ("CFBundlePackageType", "APPL"),
            ("CFBundleShortVersionString", short),
            ("CFBundleVersion", short),
            ("LSMinimumSystemVersion", "13.0"),
            (
                "LSApplicationCategoryType",
                "public.app-category.developer-tools",
            ),
            ("NSHumanReadableCopyright", "Watches your pull requests."),
        ];
        let body: String = pairs.iter().fold(String::new(), |mut out, (k, v)| {
            let _ = writeln!(out, "  <key>{k}</key><string>{v}</string>");
            out
        });
        let tools_xml = Self::escaped(&tools.to_string_lossy());
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{body}  <key>LSUIElement</key><false/>\n  <key>NSHighResolutionCapable</key><true/>\n  <key>LSEnvironment</key><dict><key>PRW_DEV_TOOLS</key><string>{tools_xml}</string></dict>\n</dict>\n</plist>\n"
        )
    }

    fn icns() -> Result<Vec<u8>, Error> {
        static CACHED: OnceLock<Vec<u8>> = OnceLock::new();
        if let Some(bytes) = CACHED.get() {
            return Ok(bytes.clone());
        }
        let base = image::load_from_memory(ICON)
            .map_err(|e| Error::Failed(e.to_string()))?
            .to_rgba8();
        let mut family = IconFamily::new();
        for &(kind, px) in TYPES {
            let scaled = resize(&base, px, px, FilterType::Lanczos3);
            let pic = icns::Image::from_data(PixelFormat::RGBA, px, px, scaled.into_raw())?;
            family.add_icon_with_type(&pic, kind)?;
        }
        let mut out = Vec::new();
        family.write(&mut out)?;
        let _ = CACHED.set(out.clone());
        Ok(out)
    }

    fn copy_shipped_files(worktree: &Path, res: &Path) -> Result<(), Error> {
        let out = Command::new("git")
            .arg("-C")
            .arg(worktree)
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                "dashboard",
                "skills-prw",
                "support.json",
                "config.example.json",
                "CHANGELOG.md",
                "changelog",
            ])
            .output()?;
        if !out.status.success() {
            return Err(Error::Failed("git ls-files failed for dev edition".into()));
        }
        for raw in out.stdout.split(|&b| b == 0).filter(|s| !s.is_empty()) {
            let rel = String::from_utf8_lossy(raw);
            let keep = rel.starts_with("skills-prw/prw-tests/")
                || (!rel.contains("/tests/") && !rel.ends_with(".sh"));
            if !keep {
                continue;
            }
            let src = worktree.join(rel.as_ref());
            if !src.is_file() {
                continue;
            }
            let dst = res.join(rel.as_ref());
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&src, &dst)?;
        }
        Ok(())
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

    fn set_executable(path: &Path) -> Result<(), Error> {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms)?;
        Ok(())
    }

    fn assemble_bundle(
        worktree: &Path,
        tools: &Path,
        release_bin_dir: &Path,
        tag: &str,
        apps: &Path,
    ) -> Result<PathBuf, Error> {
        let final_app = Self::app_path(apps);
        let stage = apps.join(format!(".{NAME}.new.app"));
        let old = apps.join(format!(".{NAME}.old.app"));
        let _ = fs::remove_dir_all(&stage);
        let _ = fs::remove_dir_all(&old);
        let macos = stage.join("Contents/MacOS");
        let resources = stage.join("Contents/Resources");
        let prw_res = resources.join("pr-watch");
        let bin_dir = prw_res.join("bin");
        fs::create_dir_all(&macos)?;
        fs::create_dir_all(&bin_dir)?;

        let src_prw = release_bin_dir.join("prw");
        let src_host = release_bin_dir.join("pr-watch-session");
        let app_exe = macos.join(EXECUTABLE);
        let res_prw = bin_dir.join("prw");
        let res_host = bin_dir.join("pr-watch-session");
        fs::copy(&src_prw, &app_exe)?;
        fs::copy(&src_prw, &res_prw)?;
        fs::copy(&src_host, &res_host)?;
        Self::set_executable(&app_exe)?;
        Self::set_executable(&res_prw)?;
        Self::set_executable(&res_host)?;

        let short = tag.strip_prefix('v').unwrap_or(tag);
        fs::write(stage.join("Contents/Info.plist"), Self::plist(short, tools))?;
        fs::write(resources.join("AppIcon.icns"), Self::icns()?)?;
        Self::copy_shipped_files(worktree, &prw_res)?;
        fs::write(prw_res.join("VERSION"), format!("{tag}\n"))?;
        if let Some(upstream) = Self::upstream_of(&Self::repo(tools)) {
            fs::write(prw_res.join("UPSTREAM"), format!("{upstream}\n"))?;
        }

        for sign_target in [&res_prw, &res_host, &stage] {
            let status = Command::new("codesign")
                .args(["--force", "--sign", "-"])
                .arg(sign_target)
                .status()?;
            if !status.success() {
                return Err(Error::Failed(format!(
                    "codesign failed for {}",
                    sign_target.display()
                )));
            }
        }

        if final_app.exists() {
            fs::rename(&final_app, &old)?;
        }
        fs::rename(&stage, &final_app)?;
        let _ = fs::remove_dir_all(&old);
        Ok(final_app)
    }

    pub fn run_with(
        world: &dyn DevEditionWorld,
        tools: &Path,
        apps: &Path,
        mode: Mode,
    ) -> Result<String, Error> {
        let tags = world.release_tags(tools)?;
        let tag = Self::pick_tag(&tags)?;
        let app = Self::app_path(apps);
        let current = Self::installed_version(apps);
        let rebuilt = if current.as_deref() == Some(tag.as_str()) {
            false
        } else {
            let worktree = Self::worktree(tools);
            world.checkout_tag(tools, &worktree, &tag)?;
            let _ = world.build_and_stage(&worktree, tools, &tag, apps)?;
            Self::remove_old(apps);
            for dir in world.extra_cleanup_dirs() {
                Self::remove_old(&dir);
            }
            true
        };
        match mode {
            Mode::Open => world.open_app(&app)?,
            Mode::Restart => world.restart_app(&app)?,
            Mode::Build => {}
        }
        Ok(if rebuilt {
            format!("built {NAME} {tag}")
        } else {
            format!("{NAME} already at {tag}")
        })
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let mode = Mode::parse(args)?;
        Self::run_with(&RealDevEdition, tools, Path::new("/Applications"), mode)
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
