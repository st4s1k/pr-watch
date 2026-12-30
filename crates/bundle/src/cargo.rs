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
    pub fn for_request(
        request: &BuildRequest,
        repo_dir: &Path,
        env: &BuildEnv,
        built_for: &str,
    ) -> Result<Self, BundleError> {
        let cargo_home = env.cargo_home_dir();
        let rustup_home = env.rustup_home_dir();
        let target_dir = env.target_dir(repo_dir);

        let remaps = [
            format!("--remap-path-prefix={}=/pr-watch", repo_dir.display()),
            format!("--remap-path-prefix={}=/cargo", cargo_home.display()),
            format!("--remap-path-prefix={}=/rustup", rustup_home.display()),
        ];
        let remaps_joined = remaps.join(" ");
        let rustflags = match env.rustflags.as_deref().filter(|s| !s.is_empty()) {
            Some(prev) => format!("{prev} {remaps_joined}"),
            None => remaps_joined,
        };
        let cflags = if request.system == System::Windows {
            env.cflags.clone().unwrap_or_default()
        } else {
            let c_remaps = format!(
                "-ffile-prefix-map={}=/pr-watch -ffile-prefix-map={}=/cargo",
                repo_dir.display(),
                cargo_home.display()
            );
            match env.cflags.as_deref().filter(|s| !s.is_empty()) {
                Some(prev) => format!("{prev} {c_remaps}"),
                None => c_remaps,
            }
        };
        let cargo_encoded_rustflags = env
            .cargo_encoded_rustflags
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|prev| format!("{prev}\x1f{}\x1f{}\x1f{}", remaps[0], remaps[1], remaps[2]));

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
