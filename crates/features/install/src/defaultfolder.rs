use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;

pub(crate) struct DefaultFolder;

impl DefaultFolder {
    pub(crate) fn is(state_dir: &StateDir) -> bool {
        Computer::user_dir()
            .is_some_and(|home| HostPath::same(state_dir, &home.join(StateDir::FOLDER)))
    }
}
