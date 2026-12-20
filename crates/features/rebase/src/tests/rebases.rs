use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use prw_core::git::Failed;
use prw_core::githost::{PrState, Wrote};
use prw_pr::pr::Pr;
use prw_store::keep;

use crate::result::Last;
use crate::world::{picture, Mocks, World, BRANCH, KEY, NOW, UPSTREAM};

use super::*;

const ABOVE: &str = "orders#168";
const ABOVE_BRANCH: &str = "ORD-6-on-top";
const TOP: &str = "orders#169";
const FROM: &str = prw_push::push::REBASED_FROM;

struct Layer {
    key: &'static str,
    folder: PathBuf,
    branch: &'static str,
    before: &'static str,
    after: &'static str,
}

#[derive(Default)]
struct Seen {
    moved: Vec<&'static str>,
    rebased: Vec<String>,
    pushed: Vec<String>,
    comments: Vec<String>,
}

struct Stack {
    layers: Vec<Layer>,
    holds: Vec<(&'static str, &'static str)>,
    lost: Vec<&'static str>,
    seen: Mutex<Seen>,
}

impl Stack {
    fn layer_at(&self, at: &std::path::Path) -> Option<&Layer> {
        self.layers.iter().find(|one| one.folder == at)
    }

    fn head_of(&self, layer: &Layer) -> &'static str {
        if self.seen.lock().unwrap().moved.contains(&layer.key) {
            layer.after
        } else {
            layer.before
        }
    }

    fn head_at(&self, at: &std::path::Path) -> &'static str {
        self.layer_at(at).map_or("0000111", |one| self.head_of(one))
    }

    fn resolve(&self, at: &std::path::Path, name: &str) -> Option<String> {
        if name == UPSTREAM {
            return Some("aaaa111".into());
        }
        if name == "HEAD" {
            return Some(self.head_at(at).into());
        }
        let Some(branch) = name.strip_prefix("refs/remotes/origin/") else {
            return Some(name.into());
        };
        let layer = self.layers.iter().find(|one| one.branch == branch)?;
        Some(self.head_of(layer).into())
    }
}

fn stacked(world: &mut World, layers: &[(&'static str, &'static str, &'static str, &'static str)]) {
    world.pr(KEY, Pr::BehindMain, picture("0000111"));
    world.worktree();
    let mut base = BRANCH;
    for (key, branch, before, _) in layers {
        let card = Picture {
            base: base.into(),
            branch: (*branch).into(),
            ..picture(before)
        };
        world.pr(key, Pr::InReview, card);
        let place = world.state_dir.pr_worktree(&key.parse().unwrap());
        std::fs::create_dir_all(place.join(".git")).unwrap();
        base = branch;
    }
}

fn stack_of(
    world: &World,
    layers: &[(&'static str, &'static str, &'static str, &'static str)],
) -> Stack {
    let at = |key: &str| world.state_dir.pr_worktree(&key.parse().unwrap());
    let mut all = vec![Layer {
        key: KEY,
        folder: at(KEY),
        branch: BRANCH,
        before: "0000111",
        after: "bbbb222",
    }];
    all.extend(layers.iter().map(|(key, branch, before, after)| Layer {
        key,
        folder: at(key),
        branch,
        before,
        after,
    }));
    Stack {
        layers: all,
        holds: Vec::new(),
        lost: Vec::new(),
        seen: Mutex::default(),
    }
}

fn moving(stack: Stack) -> (Mocks, Arc<Stack>) {
    let stack = Arc::new(stack);
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_head()
        .returning(move |at| Ok(seen.head_at(at).parse().unwrap()));
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_resolve()
        .returning(move |at, name| seen.resolve(at, name).and_then(|sha| sha.parse().ok()));
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_rebase_onto()
        .returning(move |at, upstream, since| {
            let layer = seen.layer_at(at).unwrap();
            let mut log = seen.seen.lock().unwrap();
            log.rebased
                .push(format!("{} {upstream} {since:?}", layer.key));
            log.moved.push(layer.key);
            Ok(())
        });
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_is_ancestor()
        .returning(move |at, old, new| {
            let new = if new == "HEAD" { seen.head_at(at) } else { new };
            seen.holds.contains(&(old, new))
        });
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_push_leased()
        .returning(move |_, branch, read| {
            seen.seen
                .lock()
                .unwrap()
                .pushed
                .push(format!("{branch} {read}"));
            if seen.lost.contains(&branch) {
                Err(Failed::Said("! [rejected] stale info".into()))
            } else {
                Ok(())
            }
        });
    mocks
        .git
        .expect_remote_head()
        .returning(|_, _| Ok("cccc333".parse().ok()));
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_count().returning(|_, _, _| Ok(1));
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("aaaa000".parse().unwrap()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(Failed::Said("no pairs".into())));
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.host.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    let seen = Arc::clone(&stack);
    mocks
        .host
        .expect_comment_once()
        .returning(move |_, number, body| {
            seen.seen
                .lock()
                .unwrap()
                .comments
                .push(format!("#{number} {body}"));
            Wrote::Done(String::new())
        });
    mocks.host.expect_set_base().never();
    (mocks, stack)
}

const ON_TOP: (&str, &str, &str, &str) = (ABOVE, ABOVE_BRANCH, "dddd444", "eeee555");

fn rebased_by_check(world: &mut World, mocks: &Mocks) -> Ran {
    let state_dir = world.state_dir.clone();
    mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), KEY, By::Check)
        .unwrap()
}

#[test]
fn a_pr_of_yours_built_on_the_rebased_one_moves_onto_its_new_head() {
    let mut world = World::new("follows-check");
    stacked(&mut world, &[ON_TOP]);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);

    let ran = rebased_by_check(&mut world, &mocks);

    assert!(matches!(ran, Ran::Done(_, "rebased")));
    let seen = stack.seen.lock().unwrap();
    assert_eq!(
        seen.rebased,
        vec![
            format!("{KEY} {UPSTREAM} None"),
            format!("{ABOVE} refs/remotes/origin/{BRANCH} Some(\"0000111\")"),
        ]
    );
    assert_eq!(
        seen.pushed,
        vec![
            format!("{BRANCH} 0000111"),
            format!("{ABOVE_BRANCH} dddd444")
        ]
    );
    assert!(
        seen.comments
            .iter()
            .any(|one| one.starts_with("#168 ") && one.contains("Rebased on #167 `bbbb222`")),
        "{:?}",
        seen.comments
    );
    drop(seen);
    assert_eq!(world.note(FROM, ABOVE).as_deref(), Some("dddd444"));
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_rebase_now_moves_the_prs_built_on_it_too() {
    let mut world = World::new("follows-press");
    stacked(&mut world, &[ON_TOP]);
    let mut card = world.pictured(KEY);
    card.main_diff.behind_main = true;
    world.picture(KEY, card);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);
    let state_dir = world.state_dir.clone();
    let (ok, body) = {
        let mut ctx = world.ctx(NOW);
        let lane = DirectCtx::on(&mut ctx);
        crate::now::Pressed::press_in(&lane, Ok(mocks.rebases(&state_dir)), &[KEY], false)
    };

    assert!(ok, "{body}");
    let seen = stack.seen.lock().unwrap();
    assert_eq!(
        seen.pushed,
        vec![
            format!("{BRANCH} 0000111"),
            format!("{ABOVE_BRANCH} dddd444")
        ]
    );
    drop(seen);
    assert_eq!(world.note(FROM, ABOVE).as_deref(), Some("dddd444"));
}

#[test]
fn a_pr_that_no_longer_holds_the_old_head_stays() {
    let mut world = World::new("follows-not-held");
    stacked(&mut world, &[ON_TOP]);
    let (mocks, stack) = moving(stack_of(&world, &[ON_TOP]));

    rebased_by_check(&mut world, &mocks);

    let seen = stack.seen.lock().unwrap();
    assert_eq!(seen.rebased, vec![format!("{KEY} {UPSTREAM} None")]);
    assert_eq!(seen.pushed, vec![format!("{BRANCH} 0000111")]);
    drop(seen);
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_teammates_pr_built_on_the_rebased_one_stays() {
    let mut world = World::new("follows-teammate");
    stacked(&mut world, &[ON_TOP]);
    let theirs = Picture {
        mine: false,
        ..world.pictured(ABOVE)
    };
    let facts = serde_json::to_string(&theirs).unwrap();
    keep::Keep::on(&world.conn)
        .put_picture(prw_pr::engine::PR, ABOVE, NOW, &facts)
        .unwrap();
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);

    rebased_by_check(&mut world, &mocks);

    let seen = stack.seen.lock().unwrap();
    assert_eq!(seen.pushed, vec![format!("{BRANCH} 0000111")]);
    drop(seen);
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_follower_whose_lease_is_refused_keeps_its_head_and_note() {
    let mut world = World::new("follows-lost");
    stacked(&mut world, &[ON_TOP]);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    stack.lost.push(ABOVE_BRANCH);
    let (mocks, stack) = moving(stack);

    rebased_by_check(&mut world, &mocks);

    assert_eq!(stack.seen.lock().unwrap().pushed.len(), 2);
    assert_eq!(world.note(FROM, ABOVE), None);
    assert_eq!(world.pictured(ABOVE).head_str(), "dddd444");
    let last = Last::read(&world.ctx(NOW), ABOVE).unwrap();
    assert!(last.text.contains("pushed meanwhile"), "{}", last.text);
}

#[test]
fn the_prs_built_on_a_follower_move_after_it() {
    let top = (TOP, "ORD-7-the-top", "ffff666", "9999777");
    let mut world = World::new("follows-chain");
    stacked(&mut world, &[ON_TOP, top]);
    let mut stack = stack_of(&world, &[ON_TOP, top]);
    stack.holds.push(("0000111", "dddd444"));
    stack.holds.push(("dddd444", "ffff666"));
    let (mocks, stack) = moving(stack);

    rebased_by_check(&mut world, &mocks);

    let seen = stack.seen.lock().unwrap();
    assert_eq!(
        seen.rebased,
        vec![
            format!("{KEY} {UPSTREAM} None"),
            format!("{ABOVE} refs/remotes/origin/{BRANCH} Some(\"0000111\")"),
            format!("{TOP} refs/remotes/origin/{ABOVE_BRANCH} Some(\"dddd444\")"),
        ]
    );
    assert_eq!(
        seen.pushed.last().map(String::as_str),
        Some("ORD-7-the-top ffff666")
    );
}

#[test]
fn a_lost_lease_on_the_rebased_pr_moves_no_follower() {
    let mut world = World::new("follows-base-lost");
    stacked(&mut world, &[ON_TOP]);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    stack.lost.push(BRANCH);
    let (mocks, stack) = moving(stack);

    rebased_by_check(&mut world, &mocks);

    let seen = stack.seen.lock().unwrap();
    assert_eq!(seen.rebased, vec![format!("{KEY} {UPSTREAM} None")]);
    assert_eq!(seen.pushed, vec![format!("{BRANCH} 0000111")]);
}

#[test]
fn a_stacked_pr_waits_for_its_base() {
    let mut world = World::behind("stacked");
    let mut above = picture("dddd444");
    above.base = BRANCH.into();
    above.branch = "ORD-6-on-top".into();
    world.pr("orders#168", Pr::BehindMain, above);
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), "orders#168", By::Check)
        .unwrap();
    assert!(
        matches!(&ran, Ran::Waits(why) if why == "orders#168 is built on orders#167, which is behind main first")
    );
}

#[test]
fn a_pr_whose_parent_squash_merged_moves_only_its_own_commits() {
    let mut world = World::new("squashed-run");
    let mut conflicted = picture("0000111");
    conflicted.main_diff.conflicts = true;
    world.pr(KEY, Pr::BehindMain, conflicted);
    let place = world.worktree();
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks
        .git
        .expect_head()
        .times(1)
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.checked_out("0000111");
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.host.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    mocks.host.expect_merged_into().returning(|_, _| {
        Ok(vec![(
            prw_types::PrNumber::new(166),
            "aaaa166".parse().unwrap(),
        )])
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
        .withf(move |at, upstream, since| {
            at == place && upstream == UPSTREAM && since.as_deref() == Some("aaaa166")
        })
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(prw_core::git::Failed::Said("no pairs".into())));
    mocks
        .git
        .expect_push_leased()
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .host
        .expect_comment_once()
        .withf(|_, number, body| {
            *number == prw_types::PrNumber::new(167)
                && body.contains("#166 merged; rebased on main")
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    mocks.host.expect_set_base().never();
    let state_dir = world.state_dir.clone();
    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), KEY, By::Check)
        .unwrap();
    assert!(matches!(ran, Ran::Done(_, "rebased")));
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_rebase_succeeds_without_me_in_config() {
    let mut world = World::behind("no-me");
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "notifications": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}]
        })
        .to_string(),
    )
    .unwrap();
    let place = world.worktree();
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks
        .git
        .expect_head()
        .times(1)
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.checked_out("0000111");
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.host.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("aaaa000".parse().unwrap()));
    mocks
        .git
        .expect_rebase_onto()
        .withf(move |at, upstream, _| at == place && upstream == UPSTREAM)
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(prw_core::git::Failed::Said("no pairs".into())));
    mocks
        .git
        .expect_push_leased()
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .host
        .expect_comment_once()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let state_dir = world.state_dir.clone();
    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), KEY, By::Check)
        .unwrap();
    assert!(matches!(ran, Ran::Done(_, "rebased")));
    assert_eq!(world.state(KEY), Pr::InReview);
}
