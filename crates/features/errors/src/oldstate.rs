use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::process::Failed;
use prw_core::programs::Programs;
use prw_store::check::Round;
use prw_store::keep;
use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;

use crate::{Record, Report};

const SOURCE: &str = "state folder";
const EVERY: i64 = 15 * 60;
const DOCKER: &str = "Docker Desktop";
const LISTER: &str = "ps";

struct OldState<'a> {
    state_dir: &'a StateDir,
    home: Option<PathBuf>,
    programs: &'a dyn Programs,
}

impl OldState<'_> {
    fn old_folders(&self) -> Vec<PathBuf> {
        let state_dir = self.state_dir;
        let mut named: Vec<PathBuf> = Vec::new();
        if let Some(user) = &self.home {
            named.push(user.join("Library/Application Support/PR Watch/state"));
        }
        let settings = Settings::of(state_dir);
        let folder_of = |key: &str| {
            let setting = settings.setting(key);
            let text = setting.as_str()?.trim();
            (!text.is_empty())
                .then(|| HostPath::expand_home(System::current(), text, self.home.as_deref()))
        };
        named.extend(folder_of("state_dir"));
        named.extend(folder_of("tickets_dir").map(|tickets| tickets.join(StateDir::FOLDER)));
        let current = HostPath::canonical_or(state_dir);
        let mut found: Vec<PathBuf> = named
            .iter()
            .filter_map(|folder| HostPath::canonical(folder).ok())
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

    fn users(&self, folder: &str) -> Result<Vec<(u32, String)>, Failed> {
        let mut found = Vec::new();
        let held = format!("={folder}");
        let args = [
            "-Ewwx".to_string(),
            "-o".to_string(),
            "pid=,command=".to_string(),
        ];
        for line in self.programs.ps(&args)?.lines() {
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
                if name != LISTER {
                    found.push((pid, name));
                }
            }
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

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

    fn name(&self, folder: &Path) -> bool {
        let shown = folder.display();
        let Ok(found) = self.users(&shown.to_string()) else {
            return false;
        };
        let mut line = if found.is_empty() {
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
        line.key = Some(format!("{SOURCE}|{shown}"));
        line.send(self.state_dir);
        true
    }
}

pub fn look(round: &mut Round, programs: &dyn Programs) {
    let (state_dir, conn, now) = (round.state_dir, &mut *round.conn, round.now);
    let last = keep::Keep::on(conn)
        .note_get("oldstate", "at")
        .ok()
        .flatten()
        .and_then(|at| at.parse::<i64>().ok());
    if last.is_some_and(|at| (0..EVERY).contains(&(now - at))) {
        return;
    }
    let old = OldState {
        state_dir,
        home: Computer::user_dir(),
        programs,
    };
    let folders = old.old_folders();
    let unread = folders.iter().filter(|folder| !old.name(folder)).count();
    if folders.is_empty() {
        Record::recovered(state_dir, SOURCE);
    }
    if unread > 0 {
        return;
    }
    keep::Keep::on(conn)
        .note_put("oldstate", "at", &now.to_string())
        .or_log("oldstate check time");
}

#[cfg(test)]
#[path = "tests/oldstate.rs"]
mod tests;
