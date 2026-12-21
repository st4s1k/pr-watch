use std::path::{Path, PathBuf};

use prw_core::here;
pub use prw_types::System;

use crate::releases::Edition;

const LINUX_ENTRIES: &[&str] = &[
    "pr-watch-app",
    "bin",
    "dashboard",
    "skills-prw",
    "config.example.json",
    "CHANGELOG.md",
    "changelog",
    "VERSION",
    "UPSTREAM",
];

const WINDOWS_ENTRIES: &[&str] = &[
    "pr-watch-app.exe",
    "bin",
    "dashboard",
    "skills-prw",
    "config.example.json",
    "CHANGELOG.md",
    "changelog",
    "VERSION",
    "UPSTREAM",
];

pub(crate) trait UpdateSystem {
    fn for_app(app: Option<&Path>) -> Self;
    fn archive_name(self, edition: Edition, tag: &str) -> String;
    fn checked_step(self) -> &'static str;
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
        match self {
            Self::Mac => edition.zip_name(tag),
            Self::Linux => format!("PR-Watch-{tag}-linux-x86_64.tar.gz"),
            Self::Windows => format!("PR-Watch-{tag}-windows-x86_64.zip"),
        }
    }

    fn checked_step(self) -> &'static str {
        match self {
            Self::Mac => "downloaded, SHA-256 and signature checked",
            Self::Linux | Self::Windows => "downloaded, SHA-256 checked",
        }
    }

    fn old_dir(self, app: &Path) -> PathBuf {
        match self {
            Self::Mac => here::beside(app, "old.app"),
            Self::Linux | Self::Windows => here::beside(app, "old"),
        }
    }

    fn knows_top_entry(self, name: &str) -> bool {
        let entries = match self {
            Self::Mac => &[][..],
            Self::Linux => LINUX_ENTRIES,
            Self::Windows => WINDOWS_ENTRIES,
        };
        entries.contains(&name)
    }
}
