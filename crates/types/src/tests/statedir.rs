use std::path::Path;

use super::StateDir;
use crate::paths::ENTRIES;

fn state() -> StateDir {
    StateDir::from(Path::new("/orders/state"))
}

fn named(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn the_settings_lock_is_a_file_beside_the_settings() {
    assert_eq!(
        state().config_lock(),
        Path::new("/orders/state/config.json.lock")
    );
}

#[test]
fn every_lock_file_the_state_folder_names_has_a_row_in_the_table() {
    let state = state();
    let locks = [
        state.app_lock(),
        state.rebase_lock(),
        state.push_lock(),
        state.comment_lock(),
        state.config_lock(),
    ];
    for lock in locks {
        let name = named(&lock);
        assert!(
            ENTRIES.iter().any(|row| row.path == name),
            "no table row for {name}"
        );
    }
}
