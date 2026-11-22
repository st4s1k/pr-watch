use super::Missing;
use prw_core::programs::Fix;
use prw_install::check::{Item, State};
use serde_json::{json, Value};

fn item(key: &'static str, state: State, link: &'static str) -> Item {
    let fix = (!link.is_empty()).then_some(Fix {
        command: None,
        link,
    });
    Item {
        key,
        state,
        text: String::new(),
        fix,
    }
}

/// A computer where all three tools are fine.
fn ready() -> Vec<Item> {
    vec![
        item("git", State::Ok, ""),
        item("gh", State::Ok, ""),
        item("login", State::Ok, ""),
    ]
}

fn missing(items: Vec<Item>, watched: usize, jira_wants_login: bool) -> Missing {
    Missing {
        items,
        watched,
        jira_wants_login,
        github_gone: false,
    }
}

fn rows(missing: &Missing) -> Vec<Value> {
    missing.answer()["rows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn keys(missing: &Missing) -> Vec<String> {
    rows(missing)
        .iter()
        .map(|row| row["key"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_world_with_no_github_cli_gives_its_row_and_a_waiting_sign_in() {
    let items = vec![
        item("git", State::Ok, ""),
        item("gh", State::Missing, "https://cli.github.com"),
    ];
    let found = missing(items, 1, false);
    let rows = rows(&found);
    assert_eq!(keys(&found), ["gh", "login"]);
    assert_eq!(rows[0]["title"], json!("GitHub CLI is not installed"));
    assert_eq!(rows[0]["button"], json!("Install GitHub CLI"));
    assert_eq!(rows[0]["link"], json!("https://cli.github.com"));
    assert_eq!(rows[0]["after"], json!(""));
    assert_eq!(rows[1]["button"], json!(""), "the sign-in waits: no button");
    assert_eq!(
        rows[1]["after"],
        json!("After the GitHub CLI is installed.")
    );
}

#[test]
fn a_world_with_nothing_missing_gives_no_rows() {
    assert_eq!(rows(&missing(ready(), 2, false)), Vec::<Value>::new());
}

#[test]
fn no_watched_repo_gives_the_repo_row() {
    let found = missing(ready(), 0, false);
    let rows = rows(&found);
    assert_eq!(keys(&found), ["repo"]);
    assert_eq!(rows[0]["title"], json!("No repo is watched"));
    assert_eq!(rows[0]["button"], json!("Add repo"));
}

#[test]
fn a_jira_site_with_no_login_gives_the_jira_row() {
    let found = missing(ready(), 1, true);
    let rows = rows(&found);
    assert_eq!(keys(&found), ["jira"]);
    assert_eq!(rows[0]["title"], json!("Jira: no login saved"));
    assert_eq!(rows[0]["button"], json!("Open Settings › Jira"));
}

#[test]
fn a_computer_not_signed_in_gives_the_sign_in_row_with_its_button() {
    let items = vec![
        item("git", State::Ok, ""),
        item("gh", State::Ok, ""),
        item("login", State::Missing, ""),
    ];
    let found = missing(items, 1, false);
    let rows = rows(&found);
    assert_eq!(keys(&found), ["login"]);
    assert_eq!(rows[0]["button"], json!("Sign in to GitHub"));
    assert_eq!(rows[0]["after"], json!(""));
}

#[test]
fn a_sign_in_that_failed_for_lack_of_a_network_gives_no_sign_in_row() {
    let items = vec![
        item("git", State::Ok, ""),
        item("gh", State::Ok, ""),
        item("login", State::Missing, ""),
    ];
    let offline = Missing {
        github_gone: true,
        ..missing(items, 1, false)
    };
    assert_eq!(
        keys(&offline),
        Vec::<String>::new(),
        "the sign-in may be fine: GitHub did not answer"
    );
}

#[test]
fn the_rows_come_in_the_order_git_gh_sign_in_repo_jira() {
    let items = vec![
        item("git", State::Missing, "https://git-scm.com"),
        item("gh", State::Missing, "https://cli.github.com"),
    ];
    assert_eq!(
        keys(&missing(items, 0, true)),
        ["git", "gh", "login", "repo", "jira"]
    );
}

#[test]
fn an_optional_tool_is_never_a_row() {
    let mut items = ready();
    items.push(item("claude", State::Optional, "https://claude.com"));
    items.push(item("docker", State::Optional, "https://docker.com"));
    assert_eq!(keys(&missing(items, 1, false)), Vec::<String>::new());
}
