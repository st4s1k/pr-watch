use prw_core::git::Files;
use prw_core::GithubError;
use serde_json::json;

use crate::world::{picture, Mocks, World, BRANCH, KEY, NOW, PARENT_BRANCH, UPSTREAM};

use super::*;

const LEFTOVERS: &str =
    "orders #167: Leftover files block the rebase: Set aside or Keep, in the ⋯ menu";

fn behind(name: &str, state: Pr, behind_main: bool) -> World {
    let mut world = World::new(name);
    let mut card = picture("old");
    card.main_diff.behind_main = behind_main;
    world.pr(KEY, state, card);
    world.worktree();
    world
}

fn conflicted_on_main(name: &str) -> World {
    let mut world = World::new(name);
    let mut card = picture("old");
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.worktree();
    world
}

fn looks(head: &'static str) -> Mocks {
    let mut mocks = Mocks::default();
    mocks.checked_out(head);
    mocks.git.expect_head().returning(move |_| Ok(head.into()));
    mocks.git.expect_count().returning(|_, _, _| Ok(1));
    mocks
}

fn press(world: &mut World, mocks: &Mocks, keys: &[&str], ask: bool) -> (bool, Value) {
    let state_dir = world.state_dir.clone();
    Pressed::all(&mut world.ctx(NOW), mocks.rebases(&state_dir), keys, ask)
}

fn message(body: &Value) -> &str {
    body["message"].as_str().unwrap()
}

#[test]
fn the_word_with_ask_says_what_a_rebase_would_do() {
    let mut world = World::new("ask");
    let mut under = picture("1234567890");
    under.main_diff.behind_main = true;
    under.reviews = serde_json::from_value(json!([{"by": "lena", "state": "APPROVED"}])).unwrap();
    world.pr(KEY, Pr::BehindMain, under);
    let mut above = picture("stack");
    above.base = BRANCH.into();
    above.branch = "ORD-6-on-top".into();
    world.pr("orders#168", Pr::InReview, above);
    world.worktree();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("1234567890".into()));
    mocks
        .git
        .expect_resolve()
        .withf(|_, name| name == UPSTREAM)
        .returning(|_, _| Some("fedcba9876".into()));
    mocks
        .git
        .expect_count()
        .withf(|_, from, to| from == "1234567890" && to == UPSTREAM)
        .returning(|_, _, _| Ok(1));
    mocks.git.expect_push_leased().never();

    let (ok, body) = press(&mut world, &mocks, &[KEY, "orders#999"], true);

    assert!(ok, "{body}");
    assert_eq!(
        Pressed::would(&body),
        vec![format!(
            "would rebase orders #167 · {BRANCH} on main · behind 1 · \
             may drop the approvals of lena · followed by orders #168"
        )]
    );
    let one = &body["prs"][0];
    assert_eq!(one["key"], KEY);
    assert_eq!(one["head"], "1234567");
    assert_eq!(one["main"], "fedcba9");
    assert_eq!(one["behind"], 1);
    assert_eq!(
        body["refused"],
        json!(["orders #999: not one of your open PRs"])
    );
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn rebase_now_in_your_call_behind_main_asks_then_moves_it_and_rebases() {
    let mut world = behind("call", Pr::YourCall, true);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    mocks.git.expect_count().returning(|_, _, _| Ok(1));

    let (ok, asked) = press(&mut world, &mocks, &[KEY], true);
    assert!(ok, "{asked}");
    assert_eq!(asked["prs"][0]["key"], KEY);
    assert_eq!(world.state(KEY), Pr::YourCall);

    let (ok, done) = press(&mut world, &mocks, &[KEY], false);
    assert!(ok, "{done}");
    assert_eq!(message(&done), "Rebased orders #167");
    assert_eq!(world.moved_by_you("rebase_again"), 1);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn rebase_now_in_your_call_level_with_main_names_the_state() {
    let mut world = behind("level", Pr::YourCall, false);
    let mocks = Mocks::default();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert!(message(&got).contains("Your call"), "{got}");
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn rebase_now_in_fixing_behind_main_says_the_card_is_fixing_never_not_behind() {
    let mut world = behind("fixing", Pr::Fixing, true);
    let mocks = Mocks::default();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert!(
        message(&got).contains("so no rebase can start now"),
        "{got}"
    );
    assert!(!message(&got).contains("not behind main"), "{got}");
}

#[test]
fn rebase_now_asking_about_a_pr_on_a_merged_branch_writes_no_base() {
    let mut world = World::new("ask-merged-base");
    let mut above = picture("old");
    above.base = PARENT_BRANCH.into();
    above.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, above);
    world.worktree();
    let mut mocks = looks("old");
    mocks.writes.expect_set_base().never();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

#[test]
fn rebase_now_on_a_pr_whose_parent_squash_merged_moves_only_its_own_commits() {
    let mut world = conflicted_on_main("squashed-press");
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(Some("parent"), "#166 merged; rebased on main");
    mocks.squash_merged();
    mocks.git.expect_count().returning(|_, _, _| Ok(1));

    let (ok, asked) = press(&mut world, &mocks, &[KEY], true);
    assert!(ok, "{asked}");
    assert_eq!(asked["prs"][0]["key"], KEY);
    let (ok, done) = press(&mut world, &mocks, &[KEY], false);
    assert!(ok, "{done}");
    assert_eq!(message(&done), "Rebased orders #167");
}

#[test]
fn a_failed_list_of_merged_prs_is_named_not_called_not_behind_main() {
    let mut world = conflicted_on_main("no-merged-list");
    let mut mocks = looks("old");
    mocks
        .branches
        .expect_merged_into()
        .returning(|_, _| Err(GithubError::NotJson));
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert!(
        message(&got).contains("no answer about merged PRs"),
        "{got}"
    );
    assert!(!message(&got).contains("not behind main"), "{got}");
}

#[test]
fn rebase_now_on_real_leftover_files_refuses_at_its_question_and_its_press_and_moves_nothing() {
    let mut world = behind("leftovers", Pr::YourCall, true);
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_head().returning(|_| Ok("theirs".into()));
    mocks
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    mocks.git.expect_push_leased().never();
    for ask in [true, false] {
        let (ok, got) = press(&mut world, &mocks, &[KEY], ask);
        assert!(!ok, "{got}");
        assert_eq!(message(&got), LEFTOVERS);
    }
    assert_eq!(world.state(KEY), Pr::YourCall);
    assert_eq!(world.moved_by_you("rebase_again"), 0);
}
