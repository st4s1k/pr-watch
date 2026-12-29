use prw_core::githost::{MergeMethod, MockGitHost, Wrote};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::world::{World, SEEN};

use super::*;

const KEY: &str = "orders#167";
const DAY_BEGAN: i64 = 20_000 * 86_400;
const NOON: i64 = DAY_BEGAN + 12 * 3600;
const NIGHT: i64 = DAY_BEGAN + 22 * 3600;

fn host() -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
    host
}

#[test]
fn merge_shell_merges_once_and_again_moves_refused_to_merging() {
    let mut world = World::new("merged-shell");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let mut host = host();
    host.expect_merge()
        .withf(|repo, number, method, head| {
            repo.repo.as_str() == "acme/orders"
                && *number == prw_types::PrNumber::new(167)
                && *method == MergeMethod::Squash
                && head.as_str() == "a000167"
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    host.expect_fold_notes_after_merge()
        .withf(|_, number| *number == prw_types::PrNumber::new(167))
        .times(1)
        .returning(|_, _| Ok(()));
    Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();
    Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merged);

    let next = "orders#168";
    world.pr(next, Pr::Merging, Picture::approved_at("a000168"));
    world.enter(next, Pr::MergeRefused);
    let (first, _) = Merge::again(&mut world.ctx(NOON), next);
    assert!(first);
    assert_eq!(world.state(next), Pr::Merging);
    let (second, _) = Merge::again(&mut world.ctx(NOON), next);
    assert!(!second);
}

#[test]
fn a_pause_saved_through_a_second_db_mid_step_stops_a_merge() {
    let mut world = World::new("pause-mid-step");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let mut second = prw_store::store::open(&world.state_dir.db()).unwrap();
    let mut host = host();
    host.expect_merge().times(0);

    let mut ctx = world.ctx(NOON);
    prw_store::store::Db::read_step_in(
        &mut ctx,
        |ctx| ctx.conn,
        |ctx| {
            let _ = prw_pr::request::PullRequest::read(ctx, KEY).unwrap();
            prw_store::door::ParkedLine {
                tbl: prw_pr::engine::PR,
                key: KEY,
                line: "paused by you",
            }
            .park(&mut second)
            .unwrap();
            Merge::of(&host).run(ctx, &[]).unwrap();
        },
    );
}

#[test]
fn a_merge_during_a_github_pause_waits_without_counting_a_refusal() {
    let mut world = World::new("merge-paused");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let mut host = host();
    host.expect_merge().times(1).returning(|_, _, _, _| {
        Wrote::Unreached(prw_core::githost::Why(
            "GitHub asks for a pause until 2026-12-17T14:41:00Z".into(),
        ))
    });
    let Err(err) = Merge::of(&host).one(&mut world.ctx(NOON), KEY) else {
        panic!("paused merge waits");
    };
    assert_eq!(
        err.to_string(),
        "not merged, GitHub did not answer: GitHub asks for a pause until 2026-12-17T14:41:00Z"
    );
    assert_eq!(world.state(KEY), Pr::Merging);
    assert!(Refusal::of(&world.conn, KEY).unwrap().is_none());
}

#[test]
fn picture_moved_in_push_is_seen_by_merge_in_the_same_round() {
    let mut world = World::new("moved-same-round");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let new_head: prw_types::CommitSha = "b000167".parse().unwrap();

    let mut ctx = world.ctx(NOON);
    let _ = ctx.picture(KEY).unwrap();
    let mut found = Vec::new();
    let mut round = ctx.round(&[], &[], &mut found);
    {
        let mut push_ctx = prw_pr::engine::Ctx::of(&mut round);
        Picture::moved(&mut push_ctx, KEY, &new_head, false).unwrap();
    }
    let merge_ctx = prw_pr::engine::Ctx::of(&mut round);
    let seen = merge_ctx.picture(KEY).unwrap();
    assert_eq!(seen.head.as_ref(), Some(&new_head));
}

#[test]
fn picture_written_by_another_connection_mid_round_is_seen_by_merge() {
    let mut world = World::new("fresh-mid-round");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let second = prw_store::store::open(&world.state_dir.db()).unwrap();
    let mut host = host();
    host.expect_merge()
        .withf(|_, _, _, head| head.as_str() == "b000167")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    host.expect_fold_notes_after_merge()
        .times(1)
        .returning(|_, _| Ok(()));

    let mut ctx = world.ctx(NOON);
    let _ = ctx.picture(KEY).unwrap();

    let mut updated = Picture::approved_at("b000167");
    updated.key = KEY.into();
    updated.mine = true;
    prw_store::keep::Keep::on(&second)
        .put_picture(
            prw_pr::engine::PR,
            KEY,
            NOON + 1,
            &serde_json::to_string(&updated).unwrap(),
        )
        .unwrap();

    Merge::of(&host).run(&mut ctx, &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merged);
}

#[test]
fn a_pr_that_turns_red_or_held_while_merging_is_not_merged() {
    let mut world = World::new("held-while-merging");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let mut host_a = host();
    host_a.expect_merge().times(0);
    let mut ctx = world.ctx(NOON);
    ctx.auto_branch.merge = false;
    Merge::of(&host_a).run(&mut ctx, &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merging);

    let mut world = World::new("red-while-merging");
    let mut pic = Picture::approved_at("a000167");
    pic.approvals = 0;
    pic.merge_facts.review_decision = "CHANGES_REQUESTED".into();
    pic.reviews.clear();
    world.pr(KEY, Pr::Merging, pic);
    let mut host_b = host();
    host_b.expect_merge().times(0);
    Merge::of(&host_b).run(&mut world.ctx(NOON), &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merging);
}

const SAYS_ITS_REPO_WAITS: &str = "; the later PRs of orders wait for the next check";

fn merges_once_in(host: &mut MockGitHost, slug: &'static str, then: impl Fn() + Send + 'static) {
    host.expect_merge()
        .withf(move |repo, _, _, _| repo.repo.as_str() == slug)
        .times(1)
        .returning(move |_, _, _, _| {
            then();
            Wrote::Done(String::new())
        });
}

fn log_of_a_run(world: &mut World, host: &MockGitHost) -> Vec<String> {
    let (done, said) = log::captured(|| Merge::of(host).run(&mut world.ctx(NOON), &[]));
    assert!(done.is_ok(), "{done:?}");
    said
}

fn assert_named_once_and_its_repo_waits(said: &[String]) {
    let named: Vec<&String> = said
        .iter()
        .filter(|line| line.starts_with("orders#167: "))
        .collect();
    assert_eq!(named.len(), 1, "{said:?}");
    assert!(named[0].ends_with(SAYS_ITS_REPO_WAITS), "{said:?}");
}

#[test]
fn a_row_that_cannot_be_read_may_hide_a_merge_so_only_its_repo_waits_for_the_next_check() {
    let mut world = World::new("bad-row-mid-merge");
    world.watch(&["gadgets", "orders", "widgets"]);
    world.pr("gadgets#1", Pr::Merging, Picture::approved_at("a000001"));
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    world.pr("orders#168", Pr::Merging, Picture::approved_at("a000168"));
    world.pr("widgets#2", Pr::Merging, Picture::approved_at("a000002"));
    let db = world.state_dir.db();
    let mut host = host();
    host.expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));
    merges_once_in(&mut host, "acme/gadgets", move || {
        prw_store::store::open(&db)
            .unwrap()
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = 'no-such-state' WHERE tbl = 'pr' AND key = ?1",
                    [KEY],
                )
            })
            .unwrap();
    });
    merges_once_in(&mut host, "acme/widgets", || {});

    let said = log_of_a_run(&mut world, &host);

    assert_eq!(world.state("orders#168"), Pr::Merging);
    assert_eq!(world.state("widgets#2"), Pr::Merged);
    assert_named_once_and_its_repo_waits(&said);
}

#[test]
fn a_merging_pr_whose_picture_cannot_be_read_holds_only_the_merges_of_its_repo() {
    let mut world = World::new("bad-picture-merging");
    world.watch(&["orders", "widgets"]);
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    world.damage_picture(KEY);
    world.pr("orders#168", Pr::Merging, Picture::approved_at("a000168"));
    world.pr("widgets#2", Pr::Merging, Picture::approved_at("a000002"));
    let mut host = host();
    host.expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));
    merges_once_in(&mut host, "acme/widgets", || {});

    let said = log_of_a_run(&mut world, &host);

    assert_eq!(world.state("orders#168"), Pr::Merging);
    assert_eq!(world.state("widgets#2"), Pr::Merged);
    assert_named_once_and_its_repo_waits(&said);
}

#[test]
fn a_key_that_does_not_parse_is_skipped_with_its_line() {
    let mut world = World::new("bad-key");
    world.pr("no-key", Pr::Merging, Picture::approved_at("a000001"));
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let mut host = host();
    host.expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));
    merges_once_in(&mut host, "acme/orders", || {});

    let said = log_of_a_run(&mut world, &host);

    assert_eq!(world.state(KEY), Pr::Merged);
    let named = said.iter().filter(|line| line.starts_with("no-key: "));
    assert_eq!(named.count(), 1, "{said:?}");
}

fn world_with_hours(name: &str) -> World {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let world = World::new(name);
    let config = serde_json::json!({
        "me": "me",
        "notifications": false,
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "auto_merge": {"on": true},
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
    });
    std::fs::write(world.state_dir.config(), config.to_string()).unwrap();
    world
}

#[test]
fn a_merge_of_the_app_waits_outside_the_working_hours() {
    let mut world = world_with_hours("night-app");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    let mut host = host();
    host.expect_merge().times(0);

    Merge::of(&host).run(&mut world.ctx(NIGHT), &[]).unwrap();

    assert_eq!(world.state(KEY), Pr::Merging);
}

#[test]
fn try_the_merge_again_merges_outside_the_working_hours_and_only_that_pr() {
    let mut world = world_with_hours("night-press");
    let waiting = "orders#101";
    world.pr(waiting, Pr::Merging, Picture::approved_at("a000101"));
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    world.enter(KEY, Pr::MergeRefused);
    let mut host = host();
    host.expect_merge()
        .withf(|_, number, _, _| *number == prw_types::PrNumber::new(167))
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    host.expect_fold_notes_after_merge()
        .times(1)
        .returning(|_, _| Ok(()));

    assert!(Merge::again(&mut world.ctx(NIGHT), KEY).0);
    world.picture_read_at(NIGHT, KEY, Picture::approved_at("a000167"));
    Merge::of(&host).run(&mut world.ctx(NIGHT), &[]).unwrap();

    assert_eq!(world.state(KEY), Pr::Merged);
    assert_eq!(world.state(waiting), Pr::Merging);
}

const NEXT: &str = "orders#168";

fn pressed(world: &mut World, key: &str, head: &str) {
    world.pr(key, Pr::Merging, Picture::approved_at(head));
    world.enter(key, Pr::MergeRefused);
    assert!(Merge::again(&mut world.ctx(SEEN), key).0);
}

fn merges(host: &mut MockGitHost, times: usize) {
    host.expect_merge()
        .times(times)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    host.expect_fold_notes_after_merge()
        .times(times)
        .returning(|_, _| Ok(()));
}

#[test]
fn a_press_in_the_working_hours_merges_only_on_a_read_that_is_not_older_than_it() {
    let mut world = World::new("read-before-press");
    world.pr(KEY, Pr::Merging, Picture::approved_at("a000167"));
    world.enter(KEY, Pr::MergeRefused);
    assert!(Merge::again(&mut world.ctx(NOON), KEY).0);
    let mut early = host();
    merges(&mut early, 0);
    let mut on_time = host();
    merges(&mut on_time, 1);

    world.picture_read_at(NOON - 1, KEY, Picture::approved_at("a000167"));
    Merge::of(&early)
        .run(&mut world.ctx(NOON + 60), &[])
        .unwrap();
    assert_eq!(world.state(KEY), Pr::Merging);

    world.picture_read_at(NOON, KEY, Picture::approved_at("a000167"));
    Merge::of(&on_time)
        .run(&mut world.ctx(NOON + 60), &[])
        .unwrap();
    assert_eq!(world.state(KEY), Pr::Merged);
}

#[test]
fn a_pressed_pr_left_behind_a_merge_is_reported_until_its_own_merge() {
    let mut world = World::new("left-behind");
    pressed(&mut world, KEY, "a000167");
    pressed(&mut world, NEXT, "a000168");
    let mut host = host();
    merges(&mut host, 2);

    let first = Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();
    let second = Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();

    assert_eq!(first, [NEXT]);
    assert!(second.is_empty(), "{second:?}");
    assert_eq!(world.state(NEXT), Pr::Merged);
}

#[test]
fn a_pressed_pr_behind_one_that_waits_is_not_reported() {
    let mut world = World::new("behind-a-wait");
    pressed(&mut world, KEY, "a000167");
    pressed(&mut world, NEXT, "a000168");
    let mut host = host();
    merges(&mut host, 0);
    let mut ctx = world.ctx(NOON);
    ctx.auto_branch.merge = false;

    let left = Merge::of(&host).run(&mut ctx, &[]).unwrap();

    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_pr_nobody_pressed_that_is_left_behind_a_merge_is_not_reported() {
    let mut world = World::new("behind-unpressed");
    pressed(&mut world, KEY, "a000167");
    world.pr(NEXT, Pr::Merging, Picture::approved_at("a000168"));
    let mut host = host();
    merges(&mut host, 1);

    let left = Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();

    assert!(left.is_empty(), "{left:?}");
    assert_eq!(world.state(NEXT), Pr::Merging);
}

#[test]
fn merging_a_pr_updates_its_stored_picture_immediately_for_merged_today() {
    let mut world = World::new("merge-updates-picture");
    let mut pic = Picture::approved_at("a000167");
    pic.branch = "feat/167".into();
    pic.branch_state.branch_there = true;
    world.pr(KEY, Pr::Merging, pic);
    Keep::on(&world.conn)
        .note_put(prw_pr::read::PR_SIGN, KEY, "stale-sign")
        .unwrap();
    let mut host = host();
    merges(&mut host, 1);

    Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();

    let stored = Picture::kept(&world.conn, KEY).expect("stored picture");
    assert!(stored.merged, "stored picture must be marked merged");
    assert_eq!(stored.merged_at, prw_types::clock::stamp(NOON));
    assert_eq!(stored.merged_by, "me");
    assert!(
        Keep::on(&world.conn)
            .note_get(prw_pr::read::PR_SIGN, KEY)
            .unwrap()
            .is_none(),
        "PR_SIGN must be cleared after merge"
    );
    assert!(
        stored.branch_state.branch_there,
        "branch_there stays true so the next check refreshes branch status"
    );
    let read_again = world.ctx(NOON).merged_to_read_again(86_400).unwrap();
    assert!(
        read_again.iter().any(|k| k == KEY),
        "merged_to_read_again must still include {KEY}: {read_again:?}"
    );

    let page = prw_cards::Status::of(&world.state_dir, &world.conn, &world.reg)
        .json(NOON, None, &|_| Vec::new())
        .unwrap();
    let merged_today = prw_cards::mergedlists::MergedLists::of_typed(&page.merged, None, NOON);
    let mine = merged_today
        .mine
        .expect("Merged today must include the PR immediately without a second GitHub read");
    assert_eq!(mine.heading, "Merged today");
    assert_eq!(mine.rows.len(), 1);
    assert_eq!(mine.rows[0].number, prw_types::PrNumber::new(167));
}
