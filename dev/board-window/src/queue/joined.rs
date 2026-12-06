use crate::cmds::files::{alive, with_lock};
use crate::error::IoAt;
use crate::queue::text::slug;
use crate::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const HEAD: &str = "New part (";

pub struct Joined;

impl Joined {
    pub fn line(at: &str, text: &str) -> String {
        format!("{HEAD}{at}): {}\n", text.trim_end())
    }

    pub fn has_part(md: &str, text: &str) -> bool {
        let Some(first) = text.lines().next().map(str::trim_end) else {
            return false;
        };
        md.lines().any(|line| {
            line.strip_prefix(HEAD)
                .and_then(|rest| rest.split_once("): "))
                .is_some_and(|(_, part)| part.trim_end() == first)
        })
    }

    pub fn kept(old: &str, mut new: String) -> String {
        let mut starts: Vec<usize> = old
            .match_indices(HEAD)
            .map(|(at, _)| at)
            .filter(|&at| at == 0 || old[..at].ends_with('\n'))
            .collect();
        starts.push(old.len());
        for ends in starts.windows(2) {
            let part = old[ends[0]..ends[1]].trim_end();
            let head = part.lines().next();
            if new.lines().any(|line| Some(line) == head) {
                continue;
            }
            if !new.ends_with('\n') {
                new.push('\n');
            }
            new.push_str(part);
            new.push('\n');
        }
        new
    }

    pub fn path(state: &Path, title: &str) -> PathBuf {
        state.join("joined").join(format!("{}.md", slug(title)))
    }

    pub fn add(state: &Path, title: &str, text: &str) -> Result<(), Error> {
        let path = Self::path(state, title);
        let folder = state.join("joined");
        fs::create_dir_all(&folder).at(folder.display().to_string())?;
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| writeln!(file, "{}", text.trim_end()))
            .at(path.display().to_string())
    }

    pub fn of(state: &Path, title: &str) -> Option<String> {
        let text = fs::read_to_string(Self::path(state, title)).ok()?;
        Some(text.trim().to_string()).filter(|text| !text.is_empty())
    }

    fn landing(state: &Path, title: &str) -> PathBuf {
        state.join("landing").join(slug(title))
    }

    pub fn close(state: &Path, title: &str) -> Option<String> {
        let close = || {
            Self::of(state, title).or_else(|| {
                let _ = fs::create_dir_all(state.join("landing"));
                let _ = fs::write(Self::landing(state, title), std::process::id().to_string());
                None
            })
        };
        with_lock(&state.join("queue-folder.lock.d"), close)
            .unwrap_or_else(|_| Self::of(state, title))
    }

    pub fn open(state: &Path, title: &str) {
        let _ = fs::remove_file(Self::landing(state, title));
    }

    pub fn closed(state: &Path, title: &str) -> bool {
        fs::read_to_string(Self::landing(state, title))
            .ok()
            .and_then(|pid| pid.trim().parse().ok())
            .is_some_and(alive)
    }

    pub fn drop(state: &Path, title: &str) {
        let _ = fs::remove_file(Self::path(state, title));
    }
}
