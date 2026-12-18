use crate::diskfull::DiskFull;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const VOLUME: &str = "/Volumes/prw-work";
const VOLUME_ENV: &str = "PR_WATCH_BUILDS_VOLUME";
pub const WORK_ROOT: &str = "pr-watch-work.noindex";
pub const NO_LOG: &str = ".fseventsd/no_log";
pub const NO_INDEX: &str = ".metadata_never_index";
pub const NOT_MOUNTED: &str =
    "builds volume prw-work not mounted: cargo builds on the main disk (prw-dev run setup builds)";

pub struct BuildsDisk {
    mount: PathBuf,
}

impl BuildsDisk {
    pub fn here() -> BuildsDisk {
        let mount = std::env::var_os(VOLUME_ENV)
            .filter(|v| !v.is_empty())
            .map_or_else(|| PathBuf::from(VOLUME), PathBuf::from);
        BuildsDisk { mount }
    }

    #[must_use]
    pub fn with_volume(mut self, path: impl Into<PathBuf>) -> Self {
        self.mount = path.into();
        self
    }

    pub fn work_root(&self) -> PathBuf {
        self.mount.join(WORK_ROOT)
    }

    pub fn reading() -> crate::loadreading::Reading {
        let builds = Self::here();
        let df_builds = builds.mounted().then(|| {
            prw_core::process::command_output("df", &["-k", &builds.mount().to_string_lossy()])
        });
        crate::loadreading::Reading::read_with(
            prw_core::process::command_output,
            df_builds,
            crate::live::load_limit(),
            |name| prw_core::cli::Cli::parse(name).is_some(),
        )
    }

    pub fn mount(&self) -> &Path {
        &self.mount
    }

    pub fn mounted(&self) -> bool {
        let device = |path: &Path| std::fs::metadata(path).map(|m| m.dev()).ok();
        let above = self.mount.parent().and_then(device);
        device(&self.mount).is_some_and(|own| above.is_some_and(|up| up != own))
    }

    pub fn free_gb(&self) -> Option<f64> {
        self.mounted().then(|| DiskFull::free_gb(&self.mount))
    }
}
