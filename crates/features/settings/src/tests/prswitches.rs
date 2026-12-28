use prw_core::githost::MockGitHost;
use prw_core::githost::Summary;
use prw_core::HostError;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::json;
use std::fs;

use super::PrSwitches;
use crate::Error;
use prw_types::fresh_dir;

fn world(name: &str) -> StateDir {
    let folder = fresh_dir(&format!("prw-prswitches-{name}"));
    let state_dir = StateDir::new(folder);
    let config = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]});
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn viewed(state: &str, author: &str) -> MockGitHost {
    let seen = Summary {
        state: state.into(),
        author: author.into(),
        ..Summary::default()
    };
    let mut reads = MockGitHost::new();
    reads
        .expect_summary()
        .withf(|repo, number| {
            repo.repo.as_str() == "acme/orders" && *number == prw_types::PrNumber::new(167)
        })
        .returning(move |_, _| Ok(seen.clone()));
    reads
}

fn signed_in() -> MockGitHost {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .returning(|_| Ok("me".parse().unwrap()));
    account
}

fn refused(state_dir: &StateDir, reads: &MockGitHost) -> String {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167));
    let account = signed_in();
    match PrSwitches::of(state_dir, &pr, Ok(reads))
        .with_account(Some(&account))
        .read()
    {
        Err(Error::Refused(why)) => why,
        other => panic!("not refused: {:?}", other.ok()),
    }
}

#[test]
fn an_open_pr_of_yours_shows_its_switches_off_until_set() {
    let state_dir = world("open");
    let reads = viewed("OPEN", "me");
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167));
    let account = signed_in();
    let shown = PrSwitches::of(&state_dir, &pr, Ok(&reads))
        .with_account(Some(&account))
        .read()
        .unwrap();
    assert_eq!(shown["repo"], "orders");
    assert_eq!(shown["pr"], 167);
    assert_eq!(shown["auto_fix"]["on"], false);
    assert_eq!(shown["auto_push"]["words"], "Auto-push off");
}

#[test]
fn a_closed_pr_has_no_switches() {
    let state_dir = world("closed");
    let reads = viewed("CLOSED", "me");
    assert_eq!(
        refused(&state_dir, &reads),
        "orders #167 is closed: My PRs' switches are on open PRs only"
    );
}

#[test]
fn a_teammates_pr_has_no_switches() {
    let state_dir = world("teammate");
    let reads = viewed("OPEN", "octo");
    assert_eq!(
        refused(&state_dir, &reads),
        "orders #167 is not yours (by octo): My PRs' switches are on your own PRs only"
    );
}

#[test]
fn a_pr_github_did_not_read_says_why() {
    let state_dir = world("unread");
    let mut reads = MockGitHost::new();
    reads
        .expect_summary()
        .returning(|_, _| Err(HostError::Said("HTTP 502".into())));
    assert_eq!(
        refused(&state_dir, &reads),
        "orders #167 not read: HTTP 502"
    );
}

#[test]
fn with_no_gh_the_pr_is_not_read_and_says_so() {
    let state_dir = world("nogh");
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167));
    let missing = HostError::NoProgram.to_string();
    let refused = PrSwitches::of(&state_dir, &pr, Err(&missing)).read();
    assert!(matches!(
        refused,
        Err(Error::Refused(why)) if why == "orders #167 not read: GitHub is not configured"
    ));
}

#[test]
fn a_repo_that_is_not_watched_is_named_and_github_is_not_asked() {
    let state_dir = world("unknown");
    let reads = MockGitHost::new();
    let pr = PrKey::new("billing".parse().unwrap(), prw_types::PrNumber::new(3));
    assert!(matches!(
        PrSwitches::of(&state_dir, &pr, Ok(&reads)).read(),
        Err(Error::UnknownRepo(repo)) if repo == "billing"
    ));
}

#[test]
fn pr_switches_without_me_in_config_uses_gh_login() {
    let folder = fresh_dir("prw-prswitches-no-me");
    let state_dir = StateDir::new(folder);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let reads = viewed("OPEN", "Me");
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .returning(|_| Ok("me".parse().unwrap()));
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167));
    let shown = PrSwitches::of(&state_dir, &pr, Ok(&reads))
        .with_account(Some(&account))
        .read()
        .unwrap();
    assert_eq!(shown["repo"], "orders");
    assert_eq!(shown["pr"], 167);

    let theirs = viewed("OPEN", "octo");
    assert!(matches!(
        PrSwitches::of(&state_dir, &pr, Ok(&theirs))
            .with_account(Some(&account))
            .read(),
        Err(Error::Refused(why)) if why.contains("is not yours (by octo)")
    ));
}

#[test]
fn pr_auto_fix_switch_is_held_by_fix_when_config_omits_auto_fix() {
    let state_dir = world("auto-fix-default");
    let conn = prw_store::store::open(&state_dir.db()).unwrap();
    prw_store::keep::Keep::on(&conn)
        .put_switch("orders#167", "auto_fix", true)
        .unwrap();
    let reads = viewed("OPEN", "me");
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167));
    let account = signed_in();
    let shown = PrSwitches::of(&state_dir, &pr, Ok(&reads))
        .with_account(Some(&account))
        .read()
        .unwrap();
    assert_eq!(shown["auto_fix"]["on"], true);
    assert_eq!(shown["auto_fix"]["held_by"], "Fix");
    assert_eq!(shown["auto_fix"]["active"], false);
    assert_eq!(
        shown["auto_fix"]["words"],
        "Auto-fix on, but the Fix step is off"
    );
}
