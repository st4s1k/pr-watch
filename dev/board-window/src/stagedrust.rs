use crate::ship::process::Process;
use std::ffi::OsStr;
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct StagedRust {
    root: PathBuf,
    git: PathBuf,
    rustfmt: PathBuf,
}

impl StagedRust {
    pub fn here(root: &Path) -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        let cargo_bin = PathBuf::from(home).join(".cargo/bin/rustfmt");
        let rustfmt = if cargo_bin.is_file() {
            cargo_bin
        } else {
            PathBuf::from("rustfmt")
        };
        Self::with(root, Path::new("git"), &rustfmt)
    }

    pub fn with(root: &Path, git: &Path, rustfmt: &Path) -> Self {
        StagedRust {
            root: root.to_path_buf(),
            git: git.to_path_buf(),
            rustfmt: rustfmt.to_path_buf(),
        }
    }

    pub fn formatted(&self) -> bool {
        let staged = self.texts();
        if staged.is_empty() {
            return true;
        }
        let made = Process::temp_dir("prw-fmt");
        let dir = std::fs::canonicalize(&made).unwrap_or(made);
        let clean = self.formatted_in(&dir, &staged);
        let _ = std::fs::remove_dir_all(&dir);
        clean
    }

    fn git(&self) -> Command {
        let mut git = Command::new(&self.git);
        git.arg("-C").arg(&self.root);
        git
    }

    fn names(&self) -> Vec<(Vec<u8>, PathBuf)> {
        let Some(listed) = self
            .git()
            .args([
                "diff",
                "--cached",
                "--raw",
                "-z",
                "--no-abbrev",
                "--no-renames",
                "--diff-filter=ACMR",
                "--",
                "*.rs",
            ])
            .output()
            .ok()
            .filter(|o| o.status.success())
        else {
            return Vec::new();
        };
        let mut fields = listed.stdout.split(|b| *b == 0);
        let mut names = Vec::new();
        while let (Some(meta), Some(name)) = (fields.next(), fields.next()) {
            let parts: Vec<&[u8]> = meta.split(|b| *b == b' ').collect();
            if let [_, mode, _, id, _] = parts[..] {
                if mode.starts_with(b"100") {
                    names.push((id.to_vec(), PathBuf::from(OsStr::from_bytes(name))));
                }
            }
        }
        names
    }

    fn texts(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let names = self.names();
        if names.is_empty() {
            return Vec::new();
        }
        let ids: Vec<u8> = names
            .iter()
            .flat_map(|(id, _)| id.iter().copied().chain(*b"\n"))
            .collect();
        let Ok(mut child) = self
            .git()
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return Vec::new();
        };
        let feeder = child.stdin.take().map(|mut input| {
            std::thread::spawn(move || {
                let _ = input.write_all(&ids);
            })
        });
        let read = child.wait_with_output();
        if let Some(feeder) = feeder {
            let _ = feeder.join();
        }
        let Ok(read) = read else {
            return Vec::new();
        };
        let mut rest = &read.stdout[..];
        let mut texts = Vec::new();
        for (_, name) in names {
            let Some(end) = rest.iter().position(|b| *b == b'\n') else {
                break;
            };
            let header: Vec<&[u8]> = rest[..end].split(|b| *b == b' ').collect();
            rest = &rest[end + 1..];
            let [_, b"blob", size] = header[..] else {
                continue;
            };
            let Some(size) = std::str::from_utf8(size)
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
            else {
                break;
            };
            let Some(text) = rest.get(..size) else {
                break;
            };
            texts.push((name, text.to_vec()));
            rest = rest.get(size + 1..).unwrap_or_default();
        }
        texts
    }

    fn formatted_in(&self, dir: &Path, staged: &[(PathBuf, Vec<u8>)]) -> bool {
        for config in ["rustfmt.toml", ".rustfmt.toml"] {
            let found = self.root.join(config);
            if found.is_file() {
                let _ = std::fs::copy(&found, dir.join(config));
            }
        }
        let files: Vec<PathBuf> = staged
            .iter()
            .filter_map(|(name, text)| {
                let file = dir.join(name);
                let written = file
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&file, text));
                written.is_ok().then_some(file)
            })
            .collect();
        if files.is_empty() {
            return true;
        }
        let Ok(out) = Command::new(&self.rustfmt)
            .args([
                "--check",
                "--edition",
                "2021",
                "--config",
                "skip_children=true",
            ])
            .args(&files)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return true;
        };
        if out.stdout.is_empty() {
            return true;
        }
        let inside = format!("{}/", dir.display());
        print!(
            "{}",
            String::from_utf8_lossy(&out.stdout).replace(&inside, "")
        );
        false
    }
}

#[cfg(test)]
#[path = "tests/stagedrust.rs"]
mod tests;
