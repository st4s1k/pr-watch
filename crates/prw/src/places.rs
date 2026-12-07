use std::path::{Path, PathBuf};

use prw_guard::Place;
use prw_settings::file::ConfigFile;
use prw_settings::refs::RefRepos;
use prw_types::statedir::StateDir;

pub(crate) struct Places {
    state_dir: StateDir,
}

impl Places {
    pub(crate) fn locate(path: &Path) -> Option<Place> {
        let state_dir = StateDir::find(None).ok()?;
        Places { state_dir }.of(path)
    }

    fn of(&self, path: &Path) -> Option<Place> {
        let target = Self::real(path);
        let holds = |folder: &Path| target.starts_with(Self::real(folder));
        RefRepos::of(&self.state_dir)
            .folders()
            .into_iter()
            .find_map(|(folder, name)| holds(Path::new(&folder)).then_some(Place::Ref(name)))
            .or_else(|| self.watched_clone(&holds))
            .or_else(|| holds(&self.state_dir.checkouts()).then_some(Place::Checkouts))
            .or_else(|| holds(&self.state_dir.tickets()).then_some(Place::TicketNotes))
    }

    fn watched_clone(&self, holds: &dyn Fn(&Path) -> bool) -> Option<Place> {
        let raw = ConfigFile::of(&self.state_dir).read_or_empty();
        prw_settings::repos::listed(&raw)
            .into_iter()
            .filter(|row| !row.folder.is_empty())
            .find(|row| holds(&ConfigFile::expand(&row.folder)))
            .map(|row| {
                let mut parts: Vec<&str> = row.repo.rsplit('/').take(2).collect();
                parts.reverse();
                Place::Watched(parts.join("/"))
            })
    }

    fn real(folder: &Path) -> PathBuf {
        std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf())
    }
}
