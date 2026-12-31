use crate::{Arch, BuildRequest, BundleError};
use prw_types::System;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildEnv {
    pub home: PathBuf,
    pub cargo_home: Option<PathBuf>,
    pub rustup_home: Option<PathBuf>,
    pub cargo_target_dir: Option<PathBuf>,
    pub rustflags: Option<String>,
    pub cflags: Option<String>,
    pub cxxflags: Option<String>,
    pub cargo_encoded_rustflags: Option<String>,
    pub pr_watch_config: Option<PathBuf>,
    pub pr_watch_upstream: Option<String>,
}

impl BuildEnv {
    fn non_empty_var(key: &str) -> Option<String> {
        std::env::var(key).ok().filter(|val| !val.is_empty())
    }

    pub fn from_process() -> Self {
        let home = if cfg!(windows) {
            Self::non_empty_var("USERPROFILE").or_else(|| Self::non_empty_var("HOME"))
        } else {
            Self::non_empty_var("HOME").or_else(|| Self::non_empty_var("USERPROFILE"))
        }
        .map_or_else(PathBuf::new, PathBuf::from);
        Self {
            home,
            cargo_home: Self::non_empty_var("CARGO_HOME").map(PathBuf::from),
            rustup_home: Self::non_empty_var("RUSTUP_HOME").map(PathBuf::from),
            cargo_target_dir: Self::non_empty_var("CARGO_TARGET_DIR").map(PathBuf::from),
            rustflags: Self::non_empty_var("RUSTFLAGS"),
            cflags: Self::non_empty_var("CFLAGS"),
            cxxflags: Self::non_empty_var("CXXFLAGS"),
            cargo_encoded_rustflags: Self::non_empty_var("CARGO_ENCODED_RUSTFLAGS"),
            pr_watch_config: Self::non_empty_var("PR_WATCH_CONFIG").map(PathBuf::from),
            pr_watch_upstream: Self::non_empty_var("PR_WATCH_UPSTREAM"),
        }
    }

    pub fn cargo_home_dir(&self) -> PathBuf {
        self.cargo_home
            .clone()
            .unwrap_or_else(|| self.home.join(".cargo"))
    }

    pub fn rustup_home_dir(&self) -> PathBuf {
        self.rustup_home
            .clone()
            .unwrap_or_else(|| self.home.join(".rustup"))
    }

    pub fn target_dir(&self, repo_dir: &Path) -> PathBuf {
        self.cargo_target_dir
            .clone()
            .unwrap_or_else(|| repo_dir.join("target"))
    }

    pub fn custom_config(&self) -> Option<&Path> {
        let default = self.home.join(".pr-watch/config.json");
        self.pr_watch_config
            .as_deref()
            .filter(|cfg| !cfg.as_os_str().is_empty() && *cfg != default.as_path())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CargoCall {
    pub system: System,
    pub arch: Arch,
    pub args: Vec<String>,
    pub rustflags: String,
    pub cflags: String,
    pub cxxflags: String,
    pub cargo_encoded_rustflags: Option<String>,
    pub prw_built_for: String,
    pub cargo_target_dir: PathBuf,
}

impl CargoCall {
    pub fn triple(&self) -> &'static str {
        self.arch.triple_for(self.system)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CargoPlan {
    pub calls: Vec<CargoCall>,
}

impl CargoPlan {
    fn join_flags(prev: Option<&str>, extra: &str) -> String {
        match (prev.filter(|s| !s.is_empty()), extra.is_empty()) {
            (Some(prev), false) => format!("{prev} {extra}"),
            (Some(prev), true) => prev.to_string(),
            (None, false) => extra.to_string(),
            (None, true) => String::new(),
        }
    }

    fn is_remappable_prefix(path: &Path) -> bool {
        let text = path.to_string_lossy();
        !text.is_empty() && text != "/" && text != "\\"
    }

    fn push_windows_remap(args: &mut Vec<String>, path: &Path, to: &str) {
        let raw = path.display().to_string();
        if raw.is_empty() {
            return;
        }
        let backslash = raw.replace('/', "\\");
        let slash = raw.replace('\\', "/");
        for variant in [backslash, slash] {
            let flag = format!("--remap-path-prefix={variant}={to}");
            if !args.contains(&flag) {
                args.push(flag);
            }
        }
    }

    fn windows_trim_prefix(env: &BuildEnv, cargo_home: &Path) -> Option<String> {
        let chosen = if Self::is_remappable_prefix(&env.home) {
            env.home.as_path()
        } else if Self::is_remappable_prefix(cargo_home) {
            cargo_home
        } else {
            return None;
        };
        let normalized = chosen.display().to_string().replace('/', "\\");
        let trimmed = if normalized.len() > 3 {
            normalized.trim_end_matches('\\')
        } else {
            normalized.as_str()
        };
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }

    fn rust_args(
        system: System,
        repo_dir: &Path,
        env: &BuildEnv,
        cargo_home: &Path,
        rustup_home: &Path,
    ) -> Vec<String> {
        if system == System::Windows {
            let mut args = Vec::new();
            if Self::is_remappable_prefix(&env.home) {
                Self::push_windows_remap(&mut args, &env.home, "/home");
            }
            Self::push_windows_remap(&mut args, repo_dir, "/pr-watch");
            Self::push_windows_remap(&mut args, cargo_home, "/cargo");
            Self::push_windows_remap(&mut args, rustup_home, "/rustup");
            args.push("-C".to_string());
            args.push("link-arg=/PDBALTPATH:%_PDB%".to_string());
            args.push("-C".to_string());
            args.push("link-arg=/Brepro".to_string());
            args
        } else {
            vec![
                format!("--remap-path-prefix={}=/pr-watch", repo_dir.display()),
                format!("--remap-path-prefix={}=/cargo", cargo_home.display()),
                format!("--remap-path-prefix={}=/rustup", rustup_home.display()),
            ]
        }
    }

    fn c_extra_flags(system: System, repo_dir: &Path, env: &BuildEnv, cargo_home: &Path) -> String {
        if system == System::Windows {
            match Self::windows_trim_prefix(env, cargo_home) {
                Some(prefix) => format!("/d1trimfile:{prefix} /Brepro"),
                None => "/Brepro".to_string(),
            }
        } else {
            format!(
                "-ffile-prefix-map={}=/pr-watch -ffile-prefix-map={}=/cargo",
                repo_dir.display(),
                cargo_home.display()
            )
        }
    }

    pub fn for_request(
        request: &BuildRequest,
        repo_dir: &Path,
        env: &BuildEnv,
        built_for: &str,
    ) -> Result<Self, BundleError> {
        let cargo_home = env.cargo_home_dir();
        let rustup_home = env.rustup_home_dir();
        let target_dir = env.target_dir(repo_dir);

        let rust_args = Self::rust_args(request.system, repo_dir, env, &cargo_home, &rustup_home);
        let rust_extra = rust_args.join(" ");
        let rustflags = Self::join_flags(env.rustflags.as_deref(), &rust_extra);
        let cargo_encoded_rustflags = env
            .cargo_encoded_rustflags
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|prev| format!("{prev}\x1f{}", rust_args.join("\x1f")));

        let c_extra = Self::c_extra_flags(request.system, repo_dir, env, &cargo_home);
        let cflags = Self::join_flags(env.cflags.as_deref(), &c_extra);
        let cxxflags = Self::join_flags(env.cxxflags.as_deref(), &c_extra);

        let linked = request.link.is_some();
        let feature_args = request.edition.feature_args(linked);
        let manifest = repo_dir.join("Cargo.toml").display().to_string();

        let mut calls = Vec::new();
        for arch in request.resolved_archs()? {
            let mut args: Vec<String> = [
                "build",
                "--release",
                "--locked",
                "-p",
                "prw-app",
                "-p",
                "pr-watch",
                "-p",
                "ticket-workflow",
                "-p",
                "prw-host",
            ]
            .into_iter()
            .map(String::from)
            .collect();
            args.extend(feature_args.iter().map(|flag| (*flag).to_string()));
            args.extend([
                "--target".to_string(),
                arch.triple_for(request.system).to_string(),
                "--manifest-path".to_string(),
                manifest.clone(),
            ]);
            calls.push(CargoCall {
                system: request.system,
                arch,
                args,
                rustflags: rustflags.clone(),
                cflags: cflags.clone(),
                cxxflags: cxxflags.clone(),
                cargo_encoded_rustflags: cargo_encoded_rustflags.clone(),
                prw_built_for: built_for.to_string(),
                cargo_target_dir: target_dir.clone(),
            });
        }

        Ok(Self { calls })
    }

    pub fn built_for(repo_dir: &Path, linked: bool) -> String {
        if !linked {
            return String::new();
        }
        let Ok(out) = Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"])
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
        else {
            return String::new();
        };
        if !out.status.success() {
            return String::new();
        }
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }
}
