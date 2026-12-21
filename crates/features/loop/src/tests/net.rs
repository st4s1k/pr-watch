use mockall::predicate::eq;
use prw_core::githost::{GitHost, MockGitHost};
use prw_types::statedir::StateDir;

use super::Place;
use crate::logins::LiveLogins;
use crate::probes::Probes;
use prw_types::fresh_dir;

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

fn probing(account: Option<&dyn GitHost>, probe_github: bool) -> Probes<'_> {
    Probes {
        account,
        probe_github,
        logins: &LiveLogins,
    }
}

#[test]
fn one_unreachable_github_host_of_two_does_not_pause_and_all_gone_pauses() {
    let mut one_gone = MockGitHost::default();
    one_gone
        .expect_unreachable()
        .returning(|host| host == "git.corp.test");
    let state = watching("one-gone");
    assert_eq!(
        Place::waiting_for(&state, &probing(Some(&one_gone), true)),
        None
    );

    let mut both_gone = MockGitHost::default();
    both_gone.expect_unreachable().returning(|_| true);
    assert_eq!(
        Place::waiting_for(&state, &probing(Some(&both_gone), true)),
        Some(Place::GitHub)
    );
    assert_eq!(Place::GitHub.text(), "paused: can't reach GitHub");
}

#[test]
fn zero_watched_repos_is_never_github_gone() {
    let dir = fresh_dir("prw-net-empty");
    std::fs::write(dir.join("config.json"), r#"{"repos": []}"#).unwrap();
    let mut account = MockGitHost::default();
    account.expect_unreachable().times(0);
    assert!(!Place::github_gone(&StateDir::new(&dir), Some(&account)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_host_and_github_com_are_asked_once() {
    let dir = fresh_dir("prw-net-default-host");
    std::fs::write(
        dir.join("config.json"),
        r#"{"repos": [{"repo": "acme/orders"}, {"repo": "acme/billing", "host": "github.com"}]}"#,
    )
    .unwrap();
    let mut account = MockGitHost::default();
    account
        .expect_unreachable()
        .with(eq("github.com"))
        .times(1)
        .returning(|_| true);
    assert!(Place::github_gone(&StateDir::new(&dir), Some(&account)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn waiting_for_skips_rate_limit_unless_probing() {
    let mut account = MockGitHost::default();
    account.expect_unreachable().times(0);
    let state = watching("skip-probe");
    assert_eq!(
        Place::waiting_for(&state, &probing(Some(&account), false)),
        None
    );
}

#[test]
fn each_watched_host_is_asked_once_and_reachable_ones_pause_nothing() {
    let mut all_gone = MockGitHost::default();
    for host in ["github.com", "git.corp.test"] {
        all_gone
            .expect_unreachable()
            .with(eq(host))
            .times(1)
            .returning(|_| true);
    }
    assert!(Place::github_gone(&watching("here-gone"), Some(&all_gone)));

    let mut reachable = MockGitHost::default();
    reachable.expect_unreachable().returning(|_| false);
    assert!(!Place::github_gone(&watching("here"), Some(&reachable)));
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
    assert_eq!(Place::waiting_for(&state, &probing(None, false)), None);

    std::fs::write(&claude, "#!/bin/sh\nexit 1\n").unwrap();
    Providers::look_again();

    assert_eq!(
        Place::waiting_for(&state, &probing(None, false)),
        Some(Place::Claude)
    );
    Providers::clear_cache();
}

#[test]
fn a_press_and_the_health_line_say_a_pause_in_the_same_words() {
    for place in [Place::GitHub, Place::Claude] {
        let watcher = serde_json::json!({"paused": {"since": "2026-11-02T22:00:00Z", "waitingFor": [place.name()], "text": place.text()}});

        let health = crate::chip::Facts::health(&watcher);

        assert_eq!(health["text"], place.cant_reach(), "{health}");
    }
    assert_eq!(Place::GitHub.cant_reach(), "Can't reach GitHub · VPN?");
}
