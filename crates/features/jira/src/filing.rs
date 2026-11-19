//! Where `prw jira sync` files a story: the folder that exists, else a new one under the service or `_external/`.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::computer::Computer;
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};

const EXTERNAL: &str = "_external";

/// The tickets folder and where stories are filed in it.
pub struct Filing {
    dir: PathBuf,
}

impl Filing {
    /// The tickets folder, from Settings' `tickets_dir`; `~/` is the home.
    pub fn of(state_dir: &StateDir) -> Result<Self, Failure> {
        let dir = Settings::of(state_dir).setting("tickets_dir");
        let dir = dir.as_str().unwrap_or("").trim();
        if dir.is_empty() {
            return Err(usage(
                "tickets_dir is not set: set it in Settings to say where ticket folders go",
            ));
        }
        let dir = match dir.strip_prefix("~/") {
            Some(rest) => Computer::user_dir().unwrap_or_default().join(rest),
            None => PathBuf::from(dir),
        };
        Ok(Self { dir })
    }

    /// The folder itself.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A service is ours when it is the folder part of a watched repo's `owner/repo`, else when the story's own Team is
    /// our team (an unset `jira_team` never matches).
    pub fn is_ours(listed: &[String], service: &str, team: &str, our_team: &str) -> bool {
        listed.iter().any(|name| name == service) || (!our_team.is_empty() && team == our_team)
    }

    /// The words printed when a story goes under `_external/`.
    pub fn why_external(service: &str, root: &str, team: &str, our_team: &str) -> String {
        let show = |text: &str, none: &'static str| {
            if text.is_empty() {
                none.to_string()
            } else {
                text.to_string()
            }
        };
        format!(
            "Service {service} is not ours and the Team of {root} is '{}', not {}, so it goes under _external/",
            show(team, "<absent>"),
            show(our_team, "<unset>")
        )
    }

    fn folders(of: &Path) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(of)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        found.sort();
        found
    }

    /// `<base>/<root>` and `<base>/<epic>/<root>` for each folder `base` holds.
    fn under(service_folder: &Path, root: &str, found: &mut Vec<PathBuf>) {
        if service_folder.join(root).is_dir() {
            found.push(service_folder.join(root));
        }
        for epic in Self::folders(service_folder) {
            if epic.join(root).is_dir() {
                found.push(epic.join(root));
            }
        }
    }

    /// The story's folder that exists under the tickets folder: one that holds a `WORK.md`, else one outside `_external`,
    /// else the first by path.
    pub fn existing(&self, root: &str) -> Option<PathBuf> {
        let mut found = Vec::new();
        for top in Self::folders(&self.dir) {
            if top.file_name().is_some_and(|name| name == EXTERNAL) {
                Self::folders(&top)
                    .iter()
                    .for_each(|service| Self::under(service, root, &mut found));
            } else {
                Self::under(&top, root, &mut found);
            }
        }
        found
            .iter()
            .find(|path| path.join("WORK.md").is_file())
            .or_else(|| found.iter().find(|path| !self.is_external(path)))
            .or_else(|| found.first())
            .cloned()
    }

    /// Whether a folder sits under `<tickets>/_external/`.
    pub fn is_external(&self, dir: &Path) -> bool {
        dir.strip_prefix(&self.dir)
            .is_ok_and(|rel| rel.starts_with(EXTERNAL))
    }

    /// The place for a story with no folder yet.
    pub fn fresh(&self, service: &str, ours: bool) -> PathBuf {
        if ours {
            self.dir.join(service)
        } else {
            self.dir.join(EXTERNAL).join(service)
        }
    }
}
