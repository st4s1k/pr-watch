use prw_answers::uninstall::AppFate;
use prw_types::statedir::StateDir;

use crate::defaultfolder::DefaultFolder;

pub struct SharedApp;

impl SharedApp {
    pub fn after_uninstall(state_dir: &StateDir) -> AppFate {
        if DefaultFolder::is(state_dir) || !Self::may_serve_the_first_copy() {
            AppFate::Goes
        } else {
            AppFate::Stays
        }
    }

    fn may_serve_the_first_copy() -> bool {
        DefaultFolder::find().is_none_or(|first| first.is_in_use().unwrap_or(true))
    }
}
