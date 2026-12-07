use super::Reviewing;
use prw_types::reponame::RepoName;
use std::collections::BTreeSet;

fn repos(names: &[&str]) -> BTreeSet<RepoName> {
    names.iter().map(|name| name.parse().unwrap()).collect()
}

fn names(list: Vec<RepoName>) -> Vec<String> {
    list.into_iter().map(|name| name.to_string()).collect()
}

#[test]
fn the_first_look_turns_nothing_on() {
    let mut reviewing = Reviewing::default();
    assert_eq!(
        names(reviewing.look(repos(&["orders"]))),
        Vec::<String>::new()
    );
}

#[test]
fn a_repo_turned_on_is_said_once_and_a_second_switch_adds_none() {
    let mut reviewing = Reviewing::default();
    reviewing.look(repos(&["orders"]));
    assert_eq!(
        names(reviewing.look(repos(&["orders", "billing"]))),
        ["billing"]
    );
    assert_eq!(
        names(reviewing.look(repos(&["orders", "billing"]))),
        Vec::<String>::new()
    );
}

#[test]
fn a_repo_turned_off_and_on_again_is_said_again() {
    let mut reviewing = Reviewing::default();
    reviewing.look(repos(&["a"]));
    assert_eq!(names(reviewing.look(repos(&[]))), Vec::<String>::new());
    assert_eq!(names(reviewing.look(repos(&["a"]))), ["a"]);
}

#[test]
fn all_turned_on_says_every_repo() {
    let mut reviewing = Reviewing::default();
    reviewing.look(repos(&[]));
    assert_eq!(names(reviewing.look(repos(&["a", "b"]))), ["a", "b"]);
}
