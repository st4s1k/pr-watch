use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::refs::STATE;

static RUN: AtomicU32 = AtomicU32::new(0);

pub(crate) struct RefWorld {
    pub(crate) root: PathBuf,
    pub(crate) state_dir: StateDir,
}

impl RefWorld {
    pub(crate) fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "prw-refs-{}-{}-{name}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        let state = root.join("state");
        fs::create_dir_all(&state).unwrap();
        Self {
            root,
            state_dir: StateDir::new(state),
        }
    }

    pub(crate) fn folder(&self, name: &str) -> String {
        let dir = self.root.join(name);
        fs::create_dir_all(&dir).unwrap();
        dir.to_string_lossy().trim_end_matches('/').to_string()
    }

    pub(crate) fn configure(&self, folders: &[&str]) {
        let config = json!({"me": "me", "reference_repos": folders});
        fs::write(self.state_dir.config(), config.to_string()).unwrap();
    }

    pub(crate) fn break_config(&self) {
        fs::write(self.state_dir.config(), r#"{"reference_repos": ["#).unwrap();
    }

    pub(crate) fn save_refs(&self, value: &Value) {
        fs::write(self.state_dir.join(STATE), value.to_string()).unwrap();
    }
}

impl Drop for RefWorld {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
