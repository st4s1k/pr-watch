//! `Settings`: what a check reads of the config of one state folder. The app owns it and asks it, so the check never
//! names the folder.
use std::path::{Path, PathBuf};

use prw_core::settings::{self, Repo};

pub struct Settings {
    state_dir: PathBuf,
}

impl Settings {
    pub fn of(state_dir: &Path) -> Settings {
        Settings {
            state_dir: state_dir.to_path_buf(),
        }
    }

    /// The repos the check watches.
    pub fn watched(&self) -> Vec<Repo> {
        settings::watched(&self.state_dir)
    }

    /// The watched repo called `name`.
    pub fn repo_called(&self, name: &str) -> Option<Repo> {
        settings::repo_called(&self.state_dir, name)
    }

    pub fn auto_push(&self) -> bool {
        settings::auto_push(&self.state_dir)
    }

    pub fn auto_fix(&self) -> bool {
        settings::auto_fix(&self.state_dir)
    }

    pub fn auto_merge(&self) -> bool {
        settings::auto_merge(&self.state_dir)
    }
}
