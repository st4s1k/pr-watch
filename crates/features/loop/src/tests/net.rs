use mockall::predicate::eq;
use prw_core::githost::MockGitHost;
use prw_types::statedir::StateDir;

use super::Place;

fn watching(name: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-net-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}, {"repo": "acme/billing"},
            {"repo": "corp/tools", "host": "git.corp.test"}]}"#,
    )
    .unwrap();
    StateDir::new(dir)
}

#[test]
fn an_unreachable_github_host_pauses_the_check_for_github() {
    let mut account = MockGitHost::new();
    account
        .expect_unreachable()
        .returning(|host| host == "git.corp.test");
    let state = watching("gone");
    assert_eq!(
        Place::waiting_for(&state, Some(&account), true),
        Some(Place::GitHub)
    );
    assert_eq!(Place::GitHub.text(), "paused: can't reach GitHub");
}

#[test]
fn waiting_for_skips_rate_limit_unless_probing() {
    let mut account = MockGitHost::new();
    account.expect_unreachable().times(0);
    let state = watching("skip-probe");
    assert_eq!(Place::waiting_for(&state, Some(&account), false), None);
}

#[test]
fn each_watched_host_is_asked_once_and_reachable_ones_pause_nothing() {
    let mut account = MockGitHost::new();
    for host in ["github.com", "git.corp.test"] {
        account
            .expect_unreachable()
            .with(eq(host))
            .times(1)
            .returning(|_| false);
    }
    assert!(!Place::github_gone(&watching("here"), Some(&account)));
}

#[test]
fn with_no_gh_github_is_never_called_gone() {
    assert!(!Place::github_gone(&watching("nogh"), None));
}

#[cfg(unix)]
#[test]
fn a_sign_in_check_that_gets_no_answer_while_the_servers_are_gone_still_pauses_the_check() {
    use prw_core::cli::providers::Providers;
    use std::os::unix::fs::PermissionsExt;

    let state = watching("claude-gone");
    let bin = state.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let claude = bin.join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\necho '{\"loggedIn\":true,\"email\":\"lena@acme.test\"}'\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("PRW_CLAUDE_URL", "http://127.0.0.1:1/");
    Providers::clear_cache();
    assert_eq!(Place::waiting_for(&state, None, false), None);

    std::fs::write(&claude, "#!/bin/sh\nexit 1\n").unwrap();
    Providers::look_again();

    assert_eq!(Place::waiting_for(&state, None, false), Some(Place::Claude));
    Providers::clear_cache();
}
