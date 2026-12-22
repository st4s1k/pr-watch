use std::path::PathBuf;

use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;

pub(crate) struct DefaultFolder;

impl DefaultFolder {
    pub(crate) fn find() -> Option<StateDir> {
        Computer::user_dir().map(|home| StateDir::in_home(&home))
    }

    pub(crate) fn is(state_dir: &StateDir) -> bool {
        Self::find().is_some_and(|default| HostPath::same(state_dir, &default))
    }

    pub(crate) fn is_without_a_link(state_dir: &StateDir) -> bool {
        Self::is(state_dir)
            && !Self::is_link(state_dir)
            && !Self::find().is_some_and(|default| Self::is_link(&default))
    }

    fn is_link(state_dir: &StateDir) -> bool {
        let without_end_slash: PathBuf = state_dir.components().collect();
        without_end_slash.is_symlink()
    }
}
