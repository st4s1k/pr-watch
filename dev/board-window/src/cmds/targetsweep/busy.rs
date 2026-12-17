use super::World;
use crate::buildsdisk::BuildsDisk;
use crate::cmds::files;
use crate::loops::handholds::HandHolds;
use crate::reader::procs::Proc;
use crate::ship::lane::Lane;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const BUILDERS: [&str; 3] = ["cargo", "cargo-nextest", "rustc"];

struct Live {
    pids: HashSet<String>,
    commands: Vec<String>,
    cwds: Vec<PathBuf>,
}

pub struct Busy(Option<Live>);

impl Busy {
    pub fn of(w: &dyn World) -> Busy {
        let (Ok(table), Ok(cwds)) = (w.procs(), w.cwds()) else {
            return Busy(None);
        };
        let mine = Self::mine(&table);
        let mut pids = HashSet::new();
        let mut commands = Vec::new();
        for p in table {
            if !mine.contains(&p.pid) {
                pids.insert(p.pid);
                commands.push(p.command);
            }
        }
        Busy(Some(Live {
            pids,
            commands,
            cwds: cwds
                .into_iter()
                .filter(|(pid, _)| !mine.contains(pid))
                .map(|(_, cwd)| cwd)
                .collect(),
        }))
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
        let Some(live) = &self.0 else {
            return true;
        };
        live.commands
            .iter()
            .filter_map(|c| Path::new(c.split_whitespace().next()?).file_name())
            .any(|name| BUILDERS.iter().any(|b| name == *b))
    }

    pub fn builds_sessions(&self, sessions: &Path) -> bool {
        let Some(live) = &self.0 else {
            return true;
        };
        let live_cmd = live.commands.iter().any(|c| {
            let tokens: Vec<&str> = c.split_whitespace().collect();
            tokens.windows(2).any(|pair| pair == ["run", "live"])
                && tokens
                    .last()
                    .is_some_and(|label| BuildsDisk::uses_session_target(label))
        });
        if live_cmd {
            return true;
        }
        fs::read_dir(sessions)
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                let Ok(name) = entry.file_name().into_string() else {
                    return false;
                };
                if name.starts_with('.') {
                    return false;
                }
                let Some(stem) = name.strip_suffix(".txt.pid") else {
                    return false;
                };
                let Some((_, label)) = stem.rsplit_once('-') else {
                    return false;
                };
                if !BuildsDisk::uses_session_target(label) {
                    return false;
                }
                let Ok(pid) = fs::read_to_string(entry.path()) else {
                    return false;
                };
                let pid = pid.trim();
                !pid.is_empty() && live.pids.contains(pid)
            })
    }

    pub fn holds(&self, folder: &Path) -> bool {
        let (Some(live), Ok(real)) = (&self.0, folder.canonicalize()) else {
            return true;
        };
        if fs::read_dir(&real).is_err() {
            return true;
        }
        let names = [folder.display().to_string(), real.display().to_string()];
        live.commands
            .iter()
            .any(|c| names.iter().any(|n| c.contains(n.as_str())))
            || live
                .cwds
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
        if HandHolds::holds_folder(state, name) {
            return true;
        }
        if let Some(pid) = Lane::hand_pid(name) {
            return files::alive(pid);
        }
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
