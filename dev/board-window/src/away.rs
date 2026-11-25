// The dev mode file (`~/.pr-watch/dev-mode.json`, which `prw-dev run mode` writes): whether the maintainer is away.
// The guard no longer refuses a quiz for it: hooks only stop damage (decisions/hooks-only-stop-damage-style-rules-are-no-hook.md).
use serde_json::Value;
use std::path::PathBuf;

/// The modes `prw-dev run mode` sets
pub const MODES: [&str; 2] = ["normal", "away"];

/// The file that says whether the maintainer is away
pub struct Away {
    pub file: PathBuf,
}

impl Away {
    /// `~/.pr-watch/dev-mode.json`, which `prw-dev run mode` writes
    pub fn here() -> Away {
        Away {
            file: PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".pr-watch/dev-mode.json"),
        }
    }

    /// The mode in the file when it is away, or night, remote or backpack from before the one away mode; None for normal
    /// (or the old off), no file or a file that is not JSON
    pub fn mode(&self) -> Option<String> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&self.file).ok()?).ok()?;
        let mode = v.get("mode")?.as_str()?;
        ["away", "night", "remote", "backpack"]
            .contains(&mode)
            .then(|| mode.to_string())
    }
}
