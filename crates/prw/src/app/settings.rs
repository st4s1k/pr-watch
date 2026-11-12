//! `Settings`: what a check reads of the config of one state folder. The app owns it and asks it, so the check never
//! names the folder.

use prw_core::settings::Repo;
use prw_core::statedir::StateDir;

pub struct Settings {
    state_dir: StateDir,
}

impl Settings {
    pub fn of(state_dir: &StateDir) -> Settings {
        Settings {
            state_dir: state_dir.clone(),
        }
    }

    /// The repos the check watches.
    pub fn watched(&self) -> Vec<Repo> {
        self.state_dir.watched()
    }

    /// The watched repo called `name`.
    pub fn repo_called(&self, name: &str) -> Option<Repo> {
        self.state_dir.repo_called(name)
    }

    pub fn auto_push(&self) -> bool {
        self.state_dir.auto_push()
    }

    pub fn auto_fix(&self) -> bool {
        self.state_dir.auto_fix()
    }

    pub fn auto_merge(&self) -> bool {
        self.state_dir.auto_merge()
    }
}
