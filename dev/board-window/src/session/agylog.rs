use prw_core::cli::Cli;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct AgyLog;

impl AgyLog {
    pub fn dir(home: &Path) -> PathBuf {
        Cli::Agy
            .provider()
            .info()
            .log_dir_in(home)
            .unwrap_or_default()
    }

    pub fn signed_in(dir: &Path, conversation: &str, since: SystemTime) -> Option<String> {
        if conversation.is_empty() {
            return None;
        }
        let sent = format!("Print mode: conversation={conversation},");
        let google = |path: PathBuf| {
            fs::read(path).is_ok_and(|bytes| {
                let text = String::from_utf8_lossy(&bytes);
                text.contains(&sent) && text.contains("authMethod=consumer")
            })
        };
        fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter(|log| {
                log.metadata()
                    .and_then(|kept| kept.modified())
                    .is_ok_and(|at| at >= since)
            })
            .find(|log| google(log.path()))
            .map(|log| log.file_name().to_string_lossy().into_owned())
    }
}
