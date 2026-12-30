use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::githost::MockGitHost;
use prw_core::process::Failed;
use prw_core::programs::{Fix, MockPrograms};
use prw_core::reach::Reach;
use prw_types::gitlogin::GitLogin;
use prw_types::statedir::StateDir;

use super::{Check, Item, State};
use prw_core::githost::GitHost;
use prw_types::fresh_dir;

#[test]
fn found_tool_reports_ok_with_version_and_path() {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "git").then(|| PathBuf::from("/fake/bin/git")));
    programs
        .expect_version()
        .returning(|_| "git version 2.45.0".to_string());
    programs.expect_fix().returning(|_| Fix {
        command: None,
        link: "https://git-scm.com/downloads",
    });
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));
    let items = Check::new(&state_dir, &programs, None).needed_for("github.com");
    let git = items
        .into_iter()
        .find(|item| item.key == "git")
        .expect("git item");
    assert_eq!(git.state, State::Ok);
    assert_eq!(git.text, "git version 2.45.0 at /fake/bin/git");
    assert!(git.fix.is_none());
}

#[test]
fn missing_needed_tool_reports_missing_with_fix() {
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs.expect_fix().returning(|_| Fix {
        command: Some(vec!["fake-install".into(), "git".into()]),
        link: "https://git-scm.com/downloads",
    });
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));
    let items = Check::new(&state_dir, &programs, None).needed_for("github.com");
    let git = items
        .into_iter()
        .find(|item| item.key == "git")
        .expect("git item");
    assert_eq!(git.state, State::Missing);
    assert_eq!(
        git.fix.as_ref().map(Fix::text).as_deref(),
        Some("fake-install git")
    );
}

#[test]
fn missing_optional_tool_reports_optional_with_fix() {
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_sign_in()
        .returning(|cli, state| cli.provider().login_status(state));
    programs.expect_fix().returning(|_| Fix {
        command: Some(vec!["fake-install".into(), "claude".into()]),
        link: "https://docs.claude.com/en/docs/claude-code/setup",
    });
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));
    let items =
        Check::new(&state_dir, &programs, None).items_for_hosts(&["github.com".to_string()]);
    let claude = items
        .into_iter()
        .find(|item| item.key == "claude")
        .expect("claude item");
    assert_eq!(claude.state, State::Optional);
    assert_eq!(
        claude.fix.as_ref().map(Fix::text).as_deref(),
        Some("fake-install claude")
    );
}

fn tools_on_path() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| Some(PathBuf::from(format!("/fake/bin/{name}"))));
    programs.expect_version().returning(|_| "1.0".to_string());
    programs
}

pub(crate) fn tools_found() -> MockPrograms {
    let mut programs = tools_on_path();
    programs
        .expect_sign_in()
        .returning(|cli, state| cli.provider().login_status(state));
    programs
}

fn answering(login: fn() -> Result<Option<GitLogin>, Failed>) -> MockGitHost {
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(move |_| login());
    account
}

fn login_item(account: Option<&dyn GitHost>) -> Item {
    let programs = tools_found();
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));
    let items = Check::new(&state_dir, &programs, account).needed_for("git.example.test");
    items
        .into_iter()
        .find(|item| item.key == "login")
        .expect("a login item")
}

#[test]
fn a_signed_out_account_is_missing_its_sign_in() {
    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .with(eq("git.example.test"))
        .returning(|_| Ok(None));

    let item = login_item(Some(&account));

    assert_eq!(item.state, State::Missing);
    assert_eq!(item.text, "Not signed in to git.example.test");
}

pub(crate) fn signed_in() -> MockGitHost {
    let mut account = answering(|| Ok("octo".parse().ok()));
    account
        .expect_login()
        .returning(|_| Ok("octo".parse().unwrap()));
    account.expect_unreadable().returning(|_, _| None);
    account
}

#[test]
fn a_signed_in_account_is_ok_and_no_account_is_signed_out() {
    let account = signed_in();

    assert_eq!(login_item(Some(&account)).state, State::Ok);
    assert_eq!(login_item(None).state, State::Missing);
}

#[test]
fn a_host_that_could_not_be_asked_is_neither_signed_in_nor_missing() {
    let account = answering(|| {
        Err(Failed::Reach {
            reach: Reach::Turned,
            why: "the keychain is locked".into(),
        })
    });

    let item = login_item(Some(&account));

    assert_eq!(item.state, State::Unread);
    assert_eq!(
        item.text,
        "git.example.test could not be asked: the keychain is locked"
    );
}

#[test]
fn the_report_names_a_signed_out_account_with_install_fix() {
    let programs = tools_found();
    let account = answering(|| Ok(None));
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));

    let (report, missing) = Check::new(&state_dir, &programs, Some(&account)).report();

    assert!(missing);
    assert!(report.contains("Not signed in to github.com\n"), "{report}");
    assert!(
        report.contains("fix: ticket-workflow install\n"),
        "{report}"
    );
}

#[test]
fn check_lists_antigravity_when_sessions_use_it() {
    let dir = fresh_dir("prw-install-agy");
    let state_dir = StateDir::new(&dir);
    std::fs::write(state_dir.config(), r#"{"sessions": {"cli": "agy"}}"#).unwrap();
    let programs = tools_found();

    let items =
        Check::new(&state_dir, &programs, None).items_for_hosts(&["github.com".to_string()]);
    let agy = items
        .into_iter()
        .find(|item| item.key == "agy")
        .expect("agy item");
    assert_eq!(agy.state, State::Ok);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn items_for_gates_claude_and_agy_symmetrically_on_used_clis() {
    let dir = std::env::temp_dir().join(format!("prw-install-sym-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    prw_core::cli::providers::Providers::clear_cache();

    let agy_dir = dir.join("agy");
    std::fs::create_dir_all(&agy_dir).unwrap();
    let agy_state = StateDir::new(&agy_dir);
    std::fs::write(agy_state.config(), r#"{"sessions": {"cli": "agy"}}"#).unwrap();
    let mut programs = tools_on_path();
    programs
        .expect_sign_in()
        .returning(|_, _| LoginStatus::SignedOut("signed out".into()));
    let agy_items =
        Check::new(&agy_state, &programs, None).items_for_hosts(&["github.com".to_string()]);

    prw_core::cli::providers::Providers::clear_cache();
    let claude_dir = dir.join("claude-state");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let claude_state = StateDir::new(&claude_dir);
    std::fs::write(claude_state.config(), r#"{"sessions": {"cli": "claude"}}"#).unwrap();
    let claude_items =
        Check::new(&claude_state, &programs, None).items_for_hosts(&["github.com".to_string()]);

    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(agy_items.iter().any(|item| item.key == "agy"));
    assert!(!agy_items.iter().any(|item| item.key == "claude"));
    assert!(claude_items.iter().any(|item| item.key == "claude"));
    assert!(!claude_items.iter().any(|item| item.key == "agy"));
}

#[test]
fn fresh_setup_checks_both_claude_and_antigravity() {
    let dir = fresh_dir("prw-install-fresh-both");
    let state_dir = StateDir::new(&dir);
    let programs = tools_found();
    let items =
        Check::new(&state_dir, &programs, None).items_for_hosts(&["github.com".to_string()]);
    assert!(items.iter().any(|item| item.key == "claude"));
    assert!(items.iter().any(|item| item.key == "agy"));
    let _ = std::fs::remove_dir_all(&dir);
}
