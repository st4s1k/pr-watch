use crate::githost::MockGitHost;
use crate::githost::Unread;
use crate::reach::Reach;
use prw_types::settings::Repo;

use super::Wrong;

#[test]
fn wrong_check_accepts_signed_in_gh_when_repo_me_is_empty() {
    let repo = Repo::at("", "acme/orders".parse().unwrap());
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| Ok("me".parse().unwrap()));

    assert_eq!(Wrong::check(&account, &repo), Ok(()));
}

#[test]
fn wrong_check_rejects_empty_gh_login_when_repo_me_is_empty() {
    let repo = Repo::at("", "acme/orders".parse().unwrap());
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| {
            Err(Unread {
                why: "GitHub is not signed in".into(),
                reach: Reach::Offline,
            })
        });

    assert_eq!(
        Wrong::check(&account, &repo),
        Err(Wrong::Unknown("GitHub is not signed in".into()))
    );
}

#[test]
fn wrong_check_rejects_other_login_when_repo_me_is_set() {
    let mut repo = Repo::at("ghe.acme.test", "acme/orders".parse().unwrap());
    repo.me = Some("me".parse().unwrap());
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "ghe.acme.test")
        .times(1)
        .returning(|_| Ok("other".parse().unwrap()));

    assert_eq!(
        Wrong::check(&account, &repo),
        Err(Wrong::Other("other".parse().unwrap()))
    );

    let mut failing = MockGitHost::new();
    failing.expect_login().returning(|_| {
        Err(Unread {
            why: "offline".into(),
            reach: Reach::Offline,
        })
    });
    assert_eq!(
        Wrong::check(&failing, &repo),
        Err(Wrong::Unknown("offline".into()))
    );
}
