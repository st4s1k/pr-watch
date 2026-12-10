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

    fn is_worker_fix(name: &str, prefix: &str) -> bool {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix("-fix"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }

    fn flight_is_done(path: &Path) -> bool {
        let Ok(text) = fs::read_to_string(path) else {
            return false;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return false;
        };
        value.get("stage").and_then(serde_json::Value::as_str) == Some("done")
    }

    fn has_tools_flight(state: &Path) -> bool {
        fs::read_dir(state)
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                entry.file_name().to_str().is_some_and(|name| {
                    name.starts_with("tools-flight")
                        && Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                }) && !Self::flight_is_done(&entry.path())
            })
    }

    pub fn state_holds(state: &Path, folder: &Path) -> bool {
        let Some(name) = folder.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        if name == "ship" {
            return state.join(".ship.lock").exists();
        }
        if name == "train" {
            return state.join(".train.lock").exists();
        }
        if name == "tools" || name.starts_with("tools-") {
            return Self::has_tools_flight(state);
        }
        let file = if name == "fix" || Self::is_worker_fix(name, "dev-") {
            "shipping-app.json"
        } else if name == "bugfix" || Self::is_worker_fix(name, "bugs-") {
            "shipping-bugs.json"
        } else if name == "testfix-fix" || Self::is_worker_fix(name, "testfix-") {
            "shipping-tests.json"
        } else if name == "refactor-fix" || Self::is_worker_fix(name, "refactor-") {
            "shipping-refactor.json"
        } else {
            return false;
        };
        state.join(file).exists()
    }
}
