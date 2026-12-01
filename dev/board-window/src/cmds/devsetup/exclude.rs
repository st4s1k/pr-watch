use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const WAITING: [&str; 6] = [
    "/dev/queue/",
    "/dev/sessions/",
    "/dev/topics/",
    "/dev/shots/",
    "/dev/usage/*.json",
    "/dev/pictures/neutral-words.local.txt",
];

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

    pub fn remove(repo: &Path, line: &str) {
        let file = Self::file(repo);
        let Ok(text) = fs::read_to_string(&file) else {
            return;
        };
        if text.lines().any(|l| l == line) {
            let kept: String =
                text.lines()
                    .filter(|l| *l != line)
                    .fold(String::new(), |mut out, l| {
                        let _ = writeln!(out, "{l}");
                        out
                    });
            let _ = fs::write(&file, kept);
        }
    }

    pub fn waiting(repo: &Path, pending: bool) {
        for line in WAITING {
            if pending {
                Self::add(repo, line);
            } else {
                Self::remove(repo, line);
            }
        }
    }
}
