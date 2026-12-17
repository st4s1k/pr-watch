use super::devhome::DevHome;
use super::files::put_beside;
use std::fs;
use std::path::{Path, PathBuf};

pub struct BrokenList {
    state: PathBuf,
}

impl BrokenList {
    pub fn of(tools: &Path) -> BrokenList {
        BrokenList {
            state: DevHome::of(tools).join("state"),
        }
    }

    pub fn path(&self, system: &str) -> PathBuf {
        self.state.join(format!("systems-{system}-tests.txt"))
    }

    pub fn read(&self, system: &str) -> Vec<String> {
        fs::read_to_string(self.path(system))
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.is_empty())
            .map(String::from)
            .collect()
    }

    pub fn write(&self, system: &str, names: &[String]) {
        let _ = fs::create_dir_all(&self.state);
        let mut text = names.join("\n");
        if !text.is_empty() {
            text.push('\n');
        }
        let _ = put_beside(&self.path(system), &text);
    }
}
