use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Exclude;

impl Exclude {
    fn file(repo: &Path) -> PathBuf {
        repo.join(".git/info/exclude")
    }

    pub fn add(repo: &Path, line: &str) {
        let _ = fs::create_dir_all(repo.join(".git/info"));
        let file = Self::file(repo);
        if !fs::read_to_string(&file).is_ok_and(|text| text.lines().any(|l| l == line)) {
            let _ = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .and_then(|mut f| writeln!(f, "{line}"));
        }
    }
}
