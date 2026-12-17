use prw_core::config::Settings;
use prw_core::githost::MockGitHost;
use prw_core::githost::{MergeMethod, Why, Wrote};
use prw_pr::picture::{MergeFacts, Picture, Review};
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
        main: "main".into(),
        approvals: 1,
        reviews: vec![
            Review {
                mine: true,
                head: head.parse().ok(),
                ..Default::default()
            },
            Review {
                by: "ann".into(),
                state: "APPROVED".into(),
                head: head.parse().ok(),
                by_a_person: true,
                ..Default::default()
            },
        ],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..Default::default()
        },
        ..Picture::default()
    }
}

fn merging(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::Merging, approved("a000167"));
    world
}

fn signed_in(login: &'static str) -> MockGitHost {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .returning(move |_| Ok(login.parse().unwrap()));
    account
}

fn merges(writes: &mut MockGitHost, number: u64, said: Wrote, times: usize) {
    writes
        .expect_merge()
        .withf(move |_, merged, _, _| *merged == prw_types::PrNumber::new(number))
        .times(times)
        .returning(move |_, _, _, _| said.clone());
    writes
        .expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));
}

fn run(world: &mut World, writes: &MockGitHost, account: &MockGitHost, now: i64) {
    let merge = Merge { writes, account };
    merge.run(&mut world.ctx(now), &[]).unwrap();
}

#[test]
fn a_merging_pr_is_merged_once_with_the_head_it_read() {
    let mut world = merging("merged");
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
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
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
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
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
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
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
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
    let (writes, account) = (MockGitHost::new(), MockGitHost::new());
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
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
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
    let (writes, account) = (MockGitHost::new(), signed_in("mallory"));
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
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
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

#[test]
fn a_hold_set_after_the_pr_went_to_merging_stops_the_merge() {
    let merged = |name: &str, hold: &dyn Fn(&mut World)| {
        let ready = approved("a000167");
        let mut world = World::new(name);
        world.pr(KEY, Pr::Merging, ready);
        hold(&mut world);
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = std::sync::Arc::clone(&asked);
        let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
        writes.expect_merge().returning(move |_, _, _, _| {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Wrote::Done(String::new())
        });
        writes
            .expect_fold_notes_after_merge()
            .returning(|_, _| Ok(()));
        run(&mut world, &writes, &account, NOON);
        asked.load(std::sync::atomic::Ordering::SeqCst)
    };
    assert_eq!(merged("no-hold", &|_| {}), 1);
    let waits = |world: &mut World| {
        let mark = prw_pr::waits::Mark {
            who: "Ann".into(),
            what: "her go".into(),
            ..Default::default()
        };
        mark.put(&mut world.conn, KEY).unwrap();
    };
    assert_eq!(merged("waits", &waits), 0, "it waits for Ann");
    let switched_off = |world: &mut World| {
        prw_store::keep::Keep::on(&world.conn)
            .put_switch(KEY, "auto_merge", false)
            .unwrap();
    };
    assert_eq!(merged("off", &switched_off), 0, "its Auto-merge is off");
}

#[test]
fn a_merging_pr_that_misses_a_condition_waits_and_is_not_refused() {
    let mut world = World::new("blocked");
    let blocked = Picture {
        merge_state: "BLOCKED".into(),
        ..approved("a000167")
    };
    world.pr(KEY, Pr::Merging, blocked);
    let (mut writes, account) = (MockGitHost::new(), signed_in("me"));
    run(&mut world, &writes, &account, NOON);
    assert_eq!(world.state(KEY), Pr::Merging);
    assert_eq!(Refusal::of(&world.conn, KEY).unwrap(), None);
    world.picture(KEY, approved("a000167"));
    merges(&mut writes, 167, Wrote::Done(String::new()), 1);
    run(&mut world, &writes, &account, NOON);
    assert_eq!(world.state(KEY), Pr::Merged);
}
