use std::fs;
use std::path::{Component, Path, PathBuf};

use prw_core::config::Settings;
use prw_types::computer::Computer;
use prw_types::failure::{usage, Failure};
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use prw_types::System;

const EXTERNAL: &str = "_external";

pub struct Filing {
    dir: PathBuf,
}

impl Filing {
    pub fn of(state_dir: &StateDir) -> Result<Self, Failure> {
        let dir = Settings::of(state_dir).setting("tickets_dir");
        let dir = dir.as_str().unwrap_or("").trim();
        if dir.is_empty() {
            return Err(usage(
                "tickets_dir is not set: set it in Settings to say where ticket folders go",
            ));
        }
        Ok(Self::at(dir, Computer::user_dir().as_deref()))
    }

    fn at(setting: &str, home: Option<&Path>) -> Self {
        Self {
            dir: HostPath::expand_home(System::current(), setting, home),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn is_ours(listed: &[String], service: &str, team: &str, our_team: &str) -> bool {
        listed.iter().any(|name| name == service) || (!our_team.is_empty() && team == our_team)
    }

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

    pub fn existing(&self, root: &str) -> Option<PathBuf> {
        let mut found = Vec::new();
        for top in Self::folders(&self.dir) {
            if top.file_name().is_some_and(|name| name == EXTERNAL) {
                for service in Self::folders(&top) {
                    Self::under(&service, root, &mut found);
                }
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

    pub fn is_external(&self, dir: &Path) -> bool {
        dir.strip_prefix(&self.dir)
            .is_ok_and(|rel| rel.starts_with(EXTERNAL))
    }

    pub fn safe_segment(service: &str) -> Result<&str, Failure> {
        if service.is_empty()
            || service.contains(['/', '\\', '\0'])
            || matches!(service, "." | "..")
            || Path::new(service).is_absolute()
        {
            return Err(usage(format!("invalid service name: {service}")));
        }
        let mut parts = Path::new(service).components();
        if !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        ) {
            return Err(usage(format!("invalid service name: {service}")));
        }
        Ok(service)
    }

    pub fn fresh(&self, service: &str, ours: bool) -> Result<PathBuf, Failure> {
        let segment = Self::safe_segment(service)?;
        let base = if ours {
            self.dir.clone()
        } else {
            self.dir.join(EXTERNAL)
        };
        let joined = base.join(segment);
        if joined.parent() != Some(base.as_path()) {
            return Err(usage(format!("invalid service name: {service}")));
        }
        Ok(joined)
    }
}

#[cfg(test)]
#[path = "tests/filing.rs"]
mod tests;
