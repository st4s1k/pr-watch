use prw_core::git::Files;
use prw_core::githost::PrState;
use prw_core::session::Kind;
use prw_core::HostError;
use serde_json::json;

use crate::world::{
    picture, send_pass, Mocks, World, BRANCH, ENDING, KEY, NOW, PARENT_BRANCH, RUNNING, UPSTREAM,
};

use super::*;

const LEFTOVERS: &str =
    "orders #167: Leftover files block the rebase: Set aside or Keep, in the ⋯ menu";

fn behind(name: &str, state: Pr, behind_main: bool) -> World {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.behind_main = behind_main;
    world.pr(KEY, state, card);
    world.worktree();
    world
}

fn conflicted_on_main(name: &str) -> World {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.worktree();
    world
}

fn unread_picture(name: &str) -> World {
    let world = behind(name, Pr::YourCall, true);
    world.damage_picture(KEY);
    world
}

fn says_it_cannot_read_the_pr(got: &Value) {
    let told = message(got);
    assert!(
        told.contains(&format!("cannot read what it stored about {KEY}")),
        "{told}"
    );
    assert!(!told.contains("EOF") && !told.contains("column"), "{told}");
}

fn looks(head: &'static str) -> Mocks {
    let mut mocks = Mocks::default();
    mocks.checked_out(head);
    mocks
        .git
        .expect_head()
        .returning(move |_| Ok(head.parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_count().returning(|_, _, _| Ok(1));
    mocks
}

fn press(world: &mut World, mocks: &Mocks, keys: &[&str], ask: bool) -> (bool, Value) {
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    let lane = prw_pr::lane::DirectCtx::on(&mut ctx);
    Pressed::all(&lane, mocks.rebases(&state_dir), keys, ask)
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
    let mut above = picture("dddd444");
    above.base = BRANCH.into();
    above.branch = "ORD-6-on-top".into();
    world.pr("orders#168", Pr::InReview, above);
    let elsewhere = Picture {
        base: BRANCH.into(),
        branch: "ORD-9-elsewhere".into(),
        ..picture("eeee555")
    };
    world.pr("billing#170", Pr::InReview, elsewhere);
    world.worktree();
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("1234567890".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_resolve()
        .withf(|_, name| name == UPSTREAM)
        .returning(|_, _| "fedcba9876".parse().ok());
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

fn asked_with_two_on_top(name: &str, taken: impl FnOnce(&mut World)) -> Value {
    let mut world = behind(name, Pr::BehindMain, true);
    for (key, branch) in [
        ("orders#168", "ORD-6-on-top"),
        ("orders#169", "ORD-7-beside"),
    ] {
        let above = Picture {
            base: BRANCH.into(),
            branch: branch.into(),
            ..picture("dddd444")
        };
        world.pr(key, Pr::InReview, above);
    }
    taken(&mut world);
    let mut mocks = looks("0000111");
    mocks.signed_in("me");

    let (ok, body) = press(&mut world, &mocks, &[KEY], true);

    assert!(ok, "{body}");
    body["prs"][0]["follow"].clone()
}

#[test]
fn the_question_before_a_rebase_leaves_out_a_pr_on_top_that_someone_holds() {
    let follow = asked_with_two_on_top("ask-held", |world| {
        world.keep_note(prw_pr::autofix::CLAIMED, "orders#168", "a terminal");
    });
    assert_eq!(
        follow,
        json!([{"key": "orders#169", "branch": "ORD-7-beside"}])
    );
}

#[test]
fn the_question_before_a_rebase_leaves_out_a_pr_on_top_its_conflict_session_works_on() {
    let follow = asked_with_two_on_top("ask-solving", |world| {
        world.enter("orders#168", Pr::ConflictsWithMain);
        world.session_on("orders#168", Kind::Conflict);
    });
    assert_eq!(
        follow,
        json!([{"key": "orders#169", "branch": "ORD-7-beside"}])
    );
}

#[test]
fn the_question_before_a_rebase_leaves_out_a_pr_on_top_whose_private_review_runs() {
    for (name, review) in [("ask-review-runs", RUNNING), ("ask-review-ending", ENDING)] {
        let follow = asked_with_two_on_top(name, |world| {
            send_pass(&mut world.conn, "orders#168", review, NOW);
        });
        assert_eq!(
            follow,
            json!([{"key": "orders#169", "branch": "ORD-7-beside"}]),
            "{name}"
        );
    }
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
fn rebase_now_at_waits_for_github_behind_main_asks_then_moves_it_and_rebases() {
    let mut world = behind("waits", Pr::WaitsForApproval, true);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    mocks.git.expect_count().returning(|_, _, _| Ok(1));

    let (ok, asked) = press(&mut world, &mocks, &[KEY], true);
    assert!(ok, "{asked}");
    assert_eq!(asked["prs"][0]["key"], KEY);
    assert_eq!(world.state(KEY), Pr::WaitsForApproval);

    let (ok, done) = press(&mut world, &mocks, &[KEY], false);
    assert!(ok, "{done}");
    assert_eq!(message(&done), "Rebased orders #167");
    assert_eq!(world.moved_by_you("rebase_again"), 1);
}

#[test]
fn rebase_now_at_waits_for_github_level_with_main_names_the_state() {
    let mut world = behind("waits-level", Pr::WaitsForApproval, false);
    let mocks = Mocks::default();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert!(
        message(&got).contains("not behind main, it is Waits for approval"),
        "{got}"
    );
    assert_eq!(world.state(KEY), Pr::WaitsForApproval);
}

#[test]
fn rebase_now_in_review_fixing_and_merging_behind_main_stay_refused() {
    for state in [Pr::InReview, Pr::Fixing, Pr::Merging] {
        let mut world = behind("busy", state, true);
        let mocks = Mocks::default();
        let (ok, got) = press(&mut world, &mocks, &[KEY], true);
        assert!(!ok, "{state:?} {got}");
        assert!(
            message(&got).contains("so no rebase can start now"),
            "{state:?} {got}"
        );
    }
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
    let mut above = picture("0000111");
    above.base = PARENT_BRANCH.into();
    above.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, above);
    world.worktree();
    let mut mocks = looks("0000111");
    mocks.signed_in("me");
    mocks.host.expect_set_base().never();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

#[test]
fn rebase_now_on_a_pr_whose_parent_squash_merged_moves_only_its_own_commits() {
    let mut world = conflicted_on_main("squashed-press");
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(Some("aaaa166"), "#166 merged; rebased on main");
    mocks.squash_merged();
    mocks.stands_on_the_merged_head();
    mocks.git.expect_count().returning(|_, _, _| Ok(1));

    let (ok, asked) = press(&mut world, &mocks, &[KEY], true);
    assert!(ok, "{asked}");
    assert_eq!(asked["prs"][0]["key"], KEY);
    let (ok, done) = press(&mut world, &mocks, &[KEY], false);
    assert!(ok, "{done}");
    assert_eq!(message(&done), "Rebased orders #167");
}

#[test]
fn rebase_now_refuses_a_fork_behind_main_with_no_git_calls() {
    let mut world = World::new("fork-press");
    let mut card = picture("0000111");
    card.main_diff.behind_main = true;
    card.branch_state.fork = true;
    world.pr(KEY, Pr::BehindMain, card);
    let mocks = Mocks::default();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert!(
        message(&got).contains("its branch lives in a fork: rebase it there"),
        "{got}"
    );
}

#[test]
fn rebase_now_refuses_staged_fixes_in_waits_for_approval() {
    let mut world = behind("staged-waits", Pr::WaitsForApproval, true);
    prw_store::keep::Keep::on(&world.conn)
        .put_staged(
            KEY,
            &prw_store::keep::Staged {
                folder: String::new(),
                head: "0000111".parse().ok(),
                read: None,
            },
            NOW,
        )
        .unwrap();
    let mocks = Mocks::default();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert!(!ok, "{got}");
    assert!(message(&got).contains("the push comes first"), "{got}");
}

#[test]
fn a_failed_list_of_merged_prs_is_named_not_called_not_behind_main() {
    let mut world = conflicted_on_main("no-merged-list");
    let mut mocks = looks("0000111");
    mocks.signed_in("me");
    mocks
        .host
        .expect_merged_into()
        .returning(|_, _| Err(HostError::NotJson));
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
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("cccc333".parse().unwrap()));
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

#[test]
fn rebase_now_on_a_picture_it_cannot_read_refuses_and_moves_nothing() {
    let mut world = unread_picture("unread-picture");
    let mut mocks = Mocks::default();
    mocks.git.expect_push_leased().never();
    let (ok, got) = press(&mut world, &mocks, &[KEY], false);
    assert_eq!(world.state(KEY), Pr::YourCall, "{got}");
    assert_eq!(world.moved_by_you("rebase_again"), 0);
    assert!(!ok, "{got}");
    says_it_cannot_read_the_pr(&got);
}

#[test]
fn rebase_now_asking_about_a_picture_it_cannot_read_refuses_and_moves_nothing() {
    let mut world = unread_picture("unread-picture-ask");
    let mut mocks = Mocks::default();
    mocks.git.expect_push_leased().never();
    let (ok, got) = press(&mut world, &mocks, &[KEY], true);
    assert_eq!(world.state(KEY), Pr::YourCall, "{got}");
    assert_eq!(world.moved_by_you("rebase_again"), 0);
    assert!(!ok, "{got}");
    says_it_cannot_read_the_pr(&got);
}

#[test]
fn rebase_now_on_a_state_it_cannot_read_says_so_and_moves_nothing() {
    for ask in [true, false] {
        let mut world = behind("unread-state", Pr::YourCall, true);
        world.damage_state(KEY);
        let mut mocks = Mocks::default();
        mocks.git.expect_push_leased().never();
        let (ok, got) = press(&mut world, &mocks, &[KEY], ask);
        assert!(!ok, "{got}");
        assert_eq!(world.moved_by_you("rebase_again"), 0);
        assert!(message(&got).contains("no_such_state"), "{got}");
        assert!(!message(&got).contains("not one of your open PRs"), "{got}");
    }
}

#[test]
fn rebase_now_that_cannot_read_the_sessions_refuses_and_moves_nothing() {
    for ask in [true, false] {
        let mut world = behind("unread-sessions", Pr::YourCall, true);
        prw_store::testhelp::TestDb::rename_table(
            &world.state_dir.db(),
            "sessions",
            "sessions_gone",
        )
        .unwrap();
        let mut mocks = looks("0000111");
        mocks.git.expect_push_leased().never();
        let (ok, got) = press(&mut world, &mocks, &[KEY], ask);
        assert_eq!(world.state(KEY), Pr::YourCall, "{got}");
        assert_eq!(world.moved_by_you("rebase_again"), 0);
        assert!(!ok, "{got}");
        assert!(message(&got).contains("no such table: sessions"), "{got}");
    }
}

#[test]
fn rebase_now_on_leftover_files_at_the_own_head_refuses_at_its_question_and_its_press() {
    let mut world = behind("leftovers-own-head", Pr::BehindMain, true);
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(vec!["src/a.rs".into()]));
    mocks.git.expect_push_leased().never();
    for ask in [true, false] {
        let (ok, got) = press(&mut world, &mocks, &[KEY], ask);
        assert!(!ok, "{got}");
        assert_eq!(message(&got), LEFTOVERS);
    }
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn a_rebase_stopped_in_the_folder_is_run_again_by_the_press_never_read_as_unsaved_changes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let mut world = behind("stopped-press", Pr::BehindMain, true);
    let mut mocks = Mocks::default();
    let rebasing = Arc::new(AtomicBool::new(true));
    let seen = Arc::clone(&rebasing);
    let open = Arc::clone(&rebasing);
    let on_abort = Arc::clone(&rebasing);
    let on_clash = Arc::clone(&rebasing);
    mocks
        .git
        .expect_rebasing()
        .returning(move |_| seen.load(Ordering::SeqCst));
    mocks
        .git
        .expect_rebase_open()
        .returning(move |_| Ok(open.load(Ordering::SeqCst)));
    mocks
        .git
        .expect_rebase_abort()
        .times(1)
        .returning(move |_| {
            on_abort.store(false, Ordering::SeqCst);
            Ok(())
        });
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_resolve().returning(|_, name| match name {
        UPSTREAM => "aaaa111".parse().ok(),
        _ => "0000111".parse().ok(),
    });
    mocks.signed_in("me");
    mocks.host.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    mocks
        .git
        .expect_is_ancestor()
        .returning(|_, old, new| old == "aaaa166" && new == "0000111");
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("aaaa166".parse().unwrap()));
    mocks
        .git
        .expect_rebase_onto()
        .times(1)
        .returning(move |_, _, _| {
            on_clash.store(true, Ordering::SeqCst);
            Err(prw_core::git::Failed::Said("conflict".into()))
        });
    mocks
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Unmerged)
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_list().returning(Vec::new);
    mocks.git.expect_push_leased().never();

    let (ok, done) = press(&mut world, &mocks, &[KEY], false);

    assert!(ok, "{done}");
    assert!(!message(&done).contains("Unsaved changes"), "{done}");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
    assert_eq!(world.sessions(), 1);
}

#[test]
fn a_press_refused_in_conflicts_with_main_names_who_holds_the_pr() {
    let mut world = behind("conflicts-holder", Pr::ConflictsWithMain, true);
    let folder = world.worktree().display().to_string();
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_resolve().returning(|_, name| match name {
        UPSTREAM => "aaaa111".parse().ok(),
        _ => "0000111".parse().ok(),
    });
    mocks
        .host
        .expect_merged_into()
        .returning(|_, _| Ok(Vec::new()));
    mocks.stands_on_the_merged_head();
    mocks.sessions.expect_list().returning(Vec::new);

    let refusal = "orders #167: its card is Conflicts with main, so no rebase can start now: ";
    let (ok, got) = press(&mut world, &mocks, &[KEY], false);
    assert!(!ok, "{got}");
    assert_eq!(
        message(&got),
        format!("{refusal}no conflict session runs, Solve starts one")
    );

    world.session(&folder);
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(json!({"alive": true})));
    mocks.sessions.expect_list().returning(Vec::new);

    let (ok, got) = press(&mut world, &mocks, &[KEY], false);
    assert!(!ok, "{got}");
    assert_eq!(message(&got), format!("{refusal}fix167 holds it"));
}

enum Ending {
    OnItsBase,
    BaseMoved,
    LeaseLost,
}

fn ends(ending: &Ending) -> Mocks {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let mut mocks = Mocks::default();
    let rebased = Arc::new(AtomicBool::new(false));
    let (on_head, on_base) = (Arc::clone(&rebased), Arc::clone(&rebased));
    let moves = !matches!(ending, Ending::OnItsBase);
    let base_moves = matches!(ending, Ending::BaseMoved);
    mocks.signed_in("me");
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebase_open().returning(|_| Ok(false));
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_head().returning(move |_| {
        let head = if moves && on_head.load(Ordering::SeqCst) {
            "bbbb222"
        } else {
            "0000111"
        };
        Ok(head.parse().unwrap())
    });
    mocks
        .git
        .expect_resolve()
        .returning(move |_, name| match name {
            UPSTREAM if base_moves && on_base.load(Ordering::SeqCst) => "ffff999".parse().ok(),
            UPSTREAM => "aaaa111".parse().ok(),
            _ => "0000111".parse().ok(),
        });
    mocks
        .git
        .expect_rebase_onto()
        .times(1)
        .returning(move |_, _, _| {
            rebased.store(true, Ordering::SeqCst);
            Ok(())
        });
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_count().returning(|_, _, _| Ok(1));
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.host.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    mocks.git.expect_is_ancestor().returning(|_, _, _| false);
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("aaaa166".parse().unwrap()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(prw_core::git::Failed::Said("no pairs".into())));
    mocks.host.expect_comment_once().never();
    mocks.host.expect_set_base().never();
    if matches!(ending, Ending::LeaseLost) {
        mocks
            .git
            .expect_push_leased()
            .times(1)
            .returning(|_, _, _| {
                Err(prw_core::git::Failed::Said(
                    "! [rejected] stale info".into(),
                ))
            });
        mocks
            .git
            .expect_remote_head()
            .returning(|_, _| Ok("cccc333".parse().ok()));
    } else {
        mocks.git.expect_push_leased().never();
    }
    mocks
}

fn pressed_to_its_end(name: &str, ending: &Ending) -> String {
    let mut world = behind(name, Pr::BehindMain, true);
    let mocks = ends(ending);
    let (_, done) = press(&mut world, &mocks, &[KEY], false);
    message(&done).to_string()
}

#[test]
fn a_press_on_a_pr_already_on_its_base_says_so_not_that_someone_pushed() {
    let said = pressed_to_its_end("on-its-base", &Ending::OnItsBase);
    assert!(said.contains("already on its base"), "{said}");
    assert!(!said.contains("someone pushed"), "{said}");
}

#[test]
fn a_press_whose_base_moved_says_so_not_that_someone_pushed() {
    let said = pressed_to_its_end("base-moved", &Ending::BaseMoved);
    assert!(said.contains("base moved"), "{said}");
    assert!(!said.contains("someone pushed"), "{said}");
}

#[test]
fn a_press_whose_base_moved_does_not_ask_for_a_press_that_is_refused() {
    let mut world = behind("base-moved-again", Pr::BehindMain, true);
    let mocks = ends(&Ending::BaseMoved);

    let (_, first) = press(&mut world, &mocks, &[KEY], false);
    assert_eq!(world.state(KEY), Pr::InReview);
    let (ok, second) = press(&mut world, &mocks, &[KEY], false);

    assert!(!ok, "{second}");
    assert_eq!(
        message(&second),
        "orders #167: its card is In review, so no rebase can start now: \
         wait until it leaves that state"
    );
    assert!(
        !message(&first).ends_with("Press Rebase now again"),
        "{first}"
    );
    assert!(message(&first).ends_with("once its card says Behind main"));
}

#[test]
fn a_press_whose_push_lost_its_lease_says_someone_pushed_meanwhile() {
    let said = pressed_to_its_end("lease-lost", &Ending::LeaseLost);
    assert!(
        said.contains("someone pushed meanwhile, nothing pushed"),
        "{said}"
    );
}

#[test]
fn a_rebase_now_press_waits_while_the_watchers_rebase_runs() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let mut world = behind("press-turn-wait", Pr::BehindMain, true);
    let released = Arc::new(AtomicBool::new(false));
    let started = Arc::new(AtomicBool::new(false));
    let seen_released = Arc::clone(&released);
    let seen_started = Arc::clone(&started);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands_with(None, "Rebased on main", move || {
        seen_started.store(true, Ordering::SeqCst);
        assert!(
            seen_released.load(Ordering::SeqCst),
            "rebase_onto ran while another rebase held rebase.lock"
        );
    });
    let state_dir = world.state_dir.clone();
    let another = crate::turn::Turn::take(&state_dir, "orders#168", By::Job).unwrap();
    let (told, hears) = std::sync::mpsc::sync_channel(1);
    let (ok, done) = std::thread::scope(|scope| {
        let pressed = scope.spawn(|| {
            told.send(()).unwrap();
            press(&mut world, &mocks, &[KEY], false)
        });
        hears.recv().unwrap();
        assert!(!started.load(Ordering::SeqCst));
        released.store(true, Ordering::SeqCst);
        drop(another);
        pressed.join().unwrap()
    });
    assert!(ok, "{done}");
    assert_eq!(message(&done), "Rebased orders #167");
    assert_eq!(world.state(KEY), Pr::InReview);
}
