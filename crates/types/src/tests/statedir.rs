use std::path::Path;

use super::{fresh_dir, Named, StateDir, StateDirError};
use crate::paths::ENTRIES;

fn state() -> StateDir {
    StateDir::from(Path::new("/orders/state"))
}

fn named(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn second(config: &str) -> Named<'static> {
    Named {
        config: Some(config.into()),
        home: Some("/home/me".into()),
        ..Named::default()
    }
}

#[test]
fn with_nothing_named_the_state_is_in_the_home_folder() {
    let named = Named {
        home: Some("/home/me".into()),
        ..Named::default()
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new("/home/me/.pr-watch")));
    assert_eq!(Named::default().state_dir(), Err(StateDirError::NoHome));
}

#[test]
fn a_named_config_file_makes_its_folder_the_state_folder() {
    assert_eq!(
        second("/srv/second/config.json").state_dir(),
        Ok(StateDir::new("/srv/second"))
    );
}

#[test]
fn a_config_file_named_without_its_full_path_is_refused() {
    for value in ["config.json", "./config.json", "second/config.json"] {
        assert_eq!(
            second(value).state_dir(),
            Err(StateDirError::NotAConfigFile(value.into()))
        );
    }
}

#[test]
fn the_state_dir_variable_wins_over_a_named_config_file() {
    let named = Named {
        state_dir: Some("/srv/first".into()),
        ..second("/srv/second/config.json")
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new("/srv/first")));
}

#[test]
fn the_state_dir_flag_wins_over_both_variables() {
    let named = Named {
        flag: Some("/srv/flag"),
        state_dir: Some("/srv/first".into()),
        ..second("/srv/second/config.json")
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new("/srv/flag")));
}

#[test]
fn empty_variables_name_nothing() {
    let named = Named {
        state_dir: Some("".into()),
        ..second("")
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new("/home/me/.pr-watch")));
}

#[test]
fn a_config_variable_that_names_another_file_is_refused_with_its_value() {
    let refused = second("/srv/second/other.json")
        .state_dir()
        .expect_err("other.json is no config.json");
    assert_eq!(
        refused.to_string(),
        "PR_WATCH_CONFIG must name a config.json file by its full path: /srv/second/other.json"
    );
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
