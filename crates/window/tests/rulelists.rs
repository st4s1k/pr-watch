use prw_window::repostool::ReposAnswer;
use prw_window::rulelists::RuleLists;
use std::borrow::Cow;

fn answer(repos: &[&str], authors: &[&str]) -> ReposAnswer {
    let mut answer = ReposAnswer::default();
    answer.rules.repos = repos.iter().map(ToString::to_string).collect();
    answer.rules.authors = authors.iter().map(ToString::to_string).collect();
    answer
}

#[test]
fn the_repo_list_starts_with_any_repo_then_the_watched_repos_in_their_order() {
    let answer = answer(&["org/web", "org/api"], &[]);
    assert_eq!(
        RuleLists::of(&answer).repos,
        ["any repo", "org/web", "org/api"]
    );
}

#[test]
fn the_author_list_starts_with_anyone_then_the_groups_and_logins_in_their_order() {
    let answer = answer(&[], &["Team", "dora", "ana"]);
    assert_eq!(
        RuleLists::of(&answer).authors,
        ["anyone", "Team", "dora", "ana"]
    );
}

#[test]
fn the_author_picker_shows_only_when_somebody_is_listed() {
    assert!(!RuleLists::of(&answer(&["org/api"], &[])).has_authors());
    assert!(RuleLists::of(&answer(&[], &["dora"])).has_authors());
}

#[test]
fn a_rule_of_a_watched_repo_gets_the_shared_list_without_a_copy() {
    let answer = answer(&["org/web", "org/api"], &[]);
    let lists = RuleLists::of(&answer);
    let options = lists.repo_options("org/api");
    assert!(matches!(options, Cow::Borrowed(_)));
    assert_eq!(*options, ["any repo", "org/web", "org/api"]);
}

#[test]
fn a_rule_for_any_repo_gets_the_shared_list_without_a_copy() {
    let answer = answer(&["org/web"], &[]);
    let lists = RuleLists::of(&answer);
    let options = lists.repo_options("");
    assert!(matches!(options, Cow::Borrowed(_)));
    assert_eq!(*options, ["any repo", "org/web"]);
}

#[test]
fn a_rule_of_a_repo_no_longer_watched_gets_it_last() {
    let answer = answer(&["org/web", "org/api"], &[]);
    let lists = RuleLists::of(&answer);
    assert_eq!(
        *lists.repo_options("org/old"),
        ["any repo", "org/web", "org/api", "org/old"]
    );
    assert_eq!(lists.repos, ["any repo", "org/web", "org/api"]);
}
