use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use prw_core::git::{Failed, Files};
use prw_core::githost::{PrState, Wrote};
use prw_core::session::Kind;
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_sessions::testhelp::TestSessions;
use prw_store::keep;
use prw_store::prjob::{MockJobSpawning, PrWork};

use crate::conflict::ConflictJob;
use crate::result::Last;
use crate::rules::rebase::START_KEPT;
use crate::world::{
    letters, picture, send_pass, Mocks, World, BRANCH, ENDING, KEY, NOW, PAUSED, QUEUED, RUNNING,
    UPSTREAM,
};

use super::*;

#[path = "waiting.rs"]
mod waiting;

const ABOVE: &str = "orders#168";
const ABOVE_BRANCH: &str = "ORD-6-on-top";
const TOP: &str = "orders#169";
const FROM: &str = prw_push::rebasedfrom::RebasedFrom::NOTE;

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
    lost: Mutex<Vec<&'static str>>,
    silent: Mutex<Vec<(&'static str, &'static str)>>,
    stopped: Mutex<Vec<&'static str>>,
    clashes: Mutex<Vec<&'static str>>,
    changed: Vec<&'static str>,
    seen: Mutex<Seen>,
}

impl Stack {
    fn stopped_at(&self, at: &std::path::Path) -> bool {
        self.layer_at(at)
            .is_some_and(|one| self.stopped.lock().unwrap().contains(&one.key))
    }

    fn clashes_at(&self, at: &std::path::Path) -> bool {
        self.layer_at(at)
            .is_some_and(|one| self.clashes.lock().unwrap().contains(&one.key))
    }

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
        lost: Mutex::default(),
        silent: Mutex::default(),
        stopped: Mutex::default(),
        clashes: Mutex::default(),
        changed: Vec::new(),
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
            if seen.clashes_at(at) {
                seen.stopped.lock().unwrap().push(layer.key);
                return Err(Failed::Said("conflict".into()));
            }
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
            let new = seen.resolve(at, new).unwrap();
            seen.holds.contains(&(old, new.as_str()))
        });
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_merge_base()
        .returning(move |at, old, head| {
            let head = seen.resolve(at, head).unwrap_or_default();
            if seen.silent.lock().unwrap().contains(&(old, head.as_str())) {
                return Err(Failed::TimedOut);
            }
            let shared = if seen.holds.contains(&(old, head.as_str())) {
                old
            } else {
                "aaaa000"
            };
            Ok(shared.parse().unwrap())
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
            if seen.lost.lock().unwrap().contains(&branch) {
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
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_rebasing()
        .returning(move |at| seen.stopped_at(at));
    let seen = Arc::clone(&stack);
    mocks
        .git
        .expect_rebase_open()
        .returning(move |at| Ok(seen.stopped_at(at)));
    let seen = Arc::clone(&stack);
    mocks.git.expect_rebase_continue().returning(move |at| {
        let layer = seen.layer_at(at).unwrap();
        seen.stopped.lock().unwrap().retain(|one| *one != layer.key);
        seen.seen.lock().unwrap().moved.push(layer.key);
        Ok(())
    });
    let seen = Arc::clone(&stack);
    mocks.git.expect_detach().returning(move |at, _| {
        let layer = seen.layer_at(at).unwrap();
        seen.seen
            .lock()
            .unwrap()
            .moved
            .retain(|one| *one != layer.key);
        Ok(())
    });
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    let seen = Arc::clone(&stack);
    mocks.git.expect_files().returning(move |at, which| {
        let changed = seen
            .layer_at(at)
            .is_some_and(|one| seen.changed.contains(&one.key));
        let unmerged = which == Files::Unmerged && seen.clashes_at(at);
        Ok(if unmerged || changed && which == Files::Changed {
            vec!["src/totals.rs".into()]
        } else {
            Vec::new()
        })
    });
    mocks.git.expect_count().returning(|_, _, _| Ok(1));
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
    stack.lost.get_mut().unwrap().push(ABOVE_BRANCH);
    let (mocks, stack) = moving(stack);

    rebased_by_check(&mut world, &mocks);

    assert_eq!(stack.seen.lock().unwrap().pushed.len(), 2);
    assert_eq!(world.note(FROM, ABOVE), None);
    assert_eq!(world.pictured(ABOVE).head_str(), "dddd444");
    let last = Last::read(&world.ctx(NOW), ABOVE).unwrap().unwrap();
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
    stack.lost.get_mut().unwrap().push(BRANCH);
    let (mocks, stack) = moving(stack);

    rebased_by_check(&mut world, &mocks);

    let seen = stack.seen.lock().unwrap();
    assert_eq!(seen.rebased, vec![format!("{KEY} {UPSTREAM} None")]);
    assert_eq!(seen.pushed, vec![format!("{BRANCH} 0000111")]);
}

#[test]
fn a_last_result_that_cannot_be_read_is_an_error_that_names_the_pr() {
    let mut world = World::behind("due-unread");
    let shown = world.pictured(KEY);
    world.keep_note("rebase-result", KEY, r#"{"state": "rebased"}"#);
    assert_eq!(Last::due(&world.ctx(NOW), &shown), Ok(true));
    world.break_note("rebase-result", KEY);

    let why = Last::due(&world.ctx(NOW), &shown).unwrap_err().line;

    let named = format!("{KEY}: its last rebase could not be read: ");
    assert!(why.starts_with(&named), "{why}");
    world.mend_note("rebase-result", KEY);
    assert_eq!(Last::due(&world.ctx(NOW), &shown), Ok(true));
}

#[test]
fn a_last_result_that_does_not_parse_is_due() {
    let mut world = World::behind("due-damaged");
    world.keep_note("rebase-result", KEY, "{");
    let shown = world.pictured(KEY);
    assert_eq!(Last::due(&world.ctx(NOW), &shown), Ok(true));
}

fn auto_rebasing(world: &World) {
    prw_core::config::Settings::put(
        &world.state_dir,
        &["auto_rebase"],
        serde_json::json!({"on": true}),
    )
    .unwrap();
}

fn pushed_below(world: &mut World) -> Stack {
    stacked(world, &[ON_TOP]);
    world.enter(KEY, Pr::InReview);
    let card = Picture {
        head: "bbbb222".parse().ok(),
        ..world.pictured(KEY)
    };
    world.picture(KEY, card);
    world.keep_note(FROM, KEY, "0000111");
    auto_rebasing(world);
    let mut stack = stack_of(world, &[ON_TOP]);
    stack.seen.get_mut().unwrap().moved.push(KEY);
    stack
}

fn checked(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    crate::act::Act::each(&mut world.ctx(NOW), mocks.rebases(&state_dir)).unwrap();
}

fn pushes_above(stack: &Stack) -> usize {
    let seen = stack.seen.lock().unwrap();
    seen.pushed
        .iter()
        .filter(|one| one.starts_with(ABOVE_BRANCH))
        .count()
}

#[test]
fn a_check_moves_the_prs_built_on_one_a_fix_session_pushed() {
    let mut world = World::new("follows-fix-push");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    let seen = stack.seen.lock().unwrap();
    assert_eq!(
        seen.rebased,
        vec![format!(
            "{ABOVE} refs/remotes/origin/{BRANCH} Some(\"0000111\")"
        )]
    );
    assert_eq!(seen.pushed, vec![format!("{ABOVE_BRANCH} dddd444")]);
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
fn a_check_moves_the_prs_built_on_one_a_conflict_session_pushed() {
    let mut world = World::new("follows-conflict-push");
    stacked(&mut world, &[ON_TOP]);
    world.enter(KEY, Pr::ConflictsWithMain);
    world.started();
    auto_rebasing(&world);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    stack.stopped.get_mut().unwrap().push(KEY);
    let (mocks, stack) = moving(stack);
    let state_dir = world.state_dir.clone();
    ConflictJob::of(mocks.rebases(&state_dir))
        .solved(&mut world.ctx(NOW), &KEY.parse().unwrap(), None)
        .unwrap();
    assert_eq!(pushes_above(&stack), 0);

    checked(&mut world, &mocks);

    assert_eq!(
        stack.seen.lock().unwrap().pushed,
        vec![
            format!("{BRANCH} 0000111"),
            format!("{ABOVE_BRANCH} dddd444")
        ]
    );
    assert_eq!(world.note(FROM, ABOVE).as_deref(), Some("dddd444"));
}

#[test]
fn a_follower_passed_over_at_one_check_moves_at_a_later_one() {
    let mut world = World::new("follows-later");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    stack.lost.get_mut().unwrap().push(ABOVE_BRANCH);
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);
    assert_eq!(world.pictured(ABOVE).head_str(), "dddd444");
    stack.lost.lock().unwrap().clear();
    checked(&mut world, &mocks);

    assert_eq!(pushes_above(&stack), 2);
    assert_eq!(world.note(FROM, ABOVE).as_deref(), Some("dddd444"));
}

#[test]
fn a_pushed_pr_that_cannot_be_read_stops_no_follower_of_another() {
    let mut world = World::new("follows-beside-unread");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    let unread = "billing#9";
    world.pr(unread, Pr::InReview, picture("ffff666"));
    keep::Keep::on(&world.conn)
        .note_put(FROM, unread, "ffff000")
        .unwrap();
    world.damage_picture(unread);
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    assert_eq!(pushes_above(&stack), 1);
}

#[test]
fn a_check_leaves_a_teammates_pr_on_top_alone() {
    let mut world = World::new("follows-check-teammate");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    let theirs = Picture {
        mine: false,
        ..world.pictured(ABOVE)
    };
    let facts = serde_json::to_string(&theirs).unwrap();
    keep::Keep::on(&world.conn)
        .put_picture(prw_pr::engine::PR, ABOVE, NOW, &facts)
        .unwrap();
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    assert_eq!(stack.seen.lock().unwrap().rebased, Vec::<String>::new());
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_check_leaves_a_follower_whose_head_moved_alone() {
    let mut world = World::new("follows-check-moved");
    let stack = pushed_below(&mut world);
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    assert_eq!(stack.seen.lock().unwrap().pushed, Vec::<String>::new());
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_check_moves_nothing_on_a_base_pr_watch_never_pushed() {
    let mut world = World::new("follows-check-no-note");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    keep::Keep::on(&world.conn).note_del(FROM, KEY).unwrap();
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    assert_eq!(stack.seen.lock().unwrap().pushed, Vec::<String>::new());
}

#[test]
fn a_second_check_with_nothing_new_moves_nothing() {
    let mut world = World::new("follows-check-twice");
    let mut stack = pushed_below(&mut world);
    stack.holds.extend([
        ("0000111", "dddd444"),
        ("0000111", "eeee555"),
        ("bbbb222", "eeee555"),
    ]);
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    assert_eq!(pushes_above(&stack), 1);
}

#[test]
fn a_check_with_auto_rebase_off_moves_no_follower() {
    let mut world = World::new("follows-check-off");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    prw_core::config::Settings::put(
        &world.state_dir,
        &["auto_rebase"],
        serde_json::json!({"on": false}),
    )
    .unwrap();
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    assert_eq!(stack.seen.lock().unwrap().pushed, Vec::<String>::new());
}

fn conflicted_above(world: &mut World) -> Stack {
    let mut stack = pushed_below(world);
    stack.holds.push(("0000111", "dddd444"));
    let mut card = world.pictured(ABOVE);
    card.main_diff.conflicts = true;
    world.picture(ABOVE, card);
    world.enter(ABOVE, Pr::ConflictsWithMain);
    stack
}

fn solving_above(world: &mut World) -> Stack {
    let mut stack = conflicted_above(world);
    world.session_on(ABOVE, Kind::Conflict);
    world.keep_note(START_KEPT, ABOVE, &started_above());
    stack.stopped.get_mut().unwrap().push(ABOVE);
    stack.changed.push(ABOVE);
    stack
}

fn started_above() -> String {
    format!("dddd444 bbbb222 refs/remotes/origin/{BRANCH}")
}

fn solved_above(world: &mut World) -> Stack {
    let mut stack = conflicted_above(world);
    let solved = format!("{} eeee555", started_above());
    world.keep_note(START_KEPT, ABOVE, &solved);
    stack.seen.get_mut().unwrap().moved.push(ABOVE);
    stack
}

fn rebases_run(stack: &Stack) -> usize {
    stack.seen.lock().unwrap().rebased.len()
}

#[test]
fn a_follower_its_conflict_session_works_on_stays_and_its_solved_conflict_goes_out_once() {
    let mut world = World::new("follows-solving");
    let stack = solving_above(&mut world);
    let (mocks, stack) = moving(stack);
    let before = world.moves(ABOVE);

    for check in ["first", "second"] {
        checked(&mut world, &mocks);

        assert_eq!(world.moves(ABOVE), before, "{check} check");
        assert_eq!(world.state(ABOVE), Pr::ConflictsWithMain, "{check} check");
        assert_eq!(rebases_run(&stack), 0, "{check} check");
        assert_eq!(world.sessions(), 1, "{check} check");
    }

    let state_dir = world.state_dir.clone();
    ConflictJob::of(mocks.rebases(&state_dir))
        .solved(&mut world.ctx(NOW), &ABOVE.parse().unwrap(), None)
        .unwrap();

    assert_eq!(pushes_above(&stack), 1);
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_follower_with_a_solved_conflict_still_to_push_stays_until_its_job_pushed_it() {
    let mut world = World::new("follows-solved");
    let stack = solved_above(&mut world);
    let (mocks, stack) = moving(stack);
    let jobs = MockJobSpawning::starts_once(ABOVE, PrWork::ConflictPush);
    world.reg.run_jobs_on(Arc::new(jobs));
    let before = world.moves(ABOVE);

    checked(&mut world, &mocks);

    assert_eq!(world.moves(ABOVE), before);
    assert_eq!(world.state(ABOVE), Pr::ConflictsWithMain);
    assert_eq!(pushes_above(&stack), 0);

    let state_dir = world.state_dir.clone();
    ConflictJob::of(mocks.rebases(&state_dir))
        .start(&mut world.ctx(NOW), ABOVE)
        .unwrap();
    assert_eq!(pushes_above(&stack), 1);
    assert_eq!(rebases_run(&stack), 0);
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_check_pushes_the_solved_conflict_of_a_follower_and_never_calls_it_behind() {
    let mut world = World::new("follows-solved-check");
    let stack = solved_above(&mut world);
    let (mocks, stack) = moving(stack);
    let before = world.moves(ABOVE);

    checked(&mut world, &mocks);

    assert_eq!(
        world.moves(ABOVE),
        before + 1,
        "from the conflict to review"
    );
    assert_eq!(world.state(ABOVE), Pr::InReview);
    assert_eq!(pushes_above(&stack), 1);
    assert_eq!(rebases_run(&stack), 0);
}

#[test]
fn a_follower_whose_own_job_runs_stays_until_the_job_ended() {
    let mut world = World::new("follows-own-job");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::runs(ABOVE)));
    let before = world.moves(ABOVE);

    checked(&mut world, &mocks);
    assert_eq!(world.moves(ABOVE), before);
    assert_eq!(pushes_above(&stack), 0);

    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));
    checked(&mut world, &mocks);
    moves_from_the_first_head(&stack);
}

fn follower_in(world: &mut World, state: Pr) -> Stack {
    let mut stack = pushed_below(world);
    stack.holds.push(("0000111", "dddd444"));
    world.enter(ABOVE, state);
    stack
}

fn moved_in(world: &mut World, mocks: &Mocks, by: By) {
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    Followers::new(mocks.rebases(&state_dir)).move_in(&DirectCtx::on(&mut ctx), KEY, by);
}

#[test]
fn a_follower_its_fix_session_works_on_stays_in_fixing() {
    let mut world = World::new("follows-fixing");
    let mut stack = follower_in(&mut world, Pr::Fixing);
    world.session_on(ABOVE, Kind::Fix);
    stack.changed.push(ABOVE);
    let (mocks, stack) = moving(stack);
    let before = world.moves(ABOVE);

    checked(&mut world, &mocks);
    assert_eq!(world.state(ABOVE), Pr::Fixing);

    moved_in(&mut world, &mocks, By::Press);
    assert_eq!(world.state(ABOVE), Pr::Fixing);
    assert_eq!(world.moves(ABOVE), before);
    assert_eq!(rebases_run(&stack), 0);
}

#[test]
fn a_follower_in_fixing_moves_once_its_fix_session_ended() {
    let mut world = World::new("follows-fixed");
    let stack = follower_in(&mut world, Pr::Fixing);
    world.session_on(ABOVE, Kind::Fix);
    let (mocks, stack) = moving(stack);
    checked(&mut world, &mocks);
    assert_eq!(rebases_run(&stack), 0);

    Record::remove(&mut world.conn, &"fix168".parse().unwrap()).unwrap();
    checked(&mut world, &mocks);

    moves_from_the_first_head(&stack);
}

#[test]
fn a_fix_session_holds_no_follower_that_is_not_in_fixing() {
    for (name, state) in [
        ("follows-idle-review", Pr::InReview),
        ("follows-idle-approval", Pr::WaitsForApproval),
        ("follows-idle-behind", Pr::BehindMain),
    ] {
        let mut world = World::new(name);
        let stack = follower_in(&mut world, state);
        world.session_on(ABOVE, Kind::Fix);
        let (mocks, stack) = moving(stack);

        moved_in(&mut world, &mocks, By::Check);

        moves_from_the_first_head(&stack);
    }
}

#[test]
fn a_follower_in_your_call_moves_by_a_press_only() {
    for (name, by, rebases) in [
        ("follows-call-check", By::Check, 0),
        ("follows-call-job", By::Job, 0),
        ("follows-call-press", By::Press, 1),
    ] {
        let mut world = World::new(name);
        let stack = follower_in(&mut world, Pr::YourCall);
        let (mocks, stack) = moving(stack);

        moved_in(&mut world, &mocks, by);

        assert_eq!(rebases_run(&stack), rebases, "{name}");
        assert_eq!(world.state(ABOVE) == Pr::YourCall, rebases == 0, "{name}");
    }
}

#[test]
fn a_follower_stays_with_one_line_while_what_works_on_it_cannot_be_read() {
    type Breaks = fn(&mut World);
    let cases: [(&str, Breaks); 3] = [
        ("follows-sessions-unread", |world| {
            let damaged = "fix-shop-9".parse().unwrap();
            TestSessions::damaged_running(&mut world.conn, &damaged).unwrap();
        }),
        ("follows-start-unread", |world| {
            world.break_note(START_KEPT, ABOVE);
        }),
        ("follows-last-unread", |world| {
            world.keep_note("rebase-result", ABOVE, "{}");
            world.break_note("rebase-result", ABOVE);
        }),
    ];
    for (name, breaks) in cases {
        for by in [By::Check, By::Job, By::Press] {
            let mut world = World::new(name);
            let stack = solved_above(&mut world);
            breaks(&mut world);
            let (mocks, stack) = moving(stack);
            let before = world.moves(ABOVE);

            let ((), lines) = prw_core::log::captured(|| moved_in(&mut world, &mocks, by));

            assert_eq!(world.moves(ABOVE), before, "{name}");
            assert_eq!(rebases_run(&stack), 0, "{name}");
            assert_eq!(lines.len(), 1, "{name}: {lines:?}");
            assert!(lines[0].starts_with(&format!("{ABOVE}: ")), "{lines:?}");
        }
    }
}

#[test]
fn a_follower_in_conflict_that_nobody_works_on_is_rebased_again() {
    let mut world = World::new("follows-conflict-free");
    let stack = conflicted_above(&mut world);
    let (mocks, stack) = moving(stack);
    let jobs = MockJobSpawning::starts_once(ABOVE, PrWork::Conflict);
    world.reg.run_jobs_on(Arc::new(jobs));

    checked(&mut world, &mocks);

    moves_from_the_first_head(&stack);
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

const BESIDE: &str = "orders#170";
const BESIDE_BRANCH: &str = "ORD-8-beside";
const YOURS: &str = "ORD-6 by hand";

fn on_its_ticket(world: &mut World) {
    let card = Picture {
        ticket: "ORD-6".parse().ok(),
        ..world.pictured(ABOVE)
    };
    world.picture(ABOVE, card);
}

fn beside(world: &mut World, stack: &mut Stack) {
    let card = Picture {
        base: BRANCH.into(),
        branch: BESIDE_BRANCH.into(),
        ..picture("ffff888")
    };
    world.pr(BESIDE, Pr::InReview, card);
    let folder = world.state_dir.pr_worktree(&BESIDE.parse().unwrap());
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    stack.layers.push(Layer {
        key: BESIDE,
        folder,
        branch: BESIDE_BRANCH,
        before: "ffff888",
        after: "9999888",
    });
    stack.holds.push(("0000111", "ffff888"));
}

fn left_alone(lines: &[String]) -> bool {
    let line = format!("{ABOVE}: left alone: ORD-6 is held by your session {YOURS}");
    lines.iter().any(|one| one.starts_with(&line))
}

#[test]
fn a_follower_your_session_holds_stays_when_a_check_rebases_its_base() {
    let mut world = World::new("follows-held");
    stacked(&mut world, &[ON_TOP]);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    let heard = mocks.hears();

    let (ran, lines) = prw_core::log::captured(|| rebased_by_check(&mut world, &mocks));

    assert!(matches!(ran, Ran::Done(_, "rebased")));
    let pushed = stack.seen.lock().unwrap().pushed.clone();
    assert_eq!(pushed, [format!("{BRANCH} 0000111")]);
    assert_eq!(world.state(ABOVE), Pr::InReview);
    assert_eq!(world.pictured(ABOVE).head_str(), "dddd444");
    assert_eq!(world.note(FROM, ABOVE), None);
    assert!(Last::read(&world.ctx(NOW), ABOVE).unwrap().is_none());
    assert!(left_alone(&lines), "{lines:?}");
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    let moved = format!("origin/{BRANCH} moved on");
    assert!(heard[0].contains(&moved), "{}", heard[0]);
    assert!(!heard[0].contains("main"), "{}", heard[0]);
}

#[test]
fn a_follower_your_session_holds_stays_at_a_later_check() {
    let mut world = World::new("follows-held-later");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    mocks.hears();

    let ((), lines) = prw_core::log::captured(|| checked(&mut world, &mocks));

    assert_eq!(pushes_above(&stack), 0);
    assert_eq!(world.state(ABOVE), Pr::InReview);
    assert!(left_alone(&lines), "{lines:?}");
}

#[test]
fn a_follower_someone_claimed_stays_with_no_session_to_tell() {
    let mut world = World::new("follows-claimed");
    let mut stack = pushed_below(&mut world);
    world.keep_note(prw_pr::autofix::CLAIMED, ABOVE, "a terminal");
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);

    let ((), lines) = prw_core::log::captured(|| checked(&mut world, &mocks));

    assert_eq!(pushes_above(&stack), 0);
    assert_eq!(world.state(ABOVE), Pr::InReview);
    let line = format!("{ABOVE}: left alone: {ABOVE} is claimed by a terminal");
    assert!(lines.iter().any(|one| one.starts_with(&line)), "{lines:?}");
}

#[test]
fn a_free_follower_moves_beside_a_held_one() {
    let mut world = World::new("follows-held-beside");
    let mut stack = pushed_below(&mut world);
    world.keep_note(prw_pr::autofix::CLAIMED, ABOVE, "a terminal");
    stack.holds.push(("0000111", "dddd444"));
    beside(&mut world, &mut stack);
    let (mocks, stack) = moving(stack);

    checked(&mut world, &mocks);

    let pushed = stack.seen.lock().unwrap().pushed.clone();
    assert_eq!(pushed, [format!("{BESIDE_BRANCH} ffff888")]);
    assert_eq!(world.note(FROM, BESIDE).as_deref(), Some("ffff888"));
}

#[test]
fn the_session_of_a_held_follower_hears_of_each_new_head_of_its_base_once() {
    let mut world = World::new("follows-held-once");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    stack.holds.push(("0000111", "dddd444"));
    stack.holds.push(("bbbb222", "dddd555"));
    let (mut mocks, stack) = moving(stack);
    let heard = mocks.hears();

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(heard.lock().unwrap().len(), 1);

    for (key, head) in [(KEY, "cccc333"), (ABOVE, "dddd555")] {
        let card = Picture {
            head: head.parse().ok(),
            ..world.pictured(key)
        };
        world.picture(key, card);
    }
    world.keep_note(FROM, KEY, "bbbb222 0000111");
    checked(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(heard.lock().unwrap().len(), 2);
    assert_eq!(pushes_above(&stack), 0);
}

const BEHIND_ABOVE: &str = "orders#168 is behind ORD-5-the-thing: origin/ORD-5-the-thing moved on. Your session holds \
     it, so PR Watch does not rebase it. Rebase `ORD-6-on-top` with `git rebase --onto origin/ORD-5-the-thing \
     0000111` and push it.";

fn heard_above(name: &str, state: Pr, set_up: impl FnOnce(&mut World)) -> Vec<String> {
    let mut world = World::new(name);
    let mut stack = conflicted_above(&mut world);
    world.enter(ABOVE, state);
    on_its_ticket(&mut world);
    let card = Picture {
        tip: "bbbb222".parse().ok(),
        ..world.pictured(ABOVE)
    };
    world.picture(ABOVE, card);
    world.your_session(YOURS);
    set_up(&mut world);
    stack.holds.push(("aaaa000", "dddd444"));
    let (mut mocks, _) = moving(stack);
    let heard = mocks.hears();

    checked(&mut world, &mocks);

    letters(&heard)
}

#[test]
fn the_session_of_a_follower_is_told_to_move_only_its_own_commits() {
    for (name, state) in [
        ("told-by-its-base", Pr::InReview),
        ("told-by-its-turn", Pr::BehindMain),
    ] {
        assert_eq!(heard_above(name, state, |_| {}), [BEHIND_ABOVE], "{name}");
    }
}

#[test]
fn the_session_of_a_follower_is_told_the_old_head_its_pr_stands_on() {
    for state in [Pr::InReview, Pr::BehindMain] {
        let heard = heard_above("told-twice-moved", state, |world| {
            world.keep_note(FROM, KEY, "cccc333 0000111 aaaa000");
        });
        assert_eq!(heard, [BEHIND_ABOVE]);
    }
}

#[test]
fn the_session_of_a_follower_in_conflict_is_told_to_move_only_its_own_commits() {
    let heard = heard_above("told-conflict", Pr::ConflictsWithMain, |_| {});
    assert_eq!(
        heard.first().map(String::as_str),
        Some(
            "orders#168 conflicts with ORD-5-the-thing at bbbb222. Your session holds it, so PR Watch starts no \
             rebase. Rebase `ORD-6-on-top` with `git rebase --onto origin/ORD-5-the-thing 0000111`, solve each file, \
             run the tests, `git add` your fixes, then run `ticket-workflow fixes-staged orders 168 --folder <your \
             folder>`. PR Watch pushes it with a lease on origin's head."
        )
    );
}

#[test]
fn the_session_of_a_pr_whose_base_someone_else_pushed_is_told_of_a_plain_rebase() {
    let heard = heard_above("told-no-old-head", Pr::BehindMain, |world| {
        keep::Keep::on(&world.conn).note_del(FROM, KEY).unwrap();
    });
    assert_eq!(
        heard,
        [
            "orders#168 is behind ORD-5-the-thing: origin/ORD-5-the-thing moved on. Your session holds it, so PR \
             Watch does not rebase it. Rebase `ORD-6-on-top` onto origin/ORD-5-the-thing and push it."
        ]
    );
}

fn base_moves_again(world: &mut World) {
    let card = Picture {
        head: "cccc333".parse().ok(),
        ..world.pictured(KEY)
    };
    world.picture(KEY, card);
    world.keep_note(FROM, KEY, "bbbb222 0000111");
}

fn moves_from_the_first_head(stack: &Stack) {
    let seen = stack.seen.lock().unwrap();
    assert_eq!(seen.pushed, [format!("{ABOVE_BRANCH} dddd444")]);
    let onto = format!("{ABOVE} refs/remotes/origin/{BRANCH} Some(\"0000111\")");
    assert_eq!(seen.rebased, [onto]);
}

#[test]
fn a_held_follower_left_on_its_first_base_hears_of_the_second_move_too() {
    let mut world = World::new("follows-held-twice");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    let heard = mocks.hears();

    checked(&mut world, &mocks);
    assert_eq!(heard.lock().unwrap().len(), 1);
    base_moves_again(&mut world);
    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    assert_eq!(heard.lock().unwrap().len(), 2);
    assert_eq!(pushes_above(&stack), 0);
    assert_eq!(world.state(ABOVE), Pr::InReview);
}

#[test]
fn a_follower_moves_when_its_session_ends_after_its_base_moved_twice() {
    let mut world = World::new("follows-freed-twice");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    mocks.hears();
    checked(&mut world, &mocks);
    base_moves_again(&mut world);
    checked(&mut world, &mocks);
    assert_eq!(pushes_above(&stack), 0);

    world.your_session_ends();
    checked(&mut world, &mocks);

    moves_from_the_first_head(&stack);
}

#[test]
fn a_follower_moves_when_its_session_ends() {
    let mut world = World::new("follows-freed");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    mocks.hears();
    checked(&mut world, &mocks);
    assert_eq!(pushes_above(&stack), 0);

    world.your_session_ends();
    checked(&mut world, &mocks);

    moves_from_the_first_head(&stack);
}

#[test]
fn a_follower_moves_when_its_claim_is_taken_away() {
    let mut world = World::new("follows-unclaimed");
    let mut stack = pushed_below(&mut world);
    world.keep_note(prw_pr::autofix::CLAIMED, ABOVE, "a terminal");
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);
    checked(&mut world, &mocks);
    assert_eq!(pushes_above(&stack), 0);

    keep::Keep::on(&world.conn)
        .note_del(prw_pr::autofix::CLAIMED, ABOVE)
        .unwrap();
    checked(&mut world, &mocks);

    moves_from_the_first_head(&stack);
}

#[test]
fn a_second_rebase_keeps_both_old_heads_newest_first() {
    let mut world = World::new("follows-two-heads");
    stacked(&mut world, &[]);
    world.keep_note(FROM, KEY, "aaaa000");
    let (mocks, _) = moving(stack_of(&world, &[]));

    rebased_by_check(&mut world, &mocks);

    assert_eq!(world.note(FROM, KEY).as_deref(), Some("0000111 aaaa000"));
}

#[test]
fn a_pr_is_not_rebased_while_the_old_heads_of_its_base_cannot_be_read() {
    let mut world = World::new("follows-heads-unread");
    let stack = pushed_below(&mut world);
    world.enter(ABOVE, Pr::BehindMain);
    world.break_note(FROM, KEY);
    let (mocks, stack) = moving(stack);
    let state_dir = world.state_dir.clone();

    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), ABOVE, By::Check);

    assert!(ran.is_err());
    assert_eq!(stack.seen.lock().unwrap().rebased, Vec::<String>::new());
}

const MIDDLE: (&str, &str, &str, &str) = (ABOVE, ABOVE_BRANCH, "eeee555", "eeee556");
const ON_MIDDLE: (&str, &str, &str, &str) = (TOP, "ORD-7-top", "ffff666", "ffff777");

fn top_behind_a_middle_you_moved(world: &mut World) -> Stack {
    stacked(world, &[MIDDLE, ON_MIDDLE]);
    world.enter(KEY, Pr::InReview);
    world.enter(TOP, Pr::BehindMain);
    world.keep_note(FROM, KEY, "0000111");
    let mut stack = stack_of(world, &[MIDDLE, ON_MIDDLE]);
    stack.seen.get_mut().unwrap().moved.push(KEY);
    stack.holds.push(("0000111", "ffff666"));
    stack
}

fn top_rebased(world: &mut World, stack: Stack) -> Vec<String> {
    let (mocks, stack) = moving(stack);
    let state_dir = world.state_dir.clone();
    mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), TOP, By::Check)
        .unwrap();
    let rebased = stack.seen.lock().unwrap().rebased.clone();
    rebased
}

fn top_from(since: Option<&str>) -> [String; 1] {
    [format!(
        "{TOP} refs/remotes/origin/{ABOVE_BRANCH} {since:?}"
    )]
}

#[test]
fn the_top_of_three_prs_moves_without_the_lowest_ones_old_commits() {
    let mut world = World::new("three-top");
    let stack = top_behind_a_middle_you_moved(&mut world);

    assert_eq!(top_rebased(&mut world, stack), top_from(Some("0000111")));
}

#[test]
fn the_top_of_three_prs_gets_a_plain_rebase_while_the_middle_one_holds_the_lowest_ones_old_head() {
    let mut world = World::new("three-middle-stays");
    let mut stack = top_behind_a_middle_you_moved(&mut world);
    stack.holds.push(("0000111", "eeee555"));

    assert_eq!(top_rebased(&mut world, stack), top_from(None));
}

#[test]
fn the_top_of_three_prs_that_holds_no_old_head_gets_a_plain_rebase() {
    let mut world = World::new("three-no-old-head");
    let mut stack = top_behind_a_middle_you_moved(&mut world);
    stack.holds.clear();

    assert_eq!(top_rebased(&mut world, stack), top_from(None));
}

#[test]
fn the_top_of_three_prs_starts_from_the_middle_ones_old_head_when_one_is_kept() {
    for (name, lowest_reads) in [("three-nearest", true), ("three-nearest-unread", false)] {
        let mut world = World::new(name);
        let mut stack = top_behind_a_middle_you_moved(&mut world);
        world.keep_note(FROM, ABOVE, "dddd444");
        stack.holds.push(("dddd444", "ffff666"));
        if !lowest_reads {
            world.break_note(FROM, KEY);
        }

        let rebased = top_rebased(&mut world, stack);

        assert_eq!(rebased, top_from(Some("dddd444")), "{name}");
    }
}

#[test]
fn the_top_of_three_prs_is_not_rebased_while_the_lowest_ones_old_heads_cannot_be_read() {
    let mut world = World::new("three-unread");
    let stack = top_behind_a_middle_you_moved(&mut world);
    world.break_note(FROM, KEY);
    let (mocks, stack) = moving(stack);
    let state_dir = world.state_dir.clone();

    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), TOP, By::Check);

    assert!(ran.is_err());
    assert_eq!(stack.seen.lock().unwrap().rebased, Vec::<String>::new());
}

#[test]
fn the_top_of_three_prs_is_not_rebased_while_git_cannot_say_what_it_stood_on() {
    for (name, silent_about) in [
        ("three-silent-top", "ffff666"),
        ("three-silent-middle", "eeee555"),
    ] {
        let mut world = World::new(name);
        let stack = top_behind_a_middle_you_moved(&mut world);
        stack.silent.lock().unwrap().push(("0000111", silent_about));
        let (mocks, stack) = moving(stack);
        let state_dir = world.state_dir.clone();

        let ran = mocks
            .rebases(&state_dir)
            .run(&mut world.ctx(NOW), TOP, By::Check);

        assert!(ran.is_err(), "{name}");
        let rebased = stack.seen.lock().unwrap().rebased.clone();
        assert_eq!(rebased, Vec::<String>::new(), "{name}");
    }
}

#[test]
fn a_pr_on_two_prs_built_on_each_other_gets_a_plain_rebase() {
    let mut world = World::new("three-in-a-ring");
    let mut stack = top_behind_a_middle_you_moved(&mut world);
    stack.holds.clear();
    let lowest = Picture {
        base: ABOVE_BRANCH.into(),
        ..world.pictured(KEY)
    };
    world.picture(KEY, lowest);

    assert_eq!(top_rebased(&mut world, stack), top_from(None));
}

fn heard_on_top(name: &str, middle_holds_the_old_head: bool) -> Vec<String> {
    let mut world = World::new(name);
    let mut stack = top_behind_a_middle_you_moved(&mut world);
    if middle_holds_the_old_head {
        stack.holds.push(("0000111", "eeee555"));
    }
    let card = Picture {
        ticket: "ORD-6".parse().ok(),
        ..world.pictured(TOP)
    };
    world.picture(TOP, card);
    auto_rebasing(&world);
    world.your_session(YOURS);
    let (mut mocks, _) = moving(stack);
    let heard = mocks.hears();

    checked(&mut world, &mocks);

    letters(&heard)
}

#[test]
fn the_session_of_the_top_of_three_prs_is_told_to_leave_the_lowest_ones_old_commits() {
    assert_eq!(
        heard_on_top("three-told", false),
        [
            "orders#169 is behind ORD-6-on-top: origin/ORD-6-on-top moved on. Your session holds it, so PR Watch \
             does not rebase it. Rebase `ORD-7-top` with `git rebase --onto origin/ORD-6-on-top 0000111` and push it."
        ]
    );
}

#[test]
fn the_session_of_the_top_of_three_prs_is_told_of_a_plain_rebase_while_the_middle_one_stays() {
    let heard = heard_on_top("three-told-plain", true);
    let plain = "Rebase `ORD-7-top` onto origin/ORD-6-on-top and push it.";
    assert!(heard.iter().any(|one| one.ends_with(plain)), "{heard:?}");
}

#[test]
fn a_held_follower_that_falls_behind_is_told_once_for_each_head_of_its_base() {
    let mut world = World::new("follows-held-behind");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    let heard = mocks.hears();

    checked(&mut world, &mocks);
    world.enter(ABOVE, Pr::BehindMain);
    checked(&mut world, &mocks);
    assert_eq!(heard.lock().unwrap().len(), 1, "one move is told once");

    base_moves_again(&mut world);
    checked(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(heard.lock().unwrap().len(), 2, "the next move is told too");
    assert_eq!(pushes_above(&stack), 0);
}

#[test]
fn a_follower_whose_own_switch_is_off_moves_by_a_press_only() {
    for (name, by, pushes) in [
        ("follows-switch-check", By::Check, 0),
        ("follows-switch-job", By::Job, 0),
        ("follows-switch-press", By::Press, 1),
    ] {
        let mut world = World::new(name);
        stacked(&mut world, &[ON_TOP]);
        keep::Keep::on(&world.conn)
            .put_switch(ABOVE, "auto_rebase", false)
            .unwrap();
        let mut stack = stack_of(&world, &[ON_TOP]);
        stack.holds.push(("0000111", "dddd444"));
        let (mocks, stack) = moving(stack);
        let state_dir = world.state_dir.clone();

        mocks
            .rebases(&state_dir)
            .run(&mut world.ctx(NOW), KEY, by)
            .unwrap();

        assert_eq!(pushes_above(&stack), pushes, "{name}");
        assert_eq!(world.state(ABOVE), Pr::InReview, "{name}");
    }
}

#[test]
fn a_follower_your_session_holds_stays_when_you_press_rebase_now_on_its_base() {
    let mut world = World::new("follows-held-press");
    stacked(&mut world, &[ON_TOP]);
    on_its_ticket(&mut world);
    world.your_session(YOURS);
    let mut card = world.pictured(KEY);
    card.main_diff.behind_main = true;
    world.picture(KEY, card);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    let (mut mocks, stack) = moving(stack);
    let heard = mocks.hears();
    let state_dir = world.state_dir.clone();

    let (ok, body) = {
        let mut ctx = world.ctx(NOW);
        let lane = DirectCtx::on(&mut ctx);
        crate::now::Pressed::press_in(&lane, Ok(mocks.rebases(&state_dir)), &[KEY], false)
    };

    assert!(ok, "{body}");
    let pushed = stack.seen.lock().unwrap().pushed.clone();
    assert_eq!(pushed, [format!("{BRANCH} 0000111")]);
    assert_eq!(world.state(ABOVE), Pr::InReview);
    assert_eq!(heard.lock().unwrap().len(), 1);
}

#[test]
fn a_follower_whose_holder_cannot_be_read_stays_and_the_next_one_moves() {
    let mut world = World::new("follows-held-unread");
    let mut stack = pushed_below(&mut world);
    on_its_ticket(&mut world);
    world.keep_note("ticket-claim", "ORD-6", "{");
    stack.holds.push(("0000111", "dddd444"));
    beside(&mut world, &mut stack);
    let (mocks, stack) = moving(stack);

    let ((), lines) = prw_core::log::captured(|| checked(&mut world, &mocks));

    let pushed = stack.seen.lock().unwrap().pushed.clone();
    assert_eq!(pushed, [format!("{BESIDE_BRANCH} ffff888")]);
    assert_eq!(world.state(ABOVE), Pr::InReview);
    let line = format!("{ABOVE}: left alone: ORD-6's claim could not be read");
    assert!(lines.iter().any(|one| one.starts_with(&line)), "{lines:?}");
}

fn waits_for_its_review(lines: &[String]) -> usize {
    let line = format!("{ABOVE}: left where it is while its private review runs");
    lines.iter().filter(|one| **one == line).count()
}

fn reviewed(world: &mut World, events: &[(&str, &str)]) {
    send_pass(&mut world.conn, ABOVE, events, NOW);
}

#[test]
fn a_follower_stays_while_its_private_review_runs_and_moves_when_it_ends() {
    for (name, review, ends) in [
        ("follows-review-runs", RUNNING, ("done", "session:review")),
        ("follows-review-ending", ENDING, ("done", "app")),
    ] {
        let mut world = World::new(name);
        let mut stack = pushed_below(&mut world);
        stack.holds.push(("0000111", "dddd444"));
        let (mocks, stack) = moving(stack);
        reviewed(&mut world, review);

        let ((), lines) = prw_core::log::captured(|| {
            checked(&mut world, &mocks);
            checked(&mut world, &mocks);
        });

        assert_eq!(pushes_above(&stack), 0, "{name}");
        assert_eq!(world.state(ABOVE), Pr::InReview, "{name}");
        assert_eq!(waits_for_its_review(&lines), 1, "{name}: {lines:?}");

        reviewed(&mut world, &[ends]);
        checked(&mut world, &mocks);

        moves_from_the_first_head(&stack);
    }
}

#[test]
fn a_follower_moves_when_its_private_review_ends_after_its_base_moved_twice() {
    let mut world = World::new("follows-review-twice");
    let mut stack = pushed_below(&mut world);
    stack.holds.push(("0000111", "dddd444"));
    let (mocks, stack) = moving(stack);
    reviewed(&mut world, RUNNING);

    let ((), lines) = prw_core::log::captured(|| {
        checked(&mut world, &mocks);
        base_moves_again(&mut world);
        checked(&mut world, &mocks);
        checked(&mut world, &mocks);
    });
    assert_eq!(pushes_above(&stack), 0);
    assert_eq!(waits_for_its_review(&lines), 2, "{lines:?}");

    reviewed(&mut world, &[("done", "session:review")]);
    checked(&mut world, &mocks);

    moves_from_the_first_head(&stack);
}

#[test]
fn a_follower_under_review_stays_whoever_rebases_its_base() {
    for (name, by) in [
        ("follows-review-check", By::Check),
        ("follows-review-job", By::Job),
        ("follows-review-press", By::Press),
    ] {
        let mut world = World::new(name);
        stacked(&mut world, &[ON_TOP]);
        reviewed(&mut world, RUNNING);
        let mut stack = stack_of(&world, &[ON_TOP]);
        stack.holds.push(("0000111", "dddd444"));
        let (mocks, stack) = moving(stack);
        let state_dir = world.state_dir.clone();

        let (ran, lines) = prw_core::log::captured(|| {
            mocks
                .rebases(&state_dir)
                .run(&mut world.ctx(NOW), KEY, by)
                .unwrap()
        });

        assert!(matches!(ran, Ran::Done(_, "rebased")), "{name}");
        let pushed = stack.seen.lock().unwrap().pushed.clone();
        assert_eq!(pushed, [format!("{BRANCH} 0000111")], "{name}");
        assert_eq!(world.state(ABOVE), Pr::InReview, "{name}");
        assert_eq!(waits_for_its_review(&lines), 1, "{name}: {lines:?}");
    }
}

#[test]
fn a_follower_whose_private_review_waits_moves() {
    for (name, review) in [
        ("follows-review-queued", QUEUED),
        ("follows-review-paused", PAUSED),
    ] {
        let mut world = World::new(name);
        let mut stack = pushed_below(&mut world);
        stack.holds.push(("0000111", "dddd444"));
        let (mocks, stack) = moving(stack);
        reviewed(&mut world, review);

        let ((), lines) = prw_core::log::captured(|| checked(&mut world, &mocks));

        moves_from_the_first_head(&stack);
        assert_eq!(waits_for_its_review(&lines), 0, "{name}: {lines:?}");
    }
}

#[test]
fn a_follower_whose_private_review_cannot_be_read_stays_and_the_next_one_moves() {
    let mut world = World::new("follows-review-unread");
    stacked(&mut world, &[ON_TOP]);
    reviewed(&mut world, RUNNING);
    world.damage_pass(ABOVE);
    let mut stack = stack_of(&world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    beside(&mut world, &mut stack);
    let (mocks, stack) = moving(stack);

    let (ran, lines) = prw_core::log::captured(|| rebased_by_check(&mut world, &mocks));

    assert!(matches!(ran, Ran::Done(_, "rebased")));
    let pushed = stack.seen.lock().unwrap().pushed.clone();
    let moved = [
        format!("{BRANCH} 0000111"),
        format!("{BESIDE_BRANCH} ffff888"),
    ];
    assert_eq!(pushed, moved);
    let unread = format!("{ABOVE}: its review is in no_such_state, no state of a review");
    let said = lines.iter().filter(|one| **one == unread).count();
    assert_eq!(said, 1, "{lines:?}");
}

#[test]
fn a_pr_behind_main_is_rebased_beside_a_pr_that_cannot_be_read() {
    let mut world = World::behind("beside-unread");
    world.worktree();
    world.pr("orders#165", Pr::InReview, picture("eeee555"));
    world.damage_picture("orders#165");
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    let state_dir = world.state_dir.clone();

    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), KEY, By::Check)
        .map_err(|why| why.to_string());

    assert!(matches!(&ran, Ok(Ran::Done(..))), "{:?}", ran.err());
    assert_eq!(world.state(KEY), Pr::InReview);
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
    mocks.squash_merged();
    mocks.stands_on_the_merged_head();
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
