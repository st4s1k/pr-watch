//! Everything the reader learns from outside, as one trait: git, the files. Real answers from the machine
//! (real.rs); the tests answer from the plugin's fixture (fake.rs). Each part of the move adds what it calls.
use std::path::{Path, PathBuf};

/// A name in a folder, and whether it is a folder.
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

pub trait Facts {
    /// The git repo's top folder that holds `cwd`; none outside git.
    fn root(&self, cwd: &Path) -> Option<PathBuf>;
    /// The checked-out branch of the repo, "" when it cannot say.
    fn head(&self, repo: &Path) -> String;
    /// The local branches, newest commit first.
    fn local(&self, repo: &Path) -> Vec<String>;
    /// The folders beside this repo, by name.
    fn siblings(&self, root: &Path) -> Vec<PathBuf>;
    /// The repo's branches (local and origin) that carry one of `keys`, by name.
    fn key_branches(&self, repo: &Path, keys: &[String]) -> Vec<String>;
    /// A file's text; none when it cannot be read.
    fn read(&self, path: &Path) -> Option<String>;
    /// A folder's entries; none when it is no folder.
    fn list(&self, dir: &Path) -> Option<Vec<Entry>>;
    /// Every file under `root`, by path; dot files and dot folders left out.
    fn files(&self, root: &Path) -> Vec<PathBuf>;
    fn exists(&self, path: &Path) -> bool;
}
