use prw_core::cli::Cli;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const OPTIONS: [&str; 3] = ["Auto", "Claude Code", "Antigravity"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatProvider {
    #[default]
    Auto,
    Claude,
    Agy,
}

impl ChatProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Claude => Cli::Claude.name(),
            Self::Agy => Cli::Agy.name(),
        }
    }

    pub fn from_label(label: &str) -> Self {
        if label == Cli::Agy.name() {
            Self::Agy
        } else if label == Cli::Claude.name() {
            Self::Claude
        } else {
            Self::Auto
        }
    }

    fn path(state_dir: &Path) -> PathBuf {
        state_dir.join("provider.json")
    }

    pub fn load(state_dir: &Path) -> Self {
        fs::read_to_string(Self::path(state_dir))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(self, state_dir: &Path) {
        let path = Self::path(state_dir);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let Ok(text) = serde_json::to_string(&self) else {
            return;
        };
        let temp = path.with_extension("json.tmp");
        if fs::write(&temp, format!("{text}\n")).is_ok() {
            let _ = fs::rename(&temp, &path);
        }
    }

    pub fn resolve(self, claude_has_room: bool, agy_has_room: bool) -> Cli {
        match self {
            Self::Claude => Cli::Claude,
            Self::Agy => Cli::Agy,
            Self::Auto => {
                if claude_has_room || !agy_has_room {
                    Cli::Claude
                } else {
                    Cli::Agy
                }
            }
        }
    }
}
