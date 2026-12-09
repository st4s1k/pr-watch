use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::githost::MockGitHost;
use prw_core::programs::{Fix, MockPrograms};
use prw_types::statedir::StateDir;

use super::{Check, Item, State};
use prw_core::githost::GitHost;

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
        link: "https://cli.github.com",
    });
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));
    let items = Check::new(&state_dir, &programs, None).needed_for("github.com");
    let git = items
        .into_iter()
        .find(|item| item.key == "git")
        .expect("git item");
    assert_eq!(git.state, State::Ok);
    assert_eq!(git.text, "git git version 2.45.0 at /fake/bin/git");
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
    programs.expect_fix().returning(|_| Fix {
        command: Some(vec!["fake-install".into(), "claude".into()]),
        link: "https://docs.claude.com/en/docs/claude-code/setup",
    });
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));
    let items = Check::new(&state_dir, &programs, None).items_for("github.com");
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

fn tools_found() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| Some(PathBuf::from(format!("/fake/bin/{name}"))));
    programs.expect_version().returning(|_| "1.0".to_string());
    programs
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
        .expect_signed_in()
        .with(eq("git.example.test"))
        .returning(|_| false);

    let item = login_item(Some(&account));

    assert_eq!(item.state, State::Missing);
    assert_eq!(item.text, "Not signed in to git.example.test");
}

#[test]
fn a_signed_in_account_is_ok_and_no_account_is_signed_out() {
    let mut account = MockGitHost::new();
    account.expect_signed_in().returning(|_| true);

    assert_eq!(login_item(Some(&account)).state, State::Ok);
    assert_eq!(login_item(None).state, State::Missing);
}

#[test]
fn the_report_names_a_signed_out_account_with_no_gh_fix() {
    let programs = tools_found();
    let mut account = MockGitHost::new();
    account.expect_signed_in().returning(|_| false);
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-install-check-test-missing"));

    let (report, missing) = Check::new(&state_dir, &programs, Some(&account)).report();

    assert!(missing);
    assert!(report.contains("Not signed in to github.com\n"), "{report}");
    assert!(!report.contains("gh auth login"), "{report}");
    assert!(
        report.contains("fix: ticket-workflow install\n"),
        "{report}"
    );
}

#[test]
fn check_lists_antigravity_when_sessions_use_it() {
    let dir = std::env::temp_dir().join(format!("prw-install-agy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    std::fs::write(state_dir.config(), r#"{"sessions": {"cli": "agy"}}"#).unwrap();
    let programs = tools_found();

    let items = Check::new(&state_dir, &programs, None).items_for("github.com");
    let agy = items
        .into_iter()
        .find(|item| item.key == "agy")
        .expect("agy item");
    assert_eq!(agy.state, State::Ok);
    let _ = std::fs::remove_dir_all(&dir);
}
