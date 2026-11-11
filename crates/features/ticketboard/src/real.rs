//! The reader's facts from the machine: git by its program (through core's `Git`), the files by `std::fs`.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::git::Git;

use crate::facts::{Entry, Facts};
use crate::words::key_of;

pub struct Real {
    git: Git,
}

impl Real {
    pub fn open() -> Result<Real, String> {
        Ok(Real { git: Git::find()? })
    }

    fn ask(&self, repo: &Path, args: &[&str]) -> String {
        self.git.run(repo, args).unwrap_or_default()
    }
}

/// Every file under `dir`, by its path below `dir`, "/" between the parts (a branch name such as feature/ABC-1).
fn below(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            below(&entry.path(), &format!("{name}/"), out);
        } else {
            out.push(name);
        }
    }
}

/// The names a `packed-refs` file holds for branches here and on origin.
fn packed(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let (sha, name) = line.split_once(' ')?;
            let name = name
                .strip_prefix("refs/heads/")
                .or_else(|| name.strip_prefix("refs/remotes/origin/"))?;
            let hash =
                !sha.is_empty() && sha.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            (hash && !name.is_empty() && !name.contains(char::is_whitespace))
                .then(|| name.to_string())
        })
        .collect()
}

/// Every file under `dir` but the dot ones, as paths.
fn tree(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        // a link is not followed: it may lead back up, and `find -type f` does not list it either
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            tree(&entry.path(), out);
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
}

impl Facts for Real {
    fn root(&self, cwd: &Path) -> Option<PathBuf> {
        let top = self.ask(cwd, &["rev-parse", "--show-toplevel"]);
        (!top.is_empty()).then(|| PathBuf::from(top))
    }

    fn head(&self, repo: &Path) -> String {
        self.ask(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
    }

    fn local(&self, repo: &Path) -> Vec<String> {
        let out = self.ask(
            repo,
            &[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(refname:short)",
                "refs/heads",
            ],
        );
        out.split_whitespace().map(String::from).collect()
    }

    fn siblings(&self, root: &Path) -> Vec<PathBuf> {
        let Some(parent) = root.parent() else {
            return Vec::new();
        };
        let found: BTreeSet<PathBuf> = fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        found.into_iter().collect()
    }

    /// From the repo's .git folder (its refs and packed-refs), with no git program: every repo of the workspace can be
    /// asked on each read.
    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String> {
        if keys.is_empty() {
            return Vec::new();
        }
        let git = repo.join(".git");
        let mut names = Vec::new();
        below(&git.join("refs/heads"), "", &mut names);
        below(&git.join("refs/remotes/origin"), "", &mut names);
        names.extend(packed(
            &fs::read_to_string(git.join("packed-refs")).unwrap_or_default(),
        ));
        let found: BTreeSet<String> = names
            .into_iter()
            .filter(|n| n != "HEAD" && !key_of(n, keys).is_empty())
            .collect();
        found.into_iter().collect()
    }

    fn read(&self, path: &Path) -> Option<String> {
        fs::read_to_string(path).ok()
    }

    fn list(&self, dir: &Path) -> Option<Vec<Entry>> {
        let entries = fs::read_dir(dir).ok()?;
        Some(
            entries
                .flatten()
                .map(|e| Entry {
                    name: e.file_name().to_string_lossy().into_owned(),
                    dir: e.path().is_dir(),
                })
                .collect(),
        )
    }

    fn files(&self, root: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        tree(root, &mut found);
        found.sort();
        found
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static COUNT: AtomicUsize = AtomicUsize::new(0);

    /// A temp folder, gone when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Temp {
            let name = format!(
                "prw-ticketboard-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::SeqCst)
            );
            let path = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("a temp folder");
            Temp(path)
        }

        fn put(&self, name: &str, text: &str) {
            let file = self.0.join(name);
            fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
            fs::write(file, text).expect("a file");
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn loose_and_packed_refs_give_the_branches_that_carry_a_key() {
        let temp = Temp::new();
        temp.put("acme-platform/.git/refs/heads/feature/ABC-1", "x\n");
        temp.put("acme-platform/.git/refs/remotes/origin/fix/ABC-2", "x\n");
        temp.put(
            "acme-platform/.git/refs/remotes/origin/HEAD",
            "ref: refs/remotes/origin/main\n",
        );
        let packed = "# pack-refs with: peeled fully-peeled\n4be8 refs/remotes/origin/feature/ABC-3-x\n^4be8\n4be8 refs/heads/main\n4be8 refs/tags/ABC-4\n";
        temp.put("acme-platform/.git/packed-refs", packed);
        let keys: Vec<String> = ["ABC-1", "ABC-2", "ABC-3", "ABC-4"]
            .map(String::from)
            .to_vec();
        let real = Real::open().expect("git is installed");
        let found = real.key_branches(&temp.0.join("acme-platform"), &keys);
        assert_eq!(found, ["feature/ABC-1", "feature/ABC-3-x", "fix/ABC-2"]);
        assert!(real.key_branches(&temp.0.join("none"), &keys).is_empty());
    }

    #[test]
    fn files_leave_out_dot_folders_and_never_follow_a_link() {
        let temp = Temp::new();
        temp.put("a/b.xml", "<item/>");
        temp.put("a/c/d.md", "d");
        temp.put(".checkouts/e.xml", "e");
        temp.put("a/.hidden", "h");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&temp.0, temp.0.join("a/up")).expect("a link");
        let real = Real::open().expect("git is installed");
        let found: Vec<PathBuf> = real
            .files(&temp.0)
            .iter()
            .map(|p| p.strip_prefix(&temp.0).expect("below").to_path_buf())
            .collect();
        assert_eq!(found, [PathBuf::from("a/b.xml"), PathBuf::from("a/c/d.md")]);
        assert_eq!(real.siblings(&temp.0.join("a")).len(), 2); // a and .checkouts beside it
    }
}
