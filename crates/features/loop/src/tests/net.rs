use mockall::predicate::eq;
use prw_core::githost::{GitHost, MockGitHost};
use prw_types::statedir::StateDir;

use super::Place;
use crate::logins::MockLogins;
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

fn probing<'a>(
    account: Option<&'a dyn GitHost>,
    probe_github: bool,
    logins: &'a MockLogins,
) -> Probes<'a> {
    Probes {
        account,
        probe_github,
        logins,
    }
}

fn claude(gone: bool) -> MockLogins {
    let mut logins = MockLogins::new();
    logins.expect_claude_gone().return_const(gone);
    logins
}

#[test]
fn one_unreachable_github_host_of_two_does_not_pause_and_all_gone_pauses() {
    let mut one_gone = MockGitHost::default();
    one_gone
        .expect_unreachable()
        .returning(|host| host == "git.corp.test");
    let state = watching("one-gone");
    let here = claude(false);
    assert_eq!(
        Place::waiting_for(&state, &probing(Some(&one_gone), true, &here)),
        None
    );

    let mut both_gone = MockGitHost::default();
    both_gone.expect_unreachable().returning(|_| true);
    assert_eq!(
        Place::waiting_for(&state, &probing(Some(&both_gone), true, &here)),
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
        Place::waiting_for(&state, &probing(Some(&account), false, &claude(false))),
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

#[test]
fn a_sign_in_check_that_gets_no_answer_while_the_servers_are_gone_still_pauses_the_check() {
    let state = watching("claude-gone");
    assert_eq!(
        Place::waiting_for(&state, &probing(None, false, &claude(false))),
        None
    );

    assert_eq!(
        Place::waiting_for(&state, &probing(None, false, &claude(true))),
        Some(Place::Claude)
    );
}

#[test]
fn a_press_and_the_health_line_say_a_pause_in_the_same_words() {
    let since = prw_types::clock::parse("2026-11-02T22:00:00Z").unwrap();
    for place in [Place::GitHub, Place::Claude] {
        let watcher = prw_answers::watcher::WatcherState {
            paused: Some(prw_answers::watcher::WatcherPaused {
                since,
                text: place.text(),
                waiting_for: vec![place.name().to_owned()],
                next: None,
            }),
            ..prw_answers::watcher::WatcherState::default()
        };

        let health = crate::chip::Facts::health(&watcher);

        assert_eq!(health.text, place.cant_reach(), "{health:?}");
    }
    assert_eq!(Place::GitHub.cant_reach(), "Can't reach GitHub · VPN?");
}
