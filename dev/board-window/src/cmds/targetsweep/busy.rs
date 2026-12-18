use super::World;
use crate::buildsdisk::BuildsDisk;
use crate::cmds::files;
use crate::loops::handholds::HandHolds;
use crate::reader::procs::Proc;
use crate::ship::lane::Lane;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const BUILDERS: [&str; 3] = ["cargo", "cargo-nextest", "rustc"];

struct Cmd {
    pid: String,
    text: String,
}

struct Live {
    pids: HashSet<String>,
    commands: Vec<Cmd>,
    cwds: Vec<(String, PathBuf)>,
    ships: HashMap<String, String>,
    quiet: HashSet<String>,
}

pub struct Busy(Option<Live>);

impl Busy {
    pub fn of(w: &dyn World) -> Busy {
        let (Ok(table), Ok(cwds)) = (w.procs(), w.cwds()) else {
            return Busy(None);
        };
        let mine = Self::mine(&table);
        let ships = Self::ships(&table);
        let ship_pids: HashSet<String> = ships.keys().cloned().collect();
        let mut quiet = Self::shells_above(&table, &ship_pids);
        quiet.extend(ship_pids);
        let mut pids = HashSet::new();
        let mut commands = Vec::new();
        for p in table {
            if !mine.contains(&p.pid) {
                pids.insert(p.pid.clone());
                commands.push(Cmd {
                    pid: p.pid,
                    text: p.command,
                });
            }
        }
        Busy(Some(Live {
            pids,
            commands,
            cwds: cwds
                .into_iter()
                .filter(|(pid, _)| !mine.contains(pid))
                .collect(),
            ships,
            quiet,
        }))
    }

    pub fn in_use(w: &dyn World, folder: &Path) -> bool {
        Self::of(w).holds(folder)
    }

    fn program(command: &str) -> Option<&str> {
        Path::new(command.split_whitespace().next()?)
            .file_name()?
            .to_str()
    }

    fn ships(table: &[Proc]) -> HashMap<String, String> {
        table
            .iter()
            .filter(|p| Self::program(&p.command) == Some("prw-dev"))
            .filter_map(|p| {
                let mut tokens = p.command.split_whitespace().skip_while(|t| *t != "run");
                (tokens.next().is_some() && tokens.next() == Some("ship"))
                    .then(|| (p.pid.clone(), tokens.next().unwrap_or_default().to_string()))
            })
            .collect()
    }

    fn shells_above(table: &[Proc], ships: &HashSet<String>) -> HashSet<String> {
        let mut found = HashSet::new();
        for ship in ships {
            let mut pid = ship.clone();
            while let Some(parent) = table
                .iter()
                .find(|p| p.pid == pid)
                .and_then(|p| table.iter().find(|up| up.pid == p.ppid))
                .filter(|up| matches!(Self::program(&up.command), Some("sh" | "bash" | "zsh")))
            {
                pid = parent.pid.clone();
                if !found.insert(pid.clone()) {
                    break;
                }
            }
        }
        found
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
            .filter_map(|c| Path::new(c.text.split_whitespace().next()?).file_name())
            .any(|name| BUILDERS.iter().any(|b| name == *b))
    }

    pub fn builds_sessions(&self, sessions: &Path) -> bool {
        let Some(live) = &self.0 else {
            return true;
        };
        let live_cmd = live.commands.iter().any(|c| {
            let tokens: Vec<&str> = c.text.split_whitespace().collect();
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

    fn used_by(&self, folder: &Path, who: impl Fn(&Live, &str) -> bool) -> bool {
        let (Some(live), Ok(real)) = (&self.0, folder.canonicalize()) else {
            return true;
        };
        if fs::read_dir(&real).is_err() {
            return true;
        }
        let names = [folder.display().to_string(), real.display().to_string()];
        live.commands
            .iter()
            .filter(|c| who(live, &c.pid))
            .any(|c| names.iter().any(|n| c.text.contains(n.as_str())))
            || live
                .cwds
                .iter()
                .filter(|(pid, _)| who(live, pid))
                .any(|(_, cwd)| cwd.starts_with(&real) || cwd.starts_with(folder))
    }

    pub fn holds(&self, folder: &Path) -> bool {
        self.used_by(folder, |_, _| true)
    }

    pub fn holds_work(&self, folder: &Path) -> bool {
        self.used_by(folder, |live, pid| !live.quiet.contains(pid))
    }

    pub fn ship_commits_in(&self, folder: &Path) -> Vec<String> {
        let Some(live) = &self.0 else {
            return vec![];
        };
        if !folder.is_dir() {
            return vec![];
        }
        live.ships
            .iter()
            .filter(|(ship, _)| self.used_by(folder, |_, pid| pid == ship.as_str()))
            .map(|(_, sha)| sha.clone())
            .collect()
    }

    fn is_worker_fix(name: &str, prefix: &str) -> bool {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix("-fix"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }

    fn flight_is_done(path: &Path) -> bool {
        if let Some(s) = crate::standing::Standing::read(path) {
            return s.item.is_empty()
                || s.stage == crate::standing::Stage::Idle
                || s.stop.is_some();
        }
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
                    (name.starts_with("standing-tools") || name.starts_with("tools-flight"))
                        && Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                }) && !Self::flight_is_done(&entry.path())
            })
    }

    pub fn state_holds(state: &Path, folder: &Path) -> bool {
        let hand = folder
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| HandHolds::holds_folder(state, name));
        hand || Self::lane_holds(state, folder)
    }

    pub fn runner_in_flight(state: &Path) -> bool {
        let locked = [".ship.lock", ".train.lock"]
            .iter()
            .any(|lock| state.join(lock).exists());
        locked
            || fs::read_dir(state)
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| {
                    let standing = entry.file_name().to_str().is_some_and(|name| {
                        name.starts_with("standing-")
                            && Path::new(name)
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                    });
                    standing
                        && crate::standing::Standing::read(&entry.path())
                            .is_some_and(|s| files::alive(s.pid))
                        && !Self::flight_is_done(&entry.path())
                })
    }

    pub fn lane_holds(state: &Path, folder: &Path) -> bool {
        let Some(name) = folder.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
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
