use crate::common::{Tools, World};
use crate::queueworld::world;
use std::fs;

#[test]
fn two_tools_of_one_name_keep_their_own_folders() {
    let first = Tools::new("twin");
    first.file("mark", "first");
    let second = Tools::new("twin");
    assert_ne!(first.path(), second.path());
    assert!(second.path().is_dir());
    assert_eq!(
        fs::read_to_string(first.path().join("mark")).unwrap(),
        "first"
    );
}

#[test]
fn two_queue_worlds_of_one_name_keep_their_own_folders() {
    let first = world("twin");
    fs::write(first.tmp.join("mark"), "first").unwrap();
    let second = world("twin");
    assert_ne!(first.tmp, second.tmp);
    assert!(second.tmp.is_dir());
    assert_eq!(fs::read_to_string(first.tmp.join("mark")).unwrap(), "first");
}

#[test]
fn two_worlds_of_one_name_keep_their_own_folders() {
    let first = World::new("twin");
    fs::write(first.path().join("mark"), "first").unwrap();
    let second = World::new("twin");
    assert_ne!(first.path(), second.path());
    assert!(second.path().is_dir());
    assert_eq!(
        fs::read_to_string(first.path().join("mark")).unwrap(),
        "first"
    );
}
