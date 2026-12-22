use std::collections::HashMap;
use std::time::Duration;

use prw_core::githost::{Compared, Keyed, MockGitHost};
use prw_core::HostError;
use prw_types::clock::FixedClock;
use prw_types::settings::Repo;
use prw_types::CommitSha;

use super::{Ask, Behind};
use crate::compare::KeptCompare;
use crate::picture::Picture;
use crate::read::repo::{Got, Repo as Read};

const TIP: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const NEW_TIP: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const HEAD: &str = "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3";
const NEW_HEAD: &str = "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4";
const FORK: &str = "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5";

fn orders() -> Repo {
    Repo {
        me: "me".parse().ok(),
        ..Repo::at("", "acme/orders".parse().unwrap())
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

#[derive(Clone, Copy)]
enum TipRead {
    At(&'static str),
    NoBranch,
    Cut,
    TimedOut,
}

impl TipRead {
    fn answer(self, names: &[String]) -> Result<Vec<Keyed<String, CommitSha>>, HostError> {
        names
            .iter()
            .map(|name| {
                let result = match self {
                    TipRead::At(tip) => Ok(Some(sha(tip))),
                    TipRead::NoBranch => Ok(None),
                    TipRead::Cut => Err(cut()),
                    TipRead::TimedOut => return Err(HostError::TimedOut),
                };
                Ok(Keyed {
                    key: name.clone(),
                    result,
                })
            })
            .collect()
    }
}

fn cut() -> HostError {
    HostError::Garbled {
        what: String::new(),
        why: serde_json::from_str::<u8>("").expect_err("a cut answer"),
    }
}

fn host(tip: &'static str, compares: usize) -> MockGitHost {
    host_with(TipRead::At(tip), compares, || {
        Ok(Compared {
            behind: 4,
            base: sha(FORK),
        })
    })
}

fn host_with(
    tip: TipRead,
    compares: usize,
    answer: fn() -> Result<Compared, HostError>,
) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_branch_tips()
        .returning(move |_, names, _| tip.answer(names));
    host.expect_behind()
        .times(compares)
        .returning(move |_, _, _, _| answer());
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
        into: "main".into(),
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

fn kept_says(head: &str, behind: u32) -> HashMap<String, KeptCompare> {
    kept_into("main", head, behind)
}

fn kept_into(base: &str, head: &str, behind: u32) -> HashMap<String, KeptCompare> {
    let compare = KeptCompare {
        tip: sha(TIP),
        head: sha(head),
        into: base.into(),
        behind,
        base: sha(FORK),
    };
    HashMap::from([("orders#7".to_string(), compare)])
}

fn read_on_main(
    host: &MockGitHost,
    picture: Picture,
    kept: &HashMap<String, KeptCompare>,
    limit: Duration,
    main: &str,
) -> (Picture, usize) {
    let repo = orders();
    let clock = FixedClock(1_800_000_000);
    let mut ask = Ask::new(host, &repo, limit).with_clock(Some(&clock));
    let mut got = Got {
        pictures: vec![picture],
        main_sha: Some(sha(main)),
        ..Got::default()
    };
    Read::new(host, &repo, limit).with_kept(kept).finish_behind(
        &mut got,
        &[Some(Vec::new())],
        "main",
        &mut ask,
    );
    (got.pictures.remove(0), ask.into_calls().len())
}

fn out_of_time(picture: Picture, main: &str) -> (Picture, usize) {
    let kept = kept_into(&picture.base, HEAD, 3);
    read_on_main(&host(TIP, 0), picture, &kept, Duration::ZERO, main)
}

#[test]
fn a_kept_compare_that_still_answers_is_put_on_after_the_time_ran_out() {
    let (picture, calls) = out_of_time(yours(HEAD), TIP);
    assert_eq!(
        (picture.behind_by, picture.tip, calls),
        (3, Some(sha(TIP).short()), 0)
    );
}

#[test]
fn the_count_before_stays_when_the_time_ran_out_before_the_compare() {
    let (picture, calls) = out_of_time(yours(HEAD), NEW_TIP);
    assert_eq!(
        (picture.behind_by, picture.forked, picture.compared, calls),
        (
            3,
            Some(sha(FORK).short()),
            kept_says(HEAD, 3).remove("orders#7"),
            0
        )
    );
}

#[test]
fn a_new_head_is_not_behind_when_the_time_ran_out() {
    let (picture, calls) = out_of_time(yours(NEW_HEAD), NEW_TIP);
    assert_eq!((picture.behind_by, picture.compared, calls), (0, None, 0));
}

#[test]
fn a_compare_that_timed_out_keeps_the_count_before() {
    let timing_out = host_with(TipRead::At(TIP), 1, || Err(HostError::TimedOut));
    let (picture, _) = read_on_main(
        &timing_out,
        yours(HEAD),
        &kept_says(HEAD, 3),
        Duration::from_secs(30),
        NEW_TIP,
    );
    assert_eq!(picture.behind_by, 3);
}

fn on_release(head: &str) -> Picture {
    Picture {
        base: "release".into(),
        ..yours(head)
    }
}

fn read_on_release(tip: TipRead) -> (Picture, usize) {
    read_on_main(
        &host_with(tip, 0, || Err(HostError::TimedOut)),
        on_release(HEAD),
        &kept_into("release", HEAD, 3),
        Duration::from_secs(30),
        TIP,
    )
}

#[test]
fn the_count_before_stays_when_the_time_ran_out_before_the_base_tip() {
    let (picture, calls) = out_of_time(on_release(HEAD), TIP);
    assert_eq!(
        (picture.behind_by, picture.compared, picture.tip, calls),
        (3, kept_into("release", HEAD, 3).remove("orders#7"), None, 0)
    );
}

#[test]
fn the_count_before_stays_when_the_base_tips_call_timed_out() {
    let (picture, calls) = read_on_release(TipRead::TimedOut);
    assert_eq!(
        (picture.behind_by, picture.compared, calls),
        (3, kept_into("release", HEAD, 3).remove("orders#7"), 1)
    );
}

#[test]
fn the_count_before_stays_when_the_base_tip_is_cut() {
    let (picture, calls) = read_on_release(TipRead::Cut);
    assert_eq!(
        (picture.behind_by, picture.compared, calls),
        (3, kept_into("release", HEAD, 3).remove("orders#7"), 1)
    );
}

#[test]
fn a_pr_whose_base_branch_is_gone_is_not_behind() {
    let (picture, calls) = read_on_release(TipRead::NoBranch);
    assert_eq!((picture.behind_by, picture.compared, calls), (0, None, 1));
}

#[test]
fn a_new_head_is_not_behind_when_the_time_ran_out_before_the_base_tip() {
    let (picture, calls) = out_of_time(on_release(NEW_HEAD), TIP);
    assert_eq!((picture.behind_by, picture.compared, calls), (0, None, 0));
}

#[test]
fn a_cut_compare_keeps_the_count_before() {
    let (picture, _) = read_on_main(
        &host_with(TipRead::At(TIP), 1, || Err(cut())),
        yours(HEAD),
        &kept_says(HEAD, 3),
        Duration::from_secs(30),
        NEW_TIP,
    );
    assert_eq!(
        (picture.behind_by, picture.forked, picture.compared),
        (
            3,
            Some(sha(FORK).short()),
            kept_says(HEAD, 3).remove("orders#7")
        )
    );
}

#[test]
fn a_pr_moved_to_another_base_does_not_take_the_count_of_the_old_one() {
    let (picture, _) = read_on_main(
        &host(TIP, 0),
        on_release(HEAD),
        &kept_says(HEAD, 3),
        Duration::ZERO,
        TIP,
    );
    assert_eq!((picture.behind_by, picture.compared), (0, None));
}

#[test]
fn a_reused_picture_drops_its_old_tip_when_the_base_tip_was_not_read() {
    let reused = Picture {
        tip: Some(sha(TIP).short()),
        ..on_release(HEAD)
    };
    let (picture, _) = out_of_time(reused, TIP);
    assert_eq!((picture.behind_by, picture.tip), (3, None));
}

#[test]
fn a_compare_kept_before_its_base_was_named_names_it_once_it_answers() {
    let kept = kept_into("", HEAD, 3);
    let picture = read(&host(TIP, 0), yours(HEAD), &kept);
    assert_eq!(picture.compared, kept_says(HEAD, 3).remove("orders#7"));
}
