use std::path::{Path, PathBuf};

use prw_core::here;
pub use prw_types::System;

use crate::releases::Edition;

const SHARED_ENTRIES: &[&str] = &[
    "bin",
    "dashboard",
    "skills-prw",
    "config.example.json",
    "CHANGELOG.md",
    "changelog",
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "crates",
    "VERSION",
    "UPSTREAM",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Verified {
    pub(crate) checksum_sig: bool,
    pub(crate) app_team: bool,
}

pub(crate) trait UpdateSystem {
    fn for_app(app: Option<&Path>) -> Self;
    fn archive_name(self, edition: Edition, tag: &str) -> String;
    fn checked_step(self, verified: Verified) -> &'static str;
    fn old_dir(self, app: &Path) -> PathBuf;
    fn knows_top_entry(self, name: &str) -> bool;
}

impl UpdateSystem for System {
    fn for_app(app: Option<&Path>) -> Self {
        if app
            .and_then(Path::extension)
            .is_some_and(|ext| ext == "app")
        {
            Self::Mac
        } else {
            Self::current()
        }
    }

    fn archive_name(self, edition: Edition, tag: &str) -> String {
        let prefix = edition.prefix();
        match self {
            Self::Mac => edition.zip_name(tag),
            Self::Linux => format!("{prefix}-{tag}-linux-x86_64.tar.gz"),
            Self::Windows => format!("{prefix}-{tag}-windows-x86_64.zip"),
        }
    }

    fn checked_step(self, verified: Verified) -> &'static str {
        match (self, verified.checksum_sig, verified.app_team) {
            (Self::Mac, true, true) => {
                "downloaded, SHA-256, checksum signature, and app signature checked"
            }
            (Self::Mac, true, false) => {
                "downloaded, SHA-256, checksum signature, and ad-hoc code signature checked"
            }
            (Self::Mac, false, true) => "downloaded, SHA-256 and app signature checked",
            (Self::Mac, false, false) => {
                "downloaded, SHA-256 and ad-hoc code signature checked (no team)"
            }
            (Self::Linux | Self::Windows, true, _) => {
                "downloaded, SHA-256 and checksum signature checked"
            }
            (Self::Linux | Self::Windows, false, _) => "downloaded, SHA-256 checked",
        }
    }

    fn old_dir(self, app: &Path) -> PathBuf {
        match self {
            Self::Mac => here::beside(app, "old.app"),
            Self::Linux | Self::Windows => here::beside(app, "old"),
        }
    }

    fn knows_top_entry(self, name: &str) -> bool {
        let program = match self {
            Self::Mac => return false,
            Self::Linux => "pr-watch-app",
            Self::Windows => "pr-watch-app.exe",
        };
        name == program || SHARED_ENTRIES.contains(&name)
    }
}

#[cfg(all(test, unix))]
#[path = "tests/system.rs"]
mod tests;
