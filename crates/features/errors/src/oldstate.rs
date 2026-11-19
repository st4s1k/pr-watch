//! PR Watch's state folder is `~/.pr-watch`. A folder from before the move (Application Support's state folder, the
//! `state_dir` an old config named, `<tickets_dir>/.pr-watch`) is named in Errors under "state folder" until it is
//! gone: with the programs that still use it, or, when none does, with the line that removes it. Looked at most every
//! 15 minutes (`lsof` and `ps` take a second each).
use prw_core::config::Settings;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use prw_core::check::{Place, Round};
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{keep, process};

use crate::{Record, Report};

const SOURCE: &str = "state folder";
const EVERY: i64 = 15 * 60;
const LOOK: Duration = Duration::from_secs(20);
const DOCKER: &str = "Docker Desktop";
/// The programs asked: never counted as a user.
const LISTERS: [&str; 2] = ["lsof", "ps"];

/// The old state folders of one state folder.
struct OldState<'a> {
    state_dir: &'a StateDir,
}

impl OldState<'_> {
    /// The old state folders still on disk, but `current`; real paths, sorted.
    fn old_folders(&self) -> Vec<PathBuf> {
        let state_dir = self.state_dir;
        let mut named: Vec<PathBuf> = Vec::new();
        if let Some(user) = std::env::var_os("HOME").map(PathBuf::from) {
            named.push(user.join("Library/Application Support/PR Watch/state"));
        }
        let settings = Settings::of(state_dir);
        if let Some(old) = settings.setting("state_dir").as_str() {
            named.push(PathBuf::from(old));
        }
        if let Some(tickets) = settings.setting("tickets_dir").as_str() {
            named.push(Path::new(tickets).join(StateDir::FOLDER));
        }
        let current = state_dir.canonicalize().unwrap_or(state_dir.into());
        let mut found: Vec<PathBuf> = named
            .iter()
            .filter_map(|folder| folder.canonicalize().ok())
            .filter(|folder| folder.is_dir() && *folder != current)
            .collect();
        found.sort();
        found.dedup();
        found
    }

    fn name_of(command: &str) -> String {
        let base = command.rsplit('/').next().unwrap_or(command);
        if base.starts_with("com.docker.") {
            DOCKER.into()
        } else {
            base.into()
        }
    }

    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn ask(program: &str, args: &[&str]) -> String {
        let mut command = Command::new(program);
        command.args(args);
        process::run(command, program, LOOK)
            .map(|reply| reply.out)
            .unwrap_or_default()
    }

    /// The programs using `folder`, as (pid, name): those with a file of it open and those started with it in their
    /// environment.
    fn users(folder: &str) -> Vec<(u32, String)> {
        let mut found = Vec::new();
        let mut pid = 0;
        for line in Self::ask("lsof", &["-Fpc", "+D", folder]).lines() {
            if let Some(number) = line.strip_prefix('p').and_then(|n| n.parse().ok()) {
                pid = number;
            } else if let Some(command) = line.strip_prefix('c').filter(|_| pid != 0) {
                found.push((pid, Self::name_of(command)));
                pid = 0;
            }
        }
        let held = format!("={folder}");
        for line in Self::ask("ps", &["-Ewwx", "-o", "pid=,command="]).lines() {
            let mut words = line.split_whitespace();
            let (Some(number), Some(command)) = (words.next(), words.next()) else {
                continue;
            };
            let name = Self::name_of(command);
            let uses = line.match_indices(&held).any(|(at, _)| {
                line[at + held.len()..]
                    .chars()
                    .next()
                    .is_none_or(|next| next == '/' || next.is_whitespace())
            });
            if let (Ok(pid), true) = (number.parse(), uses) {
                if !LISTERS.contains(&name.as_str()) {
                    found.push((pid, name));
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }

    /// `Docker Desktop (47110, 47295), zsh (812)`: the pids of each name together.
    fn programs(found: &[(u32, String)]) -> String {
        let mut names: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (pid, name) in found {
            names.entry(name).or_default().push(pid.to_string());
        }
        names
            .iter()
            .map(|(name, pids)| format!("{name} ({})", pids.join(", ")))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn name(&self, folder: &Path) {
        let shown = folder.display();
        let found = Self::users(&shown.to_string());
        let line = if found.is_empty() {
            let mut line = Report::new(
                SOURCE,
                "info",
                &format!("{shown} is PR Watch's old folder and nothing uses it."),
            );
            line.fix_hint = Some(format!("rm -rf '{shown}'"));
            line
        } else {
            Report::new(
                SOURCE,
                "warning",
                &format!(
                    "{shown} is PR Watch's old folder, still used by {}. Quit and reopen these.",
                    Self::programs(&found)
                ),
            )
        };
        line.send(self.state_dir);
    }
}

/// The check's turn: the old folders are named in Errors, at most every 15 minutes; once none is left the records
/// work again.
pub(crate) fn look(round: &mut Round) {
    let (state_dir, conn, now) = (round.state_dir, &mut *round.conn, round.now);
    let last = keep::Keep::on(conn)
        .note_get("oldstate", "at")
        .ok()
        .flatten()
        .and_then(|at| at.parse::<i64>().ok());
    if last.is_some_and(|at| (0..EVERY).contains(&(now - at))) {
        return;
    }
    let old = OldState { state_dir };
    let folders = old.old_folders();
    for folder in &folders {
        old.name(folder);
    }
    if folders.is_empty() {
        Record::recovered(state_dir, SOURCE);
    }
    let _ = keep::Keep::on(conn).note_put("oldstate", "at", &now.to_string());
}

/// The old state folders are looked for after each check.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::After, look);
}
