use crate::{
    BuildEnv, BuildRequest, BuildVersion, BundleError, CargoCall, CargoPlan, InfoPlist, LeakCheck,
    Outputs, ReleaseFiles,
};
use prw_types::hostpath::HostPath;
use prw_types::safefile::SafeFile;
use prw_types::System;
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static WORK_COUNTER: AtomicUsize = AtomicUsize::new(0);

const BUNDLE_BINARIES: [&str; 4] = [
    "pr-watch-app",
    "pr-watch",
    "ticket-workflow",
    "pr-watch-session",
];
const TOOL_BINARIES: [&str; 3] = ["pr-watch", "ticket-workflow", "pr-watch-session"];
const STANDALONE_TOOLS: [&str; 2] = ["pr-watch", "ticket-workflow"];

pub struct Upstream;

impl Upstream {
    pub fn parse_remote(url: &str) -> Option<String> {
        let trimmed = url.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('/')
            || HostPath::is_whole(System::current(), trimmed)
            || HostPath::from_file_uri(System::current(), trimmed).is_some()
        {
            return None;
        }
        let without_scheme = trimmed
            .strip_prefix("https://")
            .or_else(|| trimmed.strip_prefix("http://"))
            .or_else(|| trimmed.strip_prefix("ssh://"))
            .unwrap_or(trimmed);
        let without_user = without_scheme
            .strip_prefix("git@")
            .unwrap_or(without_scheme);
        let (host, rest) = if let Some((h, r)) = without_user.split_once('/') {
            if let Some((colon_h, colon_r)) = h.split_once(':') {
                if colon_r.is_empty() {
                    (h, r.to_string())
                } else {
                    (colon_h, format!("{colon_r}/{r}"))
                }
            } else {
                (h, r.to_string())
            }
        } else {
            return None;
        };
        let host = host.split(':').next().unwrap_or(host);
        let slug = rest.strip_suffix(".git").unwrap_or(&rest);
        let slug = slug.trim_matches('/');
        let mut parts = slug.split('/');
        let owner = parts.next().filter(|s| !s.is_empty())?;
        let repo = parts.next().filter(|s| !s.is_empty())?;
        if parts.next().is_some() || host.is_empty() {
            return None;
        }
        Some(format!("{host}/{owner}/{repo}"))
    }
}

struct WorkDir {
    path: PathBuf,
}

impl WorkDir {
    fn create_in(base: &Path) -> Result<Self, BundleError> {
        let pid = std::process::id();
        for _ in 0..64 {
            let n = WORK_COUNTER.fetch_add(1, Ordering::SeqCst);
            let candidate = base.join(format!("pr-watch-app.{pid}-{n}"));
            match fs::create_dir(&candidate) {
                Ok(()) => return Ok(Self { path: candidate }),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => {
                    return Err(BundleError::Failed(format!(
                        "create {}: {err}",
                        candidate.display()
                    )));
                }
            }
        }
        Err(BundleError::Failed(
            "could not create a temporary build folder".to_string(),
        ))
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

fn remove_if_exists(path: &Path) -> Result<(), BundleError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => if meta.file_type().is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
        .map_err(|err| BundleError::Failed(format!("remove {}: {err}", path.display()))),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(BundleError::Failed(format!(
            "stat {}: {err}",
            path.display()
        ))),
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("warning: remove {}: {err}", self.path.display());
            }
        }
    }
}

pub trait BundleTools {
    fn temp_dir(&self) -> PathBuf {
        std::env::temp_dir()
    }
    fn find_cargo(&self, env: &BuildEnv) -> Result<PathBuf, BundleError>;
    fn run_cargo(&mut self, cargo: &Path, call: &CargoCall) -> Result<(), BundleError>;
    fn ensure_macos(&self) -> Result<(), BundleError>;
    fn resolve_version(&self, explicit: Option<&str>, repo_dir: &Path) -> BuildVersion;
    fn built_for(&self, repo_dir: &Path, linked: bool) -> String;
    fn release_files(&self, repo_dir: &Path) -> Result<ReleaseFiles, BundleError>;
    fn origin_url(&self, repo_dir: &Path) -> Option<String>;
    fn leak_check(&self) -> LeakCheck;
    fn lipo(&mut self, inputs: &[PathBuf], output: &Path) -> Result<(), BundleError>;
    fn ditto(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError>;
    fn ditto_zip(&mut self, src: &Path, dst: &Path, keep_parent: bool) -> Result<(), BundleError>;
    fn plutil_lint(&mut self, plist: &Path) -> Result<(), BundleError>;
    fn draw_icon(&mut self, app_bin: &Path, icns: &Path) -> Result<(), BundleError>;
    fn codesign_adhoc(&mut self, targets: &[PathBuf]) -> Result<(), BundleError>;
    fn codesign_verify(&mut self, app: &Path) -> Result<(), BundleError>;
    fn hdiutil_create(
        &mut self,
        volname: &str,
        src_folder: &Path,
        dmg: &Path,
    ) -> Result<(), BundleError>;
    fn hdiutil_verify(&mut self, dmg: &Path) -> Result<(), BundleError>;
    fn symlink(&mut self, target: &Path, link: &Path) -> Result<(), BundleError>;
    fn set_executable(&mut self, path: &Path) -> Result<(), BundleError>;
    fn say(&mut self, message: &str);
}

pub struct RealTools;

impl RealTools {
    fn is_executable(path: &Path) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::metadata(path)
                .is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        }
        #[cfg(not(unix))]
        {
            path.is_file()
        }
    }

    fn run_checked(cmd: &mut Command, label: &str) -> Result<(), BundleError> {
        let status = cmd
            .status()
            .map_err(|err| BundleError::Failed(format!("{label}: {err}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(BundleError::Failed(format!(
                "{label} failed with status {status}"
            )))
        }
    }
}

impl BundleTools for RealTools {
    fn find_cargo(&self, env: &BuildEnv) -> Result<PathBuf, BundleError> {
        if let Some(raw) = std::env::var_os("CARGO").filter(|val| !val.is_empty()) {
            let path = PathBuf::from(raw);
            if Self::is_executable(&path) {
                return Ok(path);
            }
            return Err(BundleError::Failed(
                "no cargo: install Rust from https://rustup.rs".to_string(),
            ));
        }
        if let Some(path_var) = std::env::var_os("PATH") {
            let bin_name = if cfg!(windows) { "cargo.exe" } else { "cargo" };
            for dir in std::env::split_paths(&path_var) {
                let candidate = dir.join(bin_name);
                if Self::is_executable(&candidate) {
                    return Ok(candidate);
                }
            }
        }
        let fallback =
            env.home
                .join(".cargo/bin")
                .join(if cfg!(windows) { "cargo.exe" } else { "cargo" });
        if Self::is_executable(&fallback) {
            return Ok(fallback);
        }
        Err(BundleError::Failed(
            "no cargo: install Rust from https://rustup.rs".to_string(),
        ))
    }

    fn run_cargo(&mut self, cargo: &Path, call: &CargoCall) -> Result<(), BundleError> {
        let mut cmd = Command::new(cargo);
        cmd.args(&call.args)
            .env("RUSTFLAGS", &call.rustflags)
            .env("CFLAGS", &call.cflags)
            .env("PRW_BUILT_FOR", &call.prw_built_for)
            .env("CARGO_TARGET_DIR", &call.cargo_target_dir);
        if let Some(encoded) = &call.cargo_encoded_rustflags {
            cmd.env("CARGO_ENCODED_RUSTFLAGS", encoded);
        }
        let status = cmd.status().map_err(|err| {
            BundleError::Failed(format!(
                "cargo could not start ({}): {err}",
                cargo.display()
            ))
        })?;
        if status.success() {
            Ok(())
        } else {
            Err(BundleError::Failed(
                "cargo failed (the lines above); both Mac targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin".to_string(),
            ))
        }
    }

    fn ensure_macos(&self) -> Result<(), BundleError> {
        #[cfg(target_os = "macos")]
        {
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err(BundleError::Failed(
                "building a macOS app bundle requires macOS".to_string(),
            ))
        }
    }

    fn resolve_version(&self, explicit: Option<&str>, repo_dir: &Path) -> BuildVersion {
        BuildVersion::resolve(explicit, repo_dir)
    }

    fn built_for(&self, repo_dir: &Path, linked: bool) -> String {
        CargoPlan::built_for(repo_dir, linked)
    }

    fn release_files(&self, repo_dir: &Path) -> Result<ReleaseFiles, BundleError> {
        ReleaseFiles::in_repo(repo_dir)
    }

    fn origin_url(&self, repo_dir: &Path) -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["remote", "get-url", "origin"])
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!url.is_empty()).then_some(url)
    }

    fn leak_check(&self) -> LeakCheck {
        LeakCheck::for_process()
    }

    fn lipo(&mut self, inputs: &[PathBuf], output: &Path) -> Result<(), BundleError> {
        let mut cmd = Command::new("lipo");
        cmd.arg("-create").arg("-output").arg(output).args(inputs);
        Self::run_checked(&mut cmd, "lipo")
    }

    fn ditto(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError> {
        let mut cmd = Command::new("ditto");
        cmd.arg(src).arg(dst);
        Self::run_checked(&mut cmd, "ditto")
    }

    fn ditto_zip(&mut self, src: &Path, dst: &Path, keep_parent: bool) -> Result<(), BundleError> {
        let mut cmd = Command::new("ditto");
        cmd.args(["-c", "-k"]);
        if keep_parent {
            cmd.args(["--norsrc", "--noextattr", "--keepParent"]);
        }
        cmd.arg(src).arg(dst);
        Self::run_checked(&mut cmd, "ditto")
    }

    fn plutil_lint(&mut self, plist: &Path) -> Result<(), BundleError> {
        let mut cmd = Command::new("plutil");
        cmd.args(["-lint", "-s"]).arg(plist);
        Self::run_checked(&mut cmd, "plutil")
    }

    fn draw_icon(&mut self, app_bin: &Path, icns: &Path) -> Result<(), BundleError> {
        let status = Command::new(app_bin)
            .args(["window", "icon"])
            .arg(icns)
            .status()
            .map_err(|err| {
                BundleError::Failed(format!("pr-watch-app could not draw the app icon: {err}"))
            })?;
        if status.success() {
            Ok(())
        } else {
            Err(BundleError::Failed(format!(
                "pr-watch-app could not draw the app icon (status {status})"
            )))
        }
    }

    fn codesign_adhoc(&mut self, targets: &[PathBuf]) -> Result<(), BundleError> {
        let mut cmd = Command::new("codesign");
        cmd.args(["--force", "--sign", "-"]).args(targets);
        Self::run_checked(&mut cmd, "codesign")
    }

    fn codesign_verify(&mut self, app: &Path) -> Result<(), BundleError> {
        let mut cmd = Command::new("codesign");
        cmd.args(["--verify", "--strict"]).arg(app);
        Self::run_checked(&mut cmd, "codesign --verify")
    }

    fn hdiutil_create(
        &mut self,
        volname: &str,
        src_folder: &Path,
        dmg: &Path,
    ) -> Result<(), BundleError> {
        let mut cmd = Command::new("hdiutil");
        cmd.args(["create", "-quiet", "-volname", volname, "-srcfolder"])
            .arg(src_folder)
            .args([
                "-fs",
                "HFS+",
                "-format",
                "UDZO",
                "-imagekey",
                "zlib-level=9",
                "-ov",
            ])
            .arg(dmg);
        Self::run_checked(&mut cmd, "hdiutil create")
    }

    fn hdiutil_verify(&mut self, dmg: &Path) -> Result<(), BundleError> {
        let status = Command::new("hdiutil")
            .arg("verify")
            .arg(dmg)
            .stdout(Stdio::null())
            .status()
            .map_err(|err| BundleError::Failed(format!("hdiutil verify: {err}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(BundleError::Failed(format!(
                "hdiutil verify failed with status {status}"
            )))
        }
    }

    #[cfg(unix)]
    fn symlink(&mut self, target: &Path, link: &Path) -> Result<(), BundleError> {
        remove_if_exists(link)?;
        std::os::unix::fs::symlink(target, link)
            .map_err(|err| BundleError::Failed(format!("symlink {}: {err}", link.display())))
    }

    #[cfg(not(unix))]
    fn symlink(&mut self, _target: &Path, _link: &Path) -> Result<(), BundleError> {
        Err(BundleError::Failed(
            "symlinks require a Unix platform".to_string(),
        ))
    }

    #[cfg(unix)]
    fn set_executable(&mut self, path: &Path) -> Result<(), BundleError> {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .map_err(|err| BundleError::Failed(format!("chmod {}: {err}", path.display())))
    }

    #[cfg(not(unix))]
    fn set_executable(&mut self, _path: &Path) -> Result<(), BundleError> {
        Ok(())
    }

    fn say(&mut self, message: &str) {
        println!("• {message}");
    }
}

pub struct Bundler<T> {
    tools: T,
}

impl<T: BundleTools> Bundler<T> {
    pub fn new(tools: T) -> Self {
        Self { tools }
    }

    pub fn into_tools(self) -> T {
        self.tools
    }

    fn remove_if_exists(path: &Path) -> Result<(), BundleError> {
        remove_if_exists(path)
    }

    fn copy_file(src: &Path, dst: &Path) -> Result<(), BundleError> {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                BundleError::Failed(format!("create {}: {err}", parent.display()))
            })?;
        }
        fs::copy(src, dst).map_err(|err| {
            BundleError::Failed(format!(
                "copy {} to {}: {err}",
                src.display(),
                dst.display()
            ))
        })?;
        Ok(())
    }

    fn install_executable(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError> {
        Self::copy_file(src, dst)?;
        self.tools.set_executable(dst)
    }

    fn sha256_file(path: &Path) -> Result<String, BundleError> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut file = File::open(path)
            .map_err(|err| BundleError::Failed(format!("read {}: {err}", path.display())))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|err| BundleError::Failed(format!("read {}: {err}", path.display())))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for byte in digest {
            hex.push(HEX[(byte >> 4) as usize] as char);
            hex.push(HEX[(byte & 0x0f) as usize] as char);
        }
        Ok(hex)
    }

    fn write_checksum(file_path: &Path, sha_path: &Path) -> Result<String, BundleError> {
        let hash = Self::sha256_file(file_path)?;
        let file_name = file_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                BundleError::Failed(format!("invalid file name: {}", file_path.display()))
            })?;
        let line = Outputs::checksum_line(&hash, file_name);
        SafeFile::write(sha_path, line.as_bytes())
            .map_err(|err| BundleError::Failed(format!("write {}: {err}", sha_path.display())))?;
        Ok(hash)
    }

    fn join_binaries(
        &mut self,
        request: &BuildRequest,
        target_dir: &Path,
        work: &Path,
    ) -> Result<(), BundleError> {
        let archs = request.resolved_archs()?;
        for name in BUNDLE_BINARIES {
            let mut built = Vec::with_capacity(archs.len());
            for arch in &archs {
                let release_dir = target_dir.join(arch.triple()).join("release");
                built.push(release_dir.join(name));
                if request.edition.ships_standalone_tools() && STANDALONE_TOOLS.contains(&name) {
                    let dsym_src = release_dir.join(format!("{name}.dSYM"));
                    if dsym_src.is_dir() {
                        let dsym_parent = work.join(format!("dSYM-{name}")).join(arch.name());
                        fs::create_dir_all(&dsym_parent).map_err(|err| {
                            BundleError::Failed(format!("create {}: {err}", dsym_parent.display()))
                        })?;
                        let dsym_dst = dsym_parent.join(format!("{name}.dSYM"));
                        self.tools.ditto(&dsym_src, &dsym_dst)?;
                        let relocations = dsym_dst.join("Contents/Resources/Relocations");
                        Self::remove_if_exists(&relocations)?;
                    }
                }
            }
            let dest = work.join(name);
            if built.len() == 1 {
                Self::copy_file(&built[0], &dest)?;
            } else {
                self.tools.lipo(&built, &dest)?;
            }
        }
        Ok(())
    }

    fn populate_resources(
        &mut self,
        repo_dir: &Path,
        env: &BuildEnv,
        version: &BuildVersion,
        work: &Path,
        app: &Path,
    ) -> Result<(), BundleError> {
        let res = app.join("Contents/Resources/pr-watch");
        let res_bin = res.join("bin");
        fs::create_dir_all(&res_bin)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", res_bin.display())))?;

        let files = self.tools.release_files(repo_dir)?;
        for rel in files.paths() {
            Self::copy_file(&repo_dir.join(rel), &res.join(rel))?;
        }
        for tool in TOOL_BINARIES {
            self.install_executable(&work.join(tool), &res_bin.join(tool))?;
        }
        self.tools
            .symlink(Path::new("ticket-workflow"), &res_bin.join("prw"))?;
        SafeFile::write(
            &res.join("VERSION"),
            format!("{}\n", version.full).as_bytes(),
        )
        .map_err(|err| BundleError::Failed(format!("write VERSION: {err}")))?;

        let upstream = env
            .pr_watch_upstream
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.tools
                    .origin_url(repo_dir)
                    .and_then(|url| Upstream::parse_remote(&url))
            });
        if let Some(upstream) = upstream {
            SafeFile::write(&res.join("UPSTREAM"), format!("{upstream}\n").as_bytes())
                .map_err(|err| BundleError::Failed(format!("write UPSTREAM: {err}")))?;
        } else {
            self.tools.say(
                "no GitHub origin remote: this app cannot look for updates (set PR_WATCH_UPSTREAM=host/owner/repo)",
            );
        }
        Ok(())
    }

    fn populate_link_bins(&mut self, repo_dir: &Path, work: &Path) -> Result<(), BundleError> {
        let repo_bin = repo_dir.join("bin");
        fs::create_dir_all(&repo_bin)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", repo_bin.display())))?;
        for tool in TOOL_BINARIES {
            self.install_executable(&work.join(tool), &repo_bin.join(tool))?;
        }
        self.tools
            .symlink(Path::new("ticket-workflow"), &repo_bin.join("prw"))
    }

    fn swap_linked_app(&mut self, link: &Path, title: &str, app: &Path) -> Result<(), BundleError> {
        let parent = link.parent().unwrap_or_else(|| Path::new("."));
        let stage = parent.join(format!(".{title}.new.app"));
        let old = parent.join(format!(".{title}.old.app"));
        fs::create_dir_all(parent)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", parent.display())))?;
        Self::remove_if_exists(&stage)?;
        Self::remove_if_exists(&old)?;
        self.tools.ditto(app, &stage)?;
        match fs::symlink_metadata(link) {
            Ok(_) => {
                fs::rename(link, &old).map_err(|err| {
                    BundleError::Failed(format!("move {}: {err}", link.display()))
                })?;
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(BundleError::Failed(format!(
                    "stat {}: {err}",
                    link.display()
                )));
            }
        }
        fs::rename(&stage, link)
            .map_err(|err| BundleError::Failed(format!("move {}: {err}", stage.display())))?;
        Self::remove_if_exists(&old)?;
        self.tools.say(&format!("app: {}", link.display()));
        Ok(())
    }

    fn write_release_outputs(
        &mut self,
        request: &BuildRequest,
        repo_dir: &Path,
        version: &BuildVersion,
        work: &Path,
        app: &Path,
    ) -> Result<Option<String>, BundleError> {
        let outputs = Outputs::for_request(request, version, repo_dir);
        let out = request.out_dir(repo_dir);
        fs::create_dir_all(&out)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", out.display())))?;
        Self::remove_if_exists(&outputs.app)?;
        self.tools.ditto(app, &outputs.app)?;

        let archs_text = request
            .resolved_archs()?
            .into_iter()
            .map(crate::Arch::name)
            .collect::<Vec<_>>()
            .join(" ");
        self.tools.say(&format!(
            "app: {} ({}, {})",
            outputs.app.display(),
            version.full,
            archs_text
        ));

        if request.edition.ships_standalone_tools() {
            for (tool, artifact) in STANDALONE_TOOLS.into_iter().zip(&outputs.tools) {
                Self::remove_if_exists(&artifact.binary)?;
                Self::remove_if_exists(&artifact.sha256)?;
                Self::remove_if_exists(&artifact.dsym_zip)?;
                let src_bin = outputs
                    .app
                    .join("Contents/Resources/pr-watch/bin")
                    .join(tool);
                self.install_executable(&src_bin, &artifact.binary)?;
                Self::write_checksum(&artifact.binary, &artifact.sha256)?;
                self.tools
                    .say(&format!("{tool}: {}", artifact.binary.display()));
                let dsym_dir = work.join(format!("dSYM-{tool}"));
                if dsym_dir.is_dir() {
                    self.tools.ditto_zip(&dsym_dir, &artifact.dsym_zip, false)?;
                    self.tools
                        .say(&format!("symbols: {}", artifact.dsym_zip.display()));
                }
            }
        }

        let Some(zip_path) = outputs.zip.as_deref() else {
            return Ok(None);
        };
        let Some(zip_sha) = outputs.zip_sha256.as_deref() else {
            return Ok(None);
        };
        Self::remove_if_exists(zip_path)?;
        Self::remove_if_exists(zip_sha)?;
        self.tools.ditto_zip(&outputs.app, zip_path, true)?;
        Self::write_checksum(zip_path, zip_sha)?;
        self.tools.say(&format!("zip: {}", zip_path.display()));

        if !request.wants_dmg() {
            return Ok(None);
        }
        let Some(dmg_path) = outputs.dmg.as_deref() else {
            return Ok(None);
        };
        let Some(dmg_sha) = outputs.dmg_sha256.as_deref() else {
            return Ok(None);
        };

        let dmg_stage = work.join("dmg");
        fs::create_dir_all(&dmg_stage)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", dmg_stage.display())))?;
        self.tools.ditto(
            app,
            &dmg_stage.join(format!("{}.app", request.edition.name())),
        )?;
        self.tools
            .symlink(Path::new("/Applications"), &dmg_stage.join("Applications"))?;
        Self::remove_if_exists(dmg_path)?;
        Self::remove_if_exists(dmg_sha)?;
        self.tools
            .hdiutil_create(request.edition.name(), &dmg_stage, dmg_path)?;
        if self.tools.hdiutil_verify(dmg_path).is_err() {
            let base = "the DMG is broken (hdiutil verify, the lines above): no app could open it";
            return match Self::remove_if_exists(dmg_path) {
                Ok(()) => Err(BundleError::Failed(base.to_string())),
                Err(rm_err) => Err(BundleError::Failed(format!(
                    "{base}; also failed to {rm_err}"
                ))),
            };
        }
        let dmg_hash = Self::write_checksum(dmg_path, dmg_sha)?;
        self.tools.say(&format!("dmg: {}", dmg_path.display()));
        Ok(Some(dmg_hash))
    }

    pub fn run(
        &mut self,
        request: &BuildRequest,
        repo_dir: &Path,
        env: &BuildEnv,
    ) -> Result<Option<String>, BundleError> {
        let linked = request.link.is_some();
        let version = self
            .tools
            .resolve_version(request.version.as_deref(), repo_dir);
        let built_for = self.tools.built_for(repo_dir, linked);
        let plan = CargoPlan::for_request(request, repo_dir, env, &built_for)?;

        let cargo = self.tools.find_cargo(env)?;
        for call in &plan.calls {
            self.tools.run_cargo(&cargo, call)?;
        }
        if request.compile_only {
            return Ok(None);
        }
        self.tools.ensure_macos()?;

        let work = WorkDir::create_in(&self.tools.temp_dir())?;
        let title = request.title();
        let app_dir_name = format!("{title}.app");
        let app = work.path().join(&app_dir_name);
        fs::create_dir_all(app.join("Contents/MacOS"))
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", app.display())))?;
        fs::create_dir_all(app.join("Contents/Resources"))
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", app.display())))?;

        let target_dir = env.target_dir(repo_dir);
        self.join_binaries(request, &target_dir, work.path())?;

        self.install_executable(
            &work.path().join("pr-watch-app"),
            &app.join("Contents/MacOS").join(request.executable()),
        )?;

        let template_path = repo_dir.join("crates/window/assets/Info.plist.template");
        let template = fs::read_to_string(&template_path).map_err(|err| {
            BundleError::Failed(format!("read {}: {err}", template_path.display()))
        })?;
        let rendered = InfoPlist::render(&template, request, &version, repo_dir, env)?;
        let plist_path = app.join("Contents/Info.plist");
        SafeFile::write(&plist_path, rendered.as_bytes())
            .map_err(|err| BundleError::Failed(format!("write {}: {err}", plist_path.display())))?;
        self.tools.plutil_lint(&plist_path)?;

        self.tools.draw_icon(
            &work.path().join("pr-watch-app"),
            &app.join("Contents/Resources/AppIcon.icns"),
        )?;

        if linked {
            self.populate_link_bins(repo_dir, work.path())?;
        } else {
            self.populate_resources(repo_dir, env, &version, work.path(), &app)?;
            let checker = self.tools.leak_check();
            if let Some(hit) = checker.scan(work.path(), &app_dir_name)? {
                return Err(BundleError::Failed(hit.message()));
            }
        }

        let bin_dir = if linked {
            repo_dir.join("bin")
        } else {
            app.join("Contents/Resources/pr-watch/bin")
        };
        let sign_bins: Vec<PathBuf> = TOOL_BINARIES.into_iter().map(|b| bin_dir.join(b)).collect();
        self.tools.codesign_adhoc(&sign_bins)?;
        self.tools.codesign_adhoc(std::slice::from_ref(&app))?;
        self.tools.codesign_verify(&app)?;

        if let Some(link) = &request.link {
            self.swap_linked_app(link, &title, &app)?;
            return Ok(None);
        }

        self.write_release_outputs(request, repo_dir, &version, work.path(), &app)
    }
}
