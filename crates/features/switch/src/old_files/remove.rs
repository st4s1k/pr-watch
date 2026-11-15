//! Deleting a name: a folder goes whole, a link inside it is removed and never followed, and a path that prw's own
//! table (`paths::ENTRIES`) names stays, even inside a folder of the old app's.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::paths::ENTRIES;
use prw_core::statedir::StateDir;

use super::names::glob;
use super::tally::Tally;

fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// `<repo>-<pr>` as `*-*`: the table's placeholders stand for any run.
fn angle_to_star(part: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in part.chars() {
        match c {
            '<' => {
                inside = true;
                out.push('*');
            }
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// The deleting of names in one state folder.
pub struct Remove<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Remove<'a> {
    pub fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// The paths in the state folder that `name` is: itself when it is there, or what its `*` fits. A link counts as
    /// there.
    fn expand(&self, name: &str) -> Vec<PathBuf> {
        let name = name.trim_end_matches('/');
        if !name.contains('*') {
            let path = self.state_dir.join(name);
            return if fs::symlink_metadata(&path).is_ok() {
                vec![path]
            } else {
                vec![]
            };
        }
        let (folder, pattern) = name.rsplit_once('/').unwrap_or(("", name));
        let mut found: Vec<PathBuf> = fs::read_dir(self.state_dir.join(folder))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| glob(pattern, &entry.file_name().to_string_lossy()))
            .map(|entry| entry.path())
            .collect();
        found.sort();
        found
    }

    /// prw's table writes `path` (a pattern like `macwait/<pid>.json`, or a folder with a closing `/`). A folder in
    /// the table is a real folder, never a link.
    fn in_the_table(&self, path: &Path) -> bool {
        let Ok(rel) = path.strip_prefix(self.state_dir) else {
            return false;
        };
        let parts: Vec<String> = rel
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        let folder = is_folder(path);
        ENTRIES
            .iter()
            .flat_map(|entry| entry.path.split(", "))
            .any(|listed| {
                let pattern: Vec<String> = listed
                    .trim_end_matches('/')
                    .split('/')
                    .map(angle_to_star)
                    .collect();
                pattern.len() == parts.len()
                    && listed.ends_with('/') == folder
                    && pattern.iter().zip(&parts).all(|(p, part)| glob(p, part))
            })
    }

    /// Delete `path`; true when it is gone. What the table names stays (false, and not a failure).
    fn delete(&self, path: &Path, tally: &mut Tally) -> bool {
        if self.in_the_table(path) {
            return false;
        }
        if is_folder(path) {
            let mut all_gone = true;
            for child in fs::read_dir(path).into_iter().flatten().flatten() {
                all_gone &= self.delete(&child.path(), tally);
            }
            if !all_gone {
                return false;
            }
            return match fs::remove_dir(path) {
                Ok(()) => true,
                Err(why) => tally.fail(path, why),
            };
        }
        tally.file(path)
    }

    /// Everything in `names` that is there and not prw's, deleted (`dry`: only counted in `listed`).
    pub fn kind(&self, names: &[&str], dry: bool) -> (Tally, Vec<String>) {
        let mut tally = Tally::default();
        let mut listed = Vec::new();
        for path in names.iter().flat_map(|name| self.expand(name)) {
            if self.in_the_table(&path) {
                continue;
            }
            let shown = path
                .strip_prefix(self.state_dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            listed.push(if is_folder(&path) {
                format!("{shown}/")
            } else {
                shown
            });
            if dry {
                continue;
            }
            if self.delete(&path, &mut tally) {
                tally.deleted += 1;
            }
        }
        (tally, listed)
    }
}
