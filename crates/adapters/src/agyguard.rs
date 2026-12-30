use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use prw_core::cli::Cli;
use prw_core::session::{start, Tool};
use prw_core::TurnError;
use prw_types::safefile::SafeFile;
use serde_json::json;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) struct AgyGuardDir {
    root: PathBuf,
}

impl AgyGuardDir {
    pub(crate) fn create(readable: &[PathBuf]) -> Result<Self, TurnError> {
        let prw = start::tool(Tool::PrWatch)
            .or_else(|_| start::program())
            .map_err(|why| TurnError::Said(why.to_string()))?;
        let read: Vec<String> = readable
            .iter()
            .map(|dir| dir.display().to_string())
            .collect();
        let limits = json!({
            "kind": "plan",
            "read_only": true,
            "folders": [],
            "read": read,
        });
        let command = Cli::Agy.provider().guard_command(&prw, &limits);
        let hooks = Cli::Agy.provider().guard_hook_settings(&command);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("prw-agy-turn-{}-{id}", std::process::id()));
        match std::fs::remove_dir_all(&root) {
            Ok(()) => {}
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => return Err(TurnError::Said(why.to_string())),
        }
        let agents = root.join(".agents");
        SafeFile::create_private_dir(&agents).map_err(|why| TurnError::Said(why.to_string()))?;
        SafeFile::write_private(&agents.join("hooks.json"), hooks.as_bytes())
            .map_err(|why| TurnError::Said(why.to_string()))?;
        Ok(Self { root })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for AgyGuardDir {
    fn drop(&mut self) {
        match std::fs::remove_dir_all(&self.root) {
            Ok(()) => {}
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => {
                tracing::warn!(path = %self.root.display(), %why, "could not remove agy guard dir");
            }
        }
    }
}
