use super::World;
use crate::reader::procs::Proc;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const BUILDERS: [&str; 3] = ["cargo", "cargo-nextest", "rustc"];

pub struct Busy(Option<(Vec<String>, Vec<PathBuf>)>);

impl Busy {
    pub fn of(w: &dyn World) -> Busy {
        let (Ok(table), Ok(cwds)) = (w.procs(), w.cwds()) else {
            return Busy(None);
        };
        let mine = Self::mine(&table);
        let commands = table
            .into_iter()
            .filter(|p| !mine.contains(&p.pid))
            .map(|p| p.command)
            .collect();
        Busy(Some((
            commands,
            cwds.into_iter()
                .filter(|(pid, _)| !mine.contains(pid))
                .map(|(_, cwd)| cwd)
                .collect(),
        )))
    }

    pub fn in_use(w: &dyn World, folder: &Path) -> bool {
        Self::of(w).holds(folder)
    }

    fn mine(table: &[Proc]) -> HashSet<String> {
        let mut found = HashSet::new();
        let mut pid = std::process::id().to_string();
        while found.insert(pid.clone()) {
            let Some(parent) = table.iter().find(|p| p.pid == pid).map(|p| p.ppid.clone()) else {
                break;
            };
            pid = parent;
        }
        found
    }

    pub fn builds(&self) -> bool {
        let Some((commands, _)) = &self.0 else {
            return true;
        };
        commands
            .iter()
            .filter_map(|c| Path::new(c.split_whitespace().next()?).file_name())
            .any(|name| BUILDERS.iter().any(|b| name == *b))
    }

    pub fn holds(&self, folder: &Path) -> bool {
        let (Some((commands, cwds)), Ok(real)) = (&self.0, folder.canonicalize()) else {
            return true;
        };
        if fs::read_dir(&real).is_err() {
            return true;
        }
        let names = [folder.display().to_string(), real.display().to_string()];
        commands
            .iter()
            .any(|c| names.iter().any(|n| c.contains(n.as_str())))
            || cwds
                .iter()
                .any(|cwd| cwd.starts_with(&real) || cwd.starts_with(folder))
    }
}
