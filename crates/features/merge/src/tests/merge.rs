use prw_core::account::MockAccount;
use prw_core::config::Settings;
use prw_core::githost::{MergeMethod, Why, Wrote};
use prw_core::prwrites::MockPrWrites;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::refusal::Refusal;
use serde_json::json;

use crate::world::World;

use super::*;

const KEY: &str = "orders#167";
const NEXT: &str = "orders#168";
const DAY_BEGAN: i64 = 20_000 * 86_400;
const NOON: i64 = DAY_BEGAN + 12 * 3600;

fn approved(head: &str) -> Picture {
    Picture {
        head: head.parse().ok(),
        base: "main".into(),
        ..Picture::default()
    }
}

fn merging(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::Merging, approved("a000167"));
    world
}

fn signed_in(login: &'static str) -> MockAccount {
    let mut account = MockAccount::new();
    account
        .expect_login()
        .returning(move |_| Ok(login.parse().unwrap()));
    account
}

fn merges(writes: &mut MockPrWrites, number: u64, said: Wrote, times: usize) {
    writes
        .expect_merge()
        .withf(move |_, merged, _, _| *merged == prw_types::PrNumber::new(number))
        .times(times)
        .returning(move |_, _, _, _| said.clone());
    writes
        .expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));
}

fn run(world: &mut World, writes: &MockPrWrites, account: &MockAccount, now: i64) {
    let merge = Merge { writes, account };
    merge.run(&mut world.ctx(now), &[]).unwrap();
}

#[test]
fn a_merging_pr_is_merged_once_with_the_head_it_read() {
    let mut world = merging("merged");
    let (mut writes, account) = (MockPrWrites::new(), signed_in("me"));
    writes
        .expect_merge()
        .withf(|repo, number, method, head| {
            repo.repo.as_str() == "acme/orders"
                && *number == prw_types::PrNumber::new(167)
                && *method == MergeMethod::Squash
                && head.as_str() == "a000167"
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    writes
        .expect_fold_notes_after_merge()
        .withf(|_, number| *number == prw_types::PrNumber::new(167))
        .times(1)
        .returning(|_, _| Ok(()));
    run(&mut world, &writes, &account, NOON);
    run(&mut world, &writes, &account, NOON);
    assert_eq!(world.state(KEY), Pr::Merged);
}

#[test]
fn a_refused_merge_counts_a_refusal_and_moves_to_refused() {
    let mut world = merging("refused");
    let (mut writes, account) = (MockPrWrites::new(), signed_in("me"));
    let said = Wrote::Refused(Why("the base branch policy prohibits the merge".into()));
    merges(&mut writes, 167, said, 1);
    run(&mut world, &writes, &account, NOON);
    let refusal = Refusal::of(&world.conn, KEY).unwrap().unwrap();
    assert_eq!(refusal.tries, 1);
    assert_eq!(refusal.head, "a000167");
    assert_eq!(refusal.why, "the base branch policy prohibits the merge");
    assert_eq!(world.state(KEY), Pr::MergeRefused);
}

#[test]
fn an_unanswered_merge_counts_no_refusal_and_stays_merging() {
    let mut world = merging("unanswered");
    let (mut writes, account) = (MockPrWrites::new(), signed_in("me"));
    let said = Wrote::Unsure(Why("gh was stopped: its check ran past its limit".into()));
    merges(&mut writes, 167, said, 2);
    run(&mut world, &writes, &account, NOON);
    run(&mut world, &writes, &account, NOON);
    assert_eq!(Refusal::of(&world.conn, KEY).unwrap(), None);
    assert_eq!(world.state(KEY), Pr::Merging);
}

#[test]
fn one_merge_per_repo_at_a_run() {
    let mut world = merging("one-per-repo");
    world.pr(NEXT, Pr::Merging, approved("a000168"));
    let (mut writes, account) = (MockPrWrites::new(), signed_in("me"));
    merges(&mut writes, 167, Wrote::Done(String::new()), 1);
    run(&mut world, &writes, &account, NOON);
    writes.checkpoint();
    merges(&mut writes, 168, Wrote::Done(String::new()), 1);
    run(&mut world, &writes, &account, NOON);
    assert_eq!(world.state(NEXT), Pr::Merged);
}

#[test]
fn a_repo_not_read_this_run_merges_nothing() {
    let mut world = merging("unread");
    let (writes, account) = (MockPrWrites::new(), MockAccount::new());
    let merge = Merge {
        writes: &writes,
        account: &account,
    };
    merge
        .run(&mut world.ctx(NOON), &["orders".to_string()])
        .unwrap();
    assert_eq!(world.state(KEY), Pr::Merging);
}

#[test]
fn nothing_is_merged_outside_the_working_hours_and_inside_it_is() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut world = merging("hours");
    let hours = json!({"on": true, "from": "08:00", "to": "19:00"});
    Settings::put(&world.state_dir, &["working_hours"], hours).unwrap();
    let (mut writes, account) = (MockPrWrites::new(), signed_in("me"));
    run(&mut world, &writes, &account, DAY_BEGAN + 22 * 3600);
    assert_eq!(world.state(KEY), Pr::Merging);
    merges(&mut writes, 167, Wrote::Done(String::new()), 1);
    run(&mut world, &writes, &account, DAY_BEGAN + 10 * 3600);
    assert_eq!(world.state(KEY), Pr::Merged);
}

#[test]
fn try_the_merge_again_moves_a_refused_pr_to_merging_once() {
    let mut world = merging("again");
    world.enter(KEY, Pr::MergeRefused);
    let (first, said) = Merge::again(&mut world.ctx(NOON), KEY);
    assert!(first, "{said}");
    assert_eq!(world.state(KEY), Pr::Merging);
    let (second, said) = Merge::again(&mut world.ctx(NOON), KEY);
    assert!(!second, "{said}");
    assert_eq!(world.state(KEY), Pr::Merging);
}

#[test]
fn nothing_is_merged_while_gh_is_someone_else() {
    let mut world = merging("someone-else");
    std::fs::write(
        world.state_dir.config(),
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}],
            "auto_merge": {"on": true},
            "notifications": false
        })
        .to_string(),
    )
    .unwrap();
    let (writes, account) = (MockPrWrites::new(), signed_in("mallory"));
    run(&mut world, &writes, &account, NOON);
    assert_eq!(world.state(KEY), Pr::Merging);
}

#[test]
fn a_merging_pr_merges_without_me_in_config() {
    let mut world = merging("no-me");
    std::fs::write(
        world.state_dir.config(),
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_merge": {"on": true},
            "notifications": false
        })
        .to_string(),
    )
    .unwrap();
    let (mut writes, account) = (MockPrWrites::new(), signed_in("me"));
    writes
        .expect_merge()
        .withf(|repo, number, _, _| {
            repo.me.as_ref().map(prw_types::GitLogin::as_str) == Some("me")
                && *number == prw_types::PrNumber::new(167)
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    writes
        .expect_fold_notes_after_merge()
        .times(1)
        .returning(|_, _| Ok(()));
    run(&mut world, &writes, &account, NOON);
    assert_eq!(world.state(KEY), Pr::Merged);
}
