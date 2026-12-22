use crate::queueworld::{git, ready, second, World};
use std::fs;
use std::path::{Path, PathBuf};

pub struct CloneKit {
    pub w: World,
    pub other: PathBuf,
}

pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub fn commit(repo: &Path, files: &[(&str, &str)], subject: &str) {
    for (path, text) in files {
        write(&repo.join("dev").join(path), text);
    }
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", subject]);
}

impl CloneKit {
    pub fn on(w: World, files: &[(&str, &str)]) -> CloneKit {
        commit(&w.clone, files, "the tools");
        git(&w.clone, &["push", "-q", "origin", "main"]);
        let other = second(&w).branch.repo;
        CloneKit { w, other }
    }

    pub fn made(name: &str, files: &[(&str, &str)]) -> CloneKit {
        CloneKit::on(ready(name), files)
    }

    pub fn pushed(&self, files: &[(&str, &str)], subject: &str) {
        git(&self.other, &["pull", "-q", "--ff-only", "origin", "main"]);
        commit(&self.other, files, subject);
        git(&self.other, &["push", "-q", "origin", "HEAD:main"]);
    }

    pub fn ahead(&self, files: &[(&str, &str)], subject: &str) {
        self.pushed(files, subject);
        git(&self.w.clone, &["fetch", "-q", "origin"]);
    }

    pub fn origin(&self, args: &[&str]) -> String {
        git(&self.w.origin, args)
    }

    pub fn clone(&self, args: &[&str]) -> String {
        git(&self.w.clone, args)
    }

    pub fn state(&self, name: &str) -> PathBuf {
        self.w.clone.join("dev/state").join(name)
    }

    pub fn in_clone(&self, path: &str) -> String {
        fs::read_to_string(self.w.clone.join(path)).unwrap_or_default()
    }
}
