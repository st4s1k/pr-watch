use prw_core::git::MockGit;
use prw_core::session::Kind;
use prw_pr::autofix::CLAIMED;
use prw_pr::call::REREAD_WHY;
use prw_pr::pr::Pr;
use prw_sessions::testhelp::TestSessions;
use prw_store::claimed;
use prw_store::pushoutcome::PushOutcome;

use crate::pushworld::{picture, Mocks, World, BRANCH, KEY, NOW};

use super::*;

const FIX_SESSION: &str = "fix-orders-167";

fn a_fix_in_the_folder() -> Mocks {
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_staged().returning(|_| Ok(true));
    git.expect_resolve().returning(|_, _| None);
    git.expect_worktrees()
        .returning(|dir| Ok(vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))]));
    git.expect_rebasing_branches().returning(|_| Ok(Vec::new()));
    git.expect_clean().returning(|_| false);
    Mocks {
        git,
        ..Mocks::default()
    }
}

fn stage(world: &mut World) -> Result<Staged, Failure> {
    let state_dir = world.state_dir.clone();
    let folder = world.worktree().to_string_lossy().into_owned();
    let pr: PrKey = KEY.parse().unwrap();
    a_fix_in_the_folder().parts().stage().run(
        &mut world.ctx(NOW),
        &state_dir,
        &pr,
        Some(&folder),
        None,
        false,
    )
}

fn auto_push(world: &World, on: bool) {
    prw_store::keep::Keep::on(&world.conn)
        .put_switch(KEY, "auto_push", on)
        .unwrap();
}

fn with_a_session(name: &str, state: Pr) -> World {
    let mut world = World::new(name);
    std::env::set_var("CLAUDE_CONFIG_DIR", &world.folder);
    let of_ticket = Picture {
        ticket: "ORD-5".parse().ok(),
        ..picture("aaaa111")
    };
    world.pr(KEY, state, of_ticket);
    world.session(FIX_SESSION, Kind::Fix);
    world
}

fn past_its_limit(name: &str) -> World {
    let mut world = with_a_session(name, Pr::Fixing);
    let why = format!("{REREAD_WHY}GitHub says Checks running");
    world.enter_because(KEY, Pr::YourCall, &why);
    world
}

fn assert_refused(world: &mut World, state: Pr, line: &str) {
    let why = stage(world).err().unwrap().line;
    assert_eq!(why, line);
    assert_eq!(world.state(KEY), state);
    assert_eq!(world.staged_heads(KEY), None);
}

fn assert_no_fix_job(world: &mut World, state: Pr, word: &str) {
    let line = format!("no fix job runs on {KEY}: it is {word}");
    assert_refused(world, state, &line);
}

#[test]
fn stage_shell_stages_fixes_and_holds_when_checkout_is_dirty() {
    let mut world = World::new("stage-shell");
    world.pr(KEY, Pr::Fixing, picture("aaaa111"));
    auto_push(&world, true);
    let staged = stage(&mut world).unwrap();
    assert_eq!(staged.outcome, "held");
    assert_eq!(PushOutcome::of(world.ctx(NOW).conn, KEY), None);
}

#[test]
fn a_fix_session_past_the_limit_still_hands_in_its_fix() {
    for (name, push, state) in [
        ("limit-staged", false, Pr::Staged),
        ("limit-pushing", true, Pr::Pushing),
    ] {
        let mut world = past_its_limit(name);
        auto_push(&world, push);
        stage(&mut world).unwrap();
        assert_eq!(world.state(KEY), state);
    }
}

#[test]
fn a_fix_is_refused_once_its_session_gave_the_pr_to_you() {
    let mut world = with_a_session("session-your-call", Pr::Fixing);
    let job = world.job(KEY);
    PullRequest::done(&mut world.ctx(NOW), KEY, "your_call", &job).unwrap();
    assert_no_fix_job(&mut world, Pr::YourCall, "Your call");
}

#[test]
fn a_fix_past_the_limit_is_refused_once_its_session_ended() {
    let mut world = past_its_limit("limit-ended");
    world.end(FIX_SESSION);
    assert_no_fix_job(&mut world, Pr::YourCall, "Your call");
}

#[test]
fn a_fix_past_the_limit_is_refused_once_you_sent_the_pr_to_a_rebase() {
    let mut world = past_its_limit("limit-rebase");
    world.enter(KEY, Pr::BehindMain);
    assert_no_fix_job(&mut world, Pr::BehindMain, "Behind main");
}

#[test]
fn a_fix_past_the_limit_is_refused_once_you_claimed_the_pr() {
    let mut world = past_its_limit("limit-claimed-pr");
    auto_push(&world, true);
    world.keep_note(CLAIMED, KEY, "a terminal");
    let line = "held by a terminal, nothing to stage";
    assert_refused(&mut world, Pr::YourCall, line);
}

#[test]
fn a_fix_past_the_limit_is_refused_once_its_ticket_is_claimed_also_by_a_claim_that_cannot_be_read()
{
    for (name, note, holder) in [
        ("limit-claimed", r#"{"by": "ann", "at": "t"}"#, "ann"),
        ("limit-unread", "{", "someone"),
    ] {
        let mut world = past_its_limit(name);
        auto_push(&world, true);
        world.keep_note(claimed::NOTE, "ORD-5", note);
        let line = format!("held by {holder}, nothing to stage");
        assert_refused(&mut world, Pr::YourCall, &line);
    }
}

#[test]
fn a_fix_with_checks_running_is_refused_once_you_claimed_the_pr() {
    let mut world = with_a_session("checks-claimed", Pr::ChecksRunning);
    auto_push(&world, true);
    world.keep_note(CLAIMED, KEY, "a terminal");
    let line = "held by a terminal, nothing to stage";
    assert_refused(&mut world, Pr::ChecksRunning, line);
}

#[test]
fn a_solved_conflict_is_not_staged_while_your_sessions_cannot_be_read_and_the_refusal_says_why() {
    let mut world = World::new("stage-unread");
    std::env::set_var("CLAUDE_CONFIG_DIR", &world.folder);
    world.pr(KEY, Pr::ConflictsWithMain, picture("aaaa111"));
    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();

    let why = mocks
        .parts()
        .stage()
        .run(&mut world.ctx(NOW), &state_dir, &pr, None, None, false)
        .err()
        .unwrap()
        .line;

    assert!(
        why.starts_with(&format!(
            "no fix job runs on {KEY}: it is Conflicts with main; \
             PR Watch cannot read its sessions right now: "
        )),
        "{why}"
    );
    let kept = PushOutcome::of(world.ctx(NOW).conn, KEY).unwrap();
    assert!(kept.why.contains(&why), "{}", kept.why);
}

fn two_moves_below() -> Mocks {
    let mut mocks = Mocks::default();
    let git = &mut mocks.git;
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_merge_base().returning(|_, one, _| {
        let sha = if one == "eeee555" {
            "cccc333"
        } else {
            "0000aaa"
        };
        Ok(sha.parse().unwrap())
    });
    git.expect_is_ancestor()
        .returning(|_, old, new| old == "0000111" && new == "dddd444");
    git.expect_range_diff()
        .returning(|_, old_base, _, _, _| match old_base {
            "0000111" => Ok("1:  dddd444 = 1:  eeee555 mine\n".into()),
            _ => Ok("1:  0000111 < -:  ------- below\n2:  dddd444 = 1:  eeee555 mine\n".into()),
        });
    git.expect_cherry()
        .returning(|_, _, _, _| Ok(vec!["0000111".into(), "dddd444".into()]));
    git.expect_changed().returning(|_, _, _| Ok(Vec::new()));
    git.expect_has_merge().returning(|_, _, _| Ok(false));
    git.expect_commit_lines()
        .returning(|_, _, _| Ok(vec!["mine".into()]));
    mocks
}

#[test]
fn a_branch_rebased_past_two_moves_of_its_base_is_rebased_not_diverged() {
    let mut world = World::new("rebased-two-moves");
    let origin = Picture {
        key: KEY.into(),
        base: "ORD-4-below".into(),
        base_pr: prw_types::PrNumber::new(166),
        ..picture("dddd444")
    };
    let mocks = two_moves_below();
    let branch = Branch {
        git: &mocks.git,
        folder: Path::new("/w"),
        picture: &origin,
        local: "eeee555",
    };

    world.keep_note("rebased-from", "orders#166", "bbbb222 0000111");
    assert!(branch.rebased(&world.ctx(NOW)).unwrap());

    world.keep_note("rebased-from", "orders#166", "bbbb222");
    assert!(!branch.rebased(&world.ctx(NOW)).unwrap());
}

#[test]
fn rebased_qualifies_untrusted_branch_names_when_fetching() {
    let mut world = World::new("rebased-flag-branch");
    let origin = Picture {
        key: KEY.into(),
        base: "--upload-pack=sh".into(),
        branch: "-f".into(),
        ..picture("dddd444")
    };
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_fetch()
        .times(1)
        .withf(|_, refs| refs == ["refs/heads/--upload-pack=sh", "refs/heads/-f"])
        .returning(|_, _| Err(prw_core::git::Failed::Said("stop".into())));
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Err(prw_core::git::Failed::Said("stop".into())));
    let branch = Branch {
        git: &mocks.git,
        folder: Path::new("/w"),
        picture: &origin,
        local: "eeee555",
    };

    assert!(!branch.rebased(&world.ctx(NOW)).unwrap());
}
