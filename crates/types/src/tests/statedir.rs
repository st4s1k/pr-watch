use std::path::{Path, PathBuf};

use super::{fresh_dir, Named, StateDir, StateDirError, TicketWorktree};
use crate::paths::ENTRIES;

fn state() -> StateDir {
    StateDir::from(Path::new("/orders/state"))
}

fn named(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn full(unix: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!("C:{}", unix.replace('/', "\\")))
    } else {
        PathBuf::from(unix)
    }
}

fn flagged(flag: &str) -> Named<'_> {
    Named {
        flag: Some(flag),
        current: Some(full("/w")),
        ..Named::default()
    }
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
        state_dir: Some(full("/srv/first").into()),
        ..second("/srv/second/config.json")
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new(full("/srv/first"))));
}

#[test]
fn the_state_dir_flag_wins_over_both_variables() {
    let flag = full("/srv/flag");
    let named = Named {
        flag: flag.to_str(),
        state_dir: Some(full("/srv/first").into()),
        ..second("/srv/second/config.json")
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new(flag.as_path())));
}

#[test]
fn a_relative_flag_names_a_folder_under_the_current_one() {
    assert_eq!(
        flagged("state").state_dir(),
        Ok(StateDir::new(full("/w/state")))
    );
}

#[test]
fn a_relative_variable_names_a_folder_under_the_current_one() {
    let named = Named {
        state_dir: Some("state".into()),
        current: Some(full("/w")),
        ..Named::default()
    };
    assert_eq!(named.state_dir(), Ok(StateDir::new(full("/w/state"))));
}

#[test]
fn a_dot_names_the_current_folder_itself_with_no_dot_left() {
    let found = flagged(".").state_dir().expect("the current folder");
    assert_eq!(found.as_os_str(), full("/w").as_os_str());
}

#[test]
fn a_folder_beside_the_current_one_keeps_its_two_dots_except_on_windows() {
    let beside = if cfg!(windows) { "/x" } else { "/w/../x" };
    let found = flagged("../x").state_dir().expect("a folder beside");
    assert_eq!(found.as_os_str(), full(beside).as_os_str());
}

#[test]
fn a_full_path_stays_letter_for_letter_and_needs_no_current_folder() {
    let flag = full("/srv//flag/./state/");
    let named = Named {
        flag: flag.to_str(),
        ..Named::default()
    };
    let found = named.state_dir().expect("a full path");
    assert_eq!(found.as_os_str(), flag.as_os_str());
}

#[test]
fn a_relative_folder_with_no_current_folder_is_refused_with_its_value() {
    let by_flag = Named {
        flag: Some("state"),
        home: Some("/home/me".into()),
        ..Named::default()
    };
    let by_variable = Named {
        state_dir: Some("state".into()),
        home: Some("/home/me".into()),
        ..Named::default()
    };
    for named in [by_flag, by_variable] {
        let refused = named.state_dir().expect_err("no folder to start from");
        assert_eq!(refused, StateDirError::NoCurrentFolder("state".into()));
        assert_eq!(
            refused.to_string(),
            "the current folder is not known: name the state folder by its full path: state"
        );
    }
}

#[test]
fn an_empty_flag_still_means_the_current_folder() {
    assert_eq!(flagged("").state_dir(), Ok(StateDir::new(full("/w"))));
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

#[test]
fn a_state_folder_is_in_use_with_a_config_or_a_database_in_it() {
    let folder = StateDir::new(fresh_dir("state-in-use"));
    assert!(!folder.is_in_use().unwrap());
    std::fs::create_dir(folder.join("backups")).unwrap();
    assert!(!folder.is_in_use().unwrap());

    for mark in [folder.config(), folder.db()] {
        std::fs::write(&mark, "").unwrap();
        assert!(folder.is_in_use().unwrap());
        std::fs::remove_file(&mark).unwrap();
    }
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(!folder.is_in_use().unwrap());
}

#[cfg(unix)]
#[test]
fn a_state_folder_whose_link_leads_nowhere_is_not_known_to_be_unused() {
    let place = fresh_dir("state-link-nowhere");
    let folder = StateDir::new(place.join("way"));
    std::os::unix::fs::symlink(place.join("not-there"), &folder).unwrap();

    assert!(folder.is_in_use().is_err());
    std::fs::remove_dir_all(place).unwrap();
}

#[test]
fn a_ticket_worktree_reads_its_repo_and_key_from_the_folders_name() {
    let state = StateDir::new(fresh_dir("prw-ticket-worktrees"));
    let folder = |name: &str| state.checkouts().join("tickets").join(name);
    for name in ["payments-KIT_2-7", "orders-api-PRJ-12", "notes", "PRJ-12"] {
        std::fs::create_dir_all(folder(name)).unwrap();
    }
    std::fs::write(folder("orders-PRJ-3"), "a file").unwrap();
    let read = |repo: &str, key: &str, name: &str| TicketWorktree {
        repo: repo.parse().unwrap(),
        key: key.parse().unwrap(),
        folder: folder(name),
    };

    assert_eq!(
        state.ticket_worktrees().unwrap(),
        [
            read("orders-api", "PRJ-12", "orders-api-PRJ-12"),
            read("payments", "KIT_2-7", "payments-KIT_2-7"),
        ]
    );
    let _ = std::fs::remove_dir_all(&*state);
}

#[test]
fn no_folder_of_ticket_worktrees_is_none_and_one_that_cannot_be_read_is_an_error() {
    let state = StateDir::new(fresh_dir("prw-no-ticket-worktrees"));
    assert_eq!(state.ticket_worktrees().unwrap(), []);

    std::fs::create_dir_all(state.checkouts()).unwrap();
    std::fs::write(state.checkouts().join("tickets"), "a file").unwrap();
    assert!(state.ticket_worktrees().is_err());
    let _ = std::fs::remove_dir_all(&*state);
}
