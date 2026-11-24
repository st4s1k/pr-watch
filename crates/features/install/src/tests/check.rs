use std::path::PathBuf;

use prw_core::programs::{Fix, MockPrograms};
use prw_core::statedir::StateDir;

use super::{Check, State};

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
    let items = Check::with_programs(&state_dir, &programs).needed_for("github.com");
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
    let items = Check::with_programs(&state_dir, &programs).needed_for("github.com");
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
    let items = Check::with_programs(&state_dir, &programs).items_for("github.com");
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
