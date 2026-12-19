use std::collections::HashMap;
use std::time::Duration;

use prw_core::githost::{Compared, Keyed, MockGitHost};
use prw_core::HostError;
use prw_types::settings::Repo;
use prw_types::CommitSha;

use super::{Ask, Behind};
use crate::compare::KeptCompare;
use crate::picture::Picture;

const TIP: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const NEW_TIP: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const HEAD: &str = "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3";
const NEW_HEAD: &str = "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4";
const FORK: &str = "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5";

fn orders() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn sha(text: &str) -> CommitSha {
    text.parse().unwrap()
}

fn yours(head: &str) -> Picture {
    Picture {
        key: "orders#7".into(),
        mine: true,
        base: "main".into(),
        head: Some(sha(head)),
        ..Picture::default()
    }
}

fn host(tip: &'static str, compares: usize) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_branch_tips().returning(move |_, names, _| {
        Ok(names
            .iter()
            .map(|name| Keyed {
                key: name.clone(),
                result: Ok(Some(sha(tip))),
            })
            .collect())
    });
    host.expect_behind()
        .times(compares)
        .returning(|_, _, _, _| {
            Ok(Compared {
                behind: 4,
                base: sha(FORK),
            })
        });
    host
}

fn read(host: &MockGitHost, picture: Picture, kept: &HashMap<String, KeptCompare>) -> Picture {
    let repo = orders();
    let mut ask = Ask::new(host, &repo, Duration::from_secs(30));
    let mut behind = Behind::of(vec![picture]).with_kept(kept);
    behind.fill_tips(None, &mut ask);
    behind.into_pictures().remove(0)
}

fn kept_of(picture: &Picture) -> HashMap<String, KeptCompare> {
    picture
        .compared
        .iter()
        .map(|compared| (picture.key.clone(), compared.clone()))
        .collect()
}

fn first_read() -> Picture {
    read(&host(TIP, 1), yours(HEAD), &HashMap::new())
}

#[test]
fn an_unchanged_pair_is_not_compared_again() {
    let first = first_read();
    let second = read(&host(TIP, 0), yours(HEAD), &kept_of(&first));
    assert_eq!(
        (second.behind_by, second.forked.clone(), second.tip.clone()),
        (4, first.forked.clone(), first.tip.clone())
    );
    assert_eq!(second.compared, first.compared);
}

#[test]
fn a_new_head_is_compared_and_kept() {
    let first = first_read();
    let second = read(&host(TIP, 1), yours(NEW_HEAD), &kept_of(&first));
    assert_eq!(second.compared.unwrap().head, sha(NEW_HEAD));
}

#[test]
fn a_new_tip_is_compared_and_kept() {
    let first = first_read();
    let second = read(&host(NEW_TIP, 1), yours(HEAD), &kept_of(&first));
    assert_eq!(second.compared.unwrap().tip, sha(NEW_TIP));
}

#[test]
fn a_failed_compare_keeps_nothing_so_the_next_read_asks() {
    let mut failing = MockGitHost::new();
    failing.expect_branch_tips().returning(|_, names, _| {
        Ok(names
            .iter()
            .map(|name| Keyed {
                key: name.clone(),
                result: Ok(Some(sha(TIP))),
            })
            .collect())
    });
    failing
        .expect_behind()
        .times(1)
        .returning(|_, _, _, _| Err(HostError::TimedOut));
    let failed = read(&failing, yours(HEAD), &first_read_kept());
    assert_eq!(failed.compared, None);
    let next = read(&host(TIP, 1), yours(HEAD), &kept_of(&failed));
    assert_eq!(next.behind_by, 4);
}

fn first_read_kept() -> HashMap<String, KeptCompare> {
    let first = first_read();
    let mut other = kept_of(&first);
    other.get_mut("orders#7").unwrap().head = sha(NEW_HEAD);
    other
}

#[test]
fn a_kept_short_sha_is_asked_once_then_not_again() {
    let short = KeptCompare {
        tip: sha(&TIP[..7]),
        head: sha(&HEAD[..7]),
        behind: 9,
        base: sha(&FORK[..7]),
    };
    let kept = HashMap::from([("orders#7".to_string(), short)]);
    let first = read(&host(TIP, 1), yours(HEAD), &kept);
    assert_eq!(first.behind_by, 4);
    let second = read(&host(TIP, 0), yours(HEAD), &kept_of(&first));
    assert_eq!(second.behind_by, 4);
}

#[test]
fn a_zeroed_count_is_put_back_from_the_kept_compare() {
    let first = first_read();
    let mut zeroed = yours(HEAD);
    zeroed.behind_by = 0;
    let second = read(&host(TIP, 0), zeroed, &kept_of(&first));
    assert_eq!(second.behind_by, 4);
}

#[test]
fn no_kept_compare_asks_as_before() {
    let picture = read(&host(TIP, 1), yours(HEAD), &HashMap::new());
    assert!(picture.compared.is_some());
}

#[test]
fn a_green_stale_main_check_keeps_no_compare() {
    let mut green = yours(HEAD);
    green.stale_main = Some(crate::picture::StaleMain {
        state: "green".into(),
        ..Default::default()
    });
    let picture = read(&host(TIP, 0), green, &first_read_kept());
    assert_eq!(picture.compared, None);
}
