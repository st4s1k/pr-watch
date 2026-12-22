use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use super::Missing;
use prw_core::githost::MockGitHost;
use prw_core::process::Failed;
use prw_core::programs::{Fix, MockPrograms};
use prw_core::reach::Reach;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::MockTicketBoard;
use prw_install::check::{Item, State};
use prw_types::gitlogin::GitLogin;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

fn jira_board(wants_login: bool) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .returning(|| "https://acme.example".into());
    board.expect_sign_in().returning(move || {
        if wants_login {
            Err(SignedOut::NothingSaved)
        } else {
            Ok(())
        }
    });
    board
}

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
        host: None,
    }
}

fn ready() -> Vec<Item> {
    vec![item("git", State::Ok, ""), item("login", State::Ok, "")]
}

fn missing(items: Vec<Item>, watched: usize, jira_wants_login: bool) -> Missing {
    Missing {
        items,
        watched,
        jira_wants_login,
        token_pages: BTreeMap::from([(
            "github.com".to_string(),
            "https://github.com/settings/tokens/new".to_string(),
        )]),
        provider: crate::providerprompt::ProviderPrompt::Ready,
        provider_targets: Vec::new(),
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
    assert_eq!(rows[0]["button"], json!("Open Settings › Accounts"));
}

#[test]
fn a_computer_not_signed_in_gives_the_token_row_with_its_link() {
    let items = vec![
        item("git", State::Ok, ""),
        item("login", State::Missing, ""),
    ];
    let found = missing(items, 1, false);
    let rows = rows(&found);
    assert_eq!(keys(&found), ["login"]);
    assert_eq!(rows[0]["token"], json!("github.com"));
    assert_eq!(
        rows[0]["tokenPage"],
        json!("https://github.com/settings/tokens/new")
    );
    assert_eq!(rows[0]["button"], json!(""));
    assert_eq!(rows[0]["after"], json!(""));
}

#[test]
fn a_sign_in_that_failed_for_lack_of_a_network_gives_no_sign_in_row() {
    let items = vec![item("git", State::Ok, ""), item("login", State::Unread, "")];
    assert_eq!(
        keys(&missing(items, 1, false)),
        Vec::<String>::new(),
        "the sign-in may be fine: GitHub did not answer"
    );
}

#[test]
fn the_rows_come_in_the_order_git_sign_in_repo_jira() {
    let items = vec![
        item("git", State::Missing, "https://git-scm.com"),
        item("login", State::Missing, ""),
    ];
    assert_eq!(
        keys(&missing(items, 0, true)),
        ["git", "login", "repo", "jira"]
    );
}

#[test]
fn a_missing_git_gives_the_git_row_with_its_words_and_the_fix_link() {
    let items = vec![
        item("git", State::Missing, "https://git-scm.com/downloads"),
        item("login", State::Ok, ""),
    ];
    let found = missing(items, 1, false);
    let rows = rows(&found);
    assert_eq!(keys(&found), ["git"]);
    assert_eq!(rows[0]["title"], json!("git is not installed"));
    assert_eq!(rows[0]["button"], json!("Install git"));
    assert_eq!(
        rows[0]["say"],
        json!("PR Watch uses git to read your code.")
    );
    assert_eq!(rows[0]["link"], json!("https://git-scm.com/downloads"));
    assert_eq!(rows[0]["after"], json!(""));
}

#[test]
fn an_optional_tool_is_never_a_row() {
    let mut items = ready();
    items.push(item("claude", State::Optional, "https://claude.com"));
    items.push(item("docker", State::Optional, "https://docker.com"));
    assert_eq!(keys(&missing(items, 1, false)), Vec::<String>::new());
}

#[test]
fn provider_none_multi_provider_row_has_no_command() {
    let found = Missing {
        provider: crate::providerprompt::ProviderPrompt::None,
        provider_targets: vec![prw_core::cli::Cli::Claude, prw_core::cli::Cli::Agy],
        ..missing(ready(), 1, false)
    };
    let rows = rows(&found);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["key"], json!("provider-none"));
    assert!(rows[0].get("command").is_none(), "{rows:?}");
}

fn saved(name: &str, config: &str, _jira_login: bool) -> StateDir {
    let folder = std::env::temp_dir().join(format!("prw-welcome-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let home = folder.join("home");
    fs::create_dir_all(&home).expect("a home");
    fs::create_dir_all(folder.join("state")).expect("a state folder");
    std::env::set_var("HOME", &home);
    let state_dir = StateDir::new(folder.join("state"));
    fs::write(state_dir.config(), config).expect("a config");
    state_dir
}

fn needed_tools_found() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .withf(|name| name == "git")
        .returning(|name| Some(PathBuf::from(name)));
    programs.expect_version().returning(|_| "1.0".to_string());
    programs
        .expect_mac_name()
        .returning(|| "Ann's Mac".to_string());
    programs
}

fn answering(login: fn() -> Result<Option<GitLogin>, Failed>) -> MockGitHost {
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(move |_| login());
    account
        .expect_token_page()
        .returning(|host, _| format!("https://{host}/tokens"));
    account
}

#[test]
fn a_read_checks_only_the_three_things_it_uses() {
    let state_dir = saved("three", "{}", false);
    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .times(1)
        .returning(|_| Ok("octo".parse().ok()));

    let found = Missing::of(
        &state_dir,
        &needed_tools_found(),
        Some(&account),
        &jira_board(false),
        true,
    );

    assert_eq!(keys(&found), ["repo"]);
}

#[test]
fn the_sign_in_row_comes_only_when_github_says_there_is_no_login() {
    let state_dir = saved("signed-out", r#"{"repos": [{"repo": "acme/api"}]}"#, false);
    let programs = needed_tools_found();
    let shown = |account: &MockGitHost| {
        keys(&Missing::of(
            &state_dir,
            &programs,
            Some(account),
            &jira_board(false),
            true,
        ))
    };

    assert_eq!(shown(&answering(|| Ok(None))), ["login"]);
    let locked = || {
        Err(Failed::Reach {
            reach: Reach::Turned,
            why: "the keychain did not give the GitHub token: it is locked".into(),
        })
    };
    assert_eq!(shown(&answering(locked)), Vec::<String>::new());
    assert_eq!(
        shown(&answering(|| Err(Failed::TimedOut))),
        Vec::<String>::new()
    );
}

#[test]
fn a_jira_site_has_its_row_only_while_no_login_is_saved() {
    let config = r#"{"repos": [{"repo": "acme/api"}], "jira_site": "https://acme.example"}"#;
    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .returning(|_| Ok("octo".parse().ok()));
    let programs = needed_tools_found();

    for (name, login, rows) in [
        ("jira-none", false, &["jira"][..]),
        ("jira-saved", true, &[]),
    ] {
        let state_dir = saved(name, config, login);
        let found = Missing::of(
            &state_dir,
            &programs,
            Some(&account),
            &jira_board(!login),
            true,
        );
        assert_eq!(keys(&found), rows);
        let skipped = Missing::of(
            &state_dir,
            &programs,
            Some(&account),
            &jira_board(!login),
            false,
        );
        assert_eq!(keys(&skipped), Vec::<String>::new());
    }
}

#[test]
fn both_signed_in_and_unset_gives_the_default_provider_pick_row() {
    let pick = Missing {
        provider: crate::providerprompt::ProviderPrompt::Pick,
        ..missing(ready(), 0, false)
    };
    let shown = rows(&pick);
    assert_eq!(keys(&pick), ["provider-pick", "repo"]);
    assert_eq!(shown[0]["title"], json!("Pick the default provider"));
    assert_eq!(shown[0]["choices"][0]["label"], json!("Use Claude Code"));
    assert_eq!(shown[0]["choices"][1]["label"], json!("Use Antigravity"));
}

#[test]
fn neither_signed_in_gives_a_row_to_open_ai_provider_settings() {
    let none = Missing {
        provider: crate::providerprompt::ProviderPrompt::None,
        ..missing(ready(), 0, false)
    };
    let shown = rows(&none);
    assert_eq!(keys(&none), ["provider-none", "repo"]);
    assert_eq!(shown[0]["title"], json!("No AI provider signed in"));
    assert_eq!(shown[0]["button"], json!("Open Settings › AI provider"));
}
