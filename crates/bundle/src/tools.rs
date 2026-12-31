use crate::{
    ArchivePacker, BuildEnv, BuildVersion, BundleError, CargoCall, CargoPlan, LeakCheck,
    ReleaseFiles,
};
use prw_types::System;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn remove_if_exists(path: &Path) -> Result<(), BundleError> {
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
    fn strip_debug(&mut self, path: &Path) -> Result<(), BundleError>;
    fn ditto(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError>;
    fn ditto_zip(&mut self, src: &Path, dst: &Path, keep_parent: bool) -> Result<(), BundleError>;
    fn pack_tar_gz(
        &mut self,
        stage_dir: &Path,
        top_name: &str,
        dst: &Path,
    ) -> Result<(), BundleError> {
        ArchivePacker::pack_tar_gz(stage_dir, top_name, dst)
    }
    fn pack_zip(
        &mut self,
        stage_dir: &Path,
        top_name: &str,
        dst: &Path,
    ) -> Result<(), BundleError> {
        ArchivePacker::pack_zip(stage_dir, top_name, dst)
    }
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
            .env("PRW_BUILT_FOR", &call.prw_built_for)
            .env("CARGO_TARGET_DIR", &call.cargo_target_dir);
        if !call.cflags.is_empty() {
            cmd.env("CFLAGS", &call.cflags);
        }
        if !call.cxxflags.is_empty() {
            cmd.env("CXXFLAGS", &call.cxxflags);
        }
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
        } else if call.system == System::Mac {
            Err(BundleError::Failed(
                "cargo failed (the lines above); both Mac targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin".to_string(),
            ))
        } else {
            Err(BundleError::Failed(
                "cargo failed (the lines above)".to_string(),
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

    fn strip_debug(&mut self, path: &Path) -> Result<(), BundleError> {
        let mut cmd = Command::new("strip");
        cmd.arg("-S").arg(path);
        Self::run_checked(&mut cmd, "strip")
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
