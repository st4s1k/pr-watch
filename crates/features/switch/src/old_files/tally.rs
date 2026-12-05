use num_traits::ToPrimitive;
use std::path::{Path, PathBuf};

use prw_core::log;

#[derive(Default)]
pub struct Tally {
    pub deleted: usize,
    pub bytes: u64,
    pub failed: Vec<(PathBuf, String)>,
}

impl Tally {
    pub fn words(&self) -> String {
        format!("{} deleted, {}", self.deleted, Self::size(self.bytes))
    }

    pub fn size(bytes: u64) -> String {
        match bytes {
            0..=1023 => format!("{bytes} B"),
            1024..=1_048_575 => format!("{:.1} KB", bytes.to_f64().unwrap_or_default() / 1024.0),
            _ => format!("{:.1} MB", bytes.to_f64().unwrap_or_default() / 1_048_576.0),
        }
    }

    pub fn file(&mut self, path: &Path) -> bool {
        let bytes = std::fs::symlink_metadata(path)
            .map(|meta| meta.len())
            .unwrap_or(0);
        match std::fs::remove_file(path) {
            Ok(()) => {
                self.bytes += bytes;
                true
            }
            Err(why) => self.fail(path, &why),
        }
    }

    pub fn fail(&mut self, path: &Path, why: &std::io::Error) -> bool {
        self.failed.push((path.to_path_buf(), why.to_string()));
        false
    }

    pub fn said(&self, label: &str) {
        if self.deleted > 0 {
            log::action(&format!("old files: {label}: {}", self.words()));
        }
        for (path, why) in &self.failed {
            log::action(&format!(
                "old files: {} was not deleted: {why}",
                path.display()
            ));
        }
    }
}
