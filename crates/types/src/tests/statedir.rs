use std::path::Path;

use super::{fresh_dir, StateDir};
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

#[test]
fn two_stems_give_two_empty_folders() {
    let one = fresh_dir("prw-freshdir-one");
    let two = fresh_dir("prw-freshdir-two");
    assert_ne!(one, two);
    for dir in [&one, &two] {
        assert!(dir.is_dir(), "{}", dir.display());
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
    }
    let _ = std::fs::remove_dir_all(&one);
    let _ = std::fs::remove_dir_all(&two);
}

#[test]
fn the_same_stem_gives_the_same_folder_emptied() {
    let first = fresh_dir("prw-freshdir-again");
    std::fs::write(first.join("left.txt"), "from a dead run").unwrap();
    let second = fresh_dir("prw-freshdir-again");
    assert_eq!(first, second);
    assert!(second.is_dir());
    assert_eq!(std::fs::read_dir(&second).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&second);
}

#[test]
fn the_folder_is_named_by_the_stem_and_the_process_id() {
    let dir = fresh_dir("prw-freshdir-name");
    let expected = std::env::temp_dir().join(format!("prw-freshdir-name-{}", std::process::id()));
    assert_eq!(dir, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stem_with_marks_that_a_windows_folder_name_refuses_still_names_a_folder() {
    let dir = fresh_dir("prw-freshdir-a: b/c");
    let expected = std::env::temp_dir().join(format!("prw-freshdir-a- b-c-{}", std::process::id()));
    assert_eq!(dir, expected);
    assert!(dir.is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}
