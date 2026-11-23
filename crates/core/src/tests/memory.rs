use std::path::Path;

use serde_json::json;

use super::Memory;
use crate::keymap::KeyMap;
use crate::store;

#[test]
fn a_closed_group_fold_is_kept_and_read_back() {
    let conn = store::open(Path::new(":memory:")).expect("an in-memory db");
    let memory = Memory::on(&conn);
    assert_eq!(memory.kept_group_fold("API-7"), None, "never pressed");

    memory.keep_group_fold("API-7", false, 100).unwrap();
    assert_eq!(memory.kept_group_fold("API-7"), Some(false));
    assert_eq!(memory.kept_group_fold("API-8"), None, "one key per group");

    memory.keep_group_fold("API-7", true, 200).unwrap();
    assert_eq!(
        memory.kept_group_fold("API-7"),
        Some(true),
        "the last press"
    );
}

#[test]
fn a_band_fold_is_kept_and_read_back() {
    let conn = store::open(Path::new(":memory:")).expect("an in-memory db");
    let memory = Memory::on(&conn);
    assert_eq!(memory.kept_band_fold("done"), None, "never pressed");

    memory.keep_band_fold("done", false, 100).unwrap();
    assert_eq!(memory.kept_band_fold("done"), Some(false));
    assert_eq!(memory.kept_band_fold("queued"), None, "one key per band");
    assert_eq!(
        memory.kept_group_fold("done"),
        None,
        "a band is no group of My PRs"
    );

    memory.keep_band_fold("done", true, 200).unwrap();
    assert_eq!(memory.kept_band_fold("done"), Some(true), "the last press");
}

#[test]
fn changed_keys_are_kept_and_read_back() {
    let conn = store::open(Path::new(":memory:")).expect("an in-memory db");
    let memory = Memory::on(&conn);
    assert_eq!(memory.kept_keys().unwrap(), KeyMap::default(), "never kept");

    let first = KeyMap::parse(&json!({"check-now": "Cmd+K", "next-tab": ""})).unwrap();
    memory.keep_keys(&first, 100).unwrap();
    assert_eq!(memory.kept_keys().unwrap(), first);

    let second = KeyMap::parse(&json!({"tab-1": "Alt+1"})).unwrap();
    memory.keep_keys(&second, 200).unwrap();
    assert_eq!(
        memory.kept_keys().unwrap(),
        second,
        "the row is replaced whole"
    );
    memory.keep_keys(&second, 300).unwrap();
    assert_eq!(
        memory.kept_keys().unwrap(),
        second,
        "kept twice is the same"
    );

    memory.set("keys", "not json", 400).unwrap();
    assert_eq!(
        memory.kept_keys().unwrap(),
        KeyMap::default(),
        "a broken row is none"
    );
    memory.set("keys", r#"{"x": "K"}"#, 500).unwrap();
    assert_eq!(
        memory.kept_keys().unwrap(),
        KeyMap::default(),
        "a row that breaks a rule is none"
    );
}

#[test]
fn a_failed_read_of_the_keys_is_an_error_and_not_no_keys() {
    let conn = store::open(Path::new(":memory:")).expect("an in-memory db");
    let memory = Memory::on(&conn);
    let kept = KeyMap::parse(&json!({"check-now": "Cmd+K"})).unwrap();
    memory.keep_keys(&kept, 100).unwrap();

    conn.execute("DROP TABLE memory", []).unwrap();
    assert!(
        memory.kept_keys().is_err(),
        "a read that failed must not read as every key at its default"
    );
}
