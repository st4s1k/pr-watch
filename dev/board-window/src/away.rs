use serde_json::Value;
use std::path::PathBuf;

pub const MODES: [&str; 2] = ["normal", "away"];

pub struct Away {
    pub file: PathBuf,
}

impl Away {
    pub fn here() -> Away {
        Away {
            file: PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".pr-watch/dev-mode.json"),
        }
    }

    pub fn mode(&self) -> Option<String> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&self.file).ok()?).ok()?;
        let mode = v.get("mode")?.as_str()?;
        ["away", "night", "remote", "backpack"]
            .contains(&mode)
            .then(|| mode.to_string())
    }
}
