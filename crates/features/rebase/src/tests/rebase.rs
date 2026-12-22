use std::time::Duration;

use prw_core::git::Failed;
use prw_core::githost::PrState;
use prw_pr::pr::Pr;
use prw_store::store::SCHEMA;
use prw_store::testhelp::TestDb;
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::result::Last;
use crate::world::{picture, Mocks, World, BRANCH, KEY, NOW, PARENT_BRANCH, UPSTREAM};

use super::*;

fn base_below(name: &str, base: &str, below: Picture) -> Option<String> {
    let mut world = World::new(name);
    let above = Picture {
        base: base.into(),
        ..picture("0000111")
    };
    world.pr(KEY, Pr::BehindMain, above);
    world.pr("orders#166", Pr::WaitsForApproval, below);
    let above = world.pictured(KEY);
    let found = Rebase::base_of(&world.ctx(NOW), &above).unwrap();
    found.map(|(key, _)| key)
}

#[test]
fn the_pr_below_is_the_open_one_of_this_repo_whose_branch_is_the_base() {
    let parent = Picture {
        branch: PARENT_BRANCH.into(),
        ..picture("aaaa166")
    };
    let found = base_below("below-stack", PARENT_BRANCH, parent.clone());
    assert_eq!(found.as_deref(), Some("orders#166"));

    let mut fork = parent;
    fork.branch_state.fork = true;
    assert_eq!(base_below("below-fork", PARENT_BRANCH, fork), None);

    let release = Picture {
        branch: "main".into(),
        base: "release/1.0".into(),
        ..picture("aaaa166")
    };
    assert_eq!(base_below("below-release", "main", release), None);
}

fn base_beside_an_unread(name: &str, base: &str, unread: &str) -> Result<Option<String>, Failure> {
    let mut world = World::new(name);
    let above = Picture {
        base: base.into(),
        ..picture("0000111")
    };
    let parent = Picture {
        branch: PARENT_BRANCH.into(),
        ..picture("aaaa166")
    };
    world.pr(KEY, Pr::BehindMain, above);
    world.pr("orders#166", Pr::WaitsForApproval, parent);
    world.pr(unread, Pr::InReview, picture("eeee555"));
    world.damage_picture(unread);
    let above = world.pictured(KEY);
    let ctx = world.ctx(NOW);
    assert_eq!(
        PullRequest::open_keys(&ctx).unwrap(),
        [unread, "orders#166", KEY]
    );
    let found = Rebase::base_of(&ctx, &above)?;
    Ok(found.map(|(key, _)| key))
}

#[test]
fn a_pr_into_main_is_built_on_nothing_also_beside_an_unread_pr() {
    let found = base_beside_an_unread("unread-into-main", "main", "orders#165");
    assert_eq!(found.unwrap(), None);
}

#[test]
fn an_unread_pr_of_another_repo_does_not_hide_the_pr_below() {
    let found = base_beside_an_unread("unread-elsewhere", PARENT_BRANCH, "billing#1");
    assert_eq!(found.unwrap().as_deref(), Some("orders#166"));
}

#[test]
fn an_unread_pr_of_this_repo_may_be_the_pr_below_so_the_search_fails() {
    let found = base_beside_an_unread("unread-same-repo", PARENT_BRANCH, "orders#165");
    let why = found.unwrap_err().line;
    assert!(
        why.contains("cannot read what it stored about orders#165"),
        "{why}"
    );
}

fn solving(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::ConflictsWithMain, picture("0000111"));
    world
}

fn rebased() -> Mocks {
    let mut mocks = signed_in();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks
}

fn signed_in() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.git.expect_rebase_open().returning(|_| Ok(false));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.git.expect_resolve().returning(|_, name| match name {
        UPSTREAM => "aaaa111".parse().ok(),
        _ => None,
    });
    mocks
}

fn lands(mocks: &mut Mocks) {
    mocks
        .git
        .expect_push_leased()
        .withf(|_, branch, read| branch == BRANCH && read.as_str() == "0000111")
        .times(1)
        .returning(|_, _, _| Ok(()));
}

fn lost(mocks: &mut Mocks) {
    mocks
        .git
        .expect_push_leased()
        .withf(|_, _, read| read.as_str() == "0000111")
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("! [rejected] stale info".into())));
    mocks
        .git
        .expect_remote_head()
        .returning(|_, _| Ok("cccc333".parse().ok()));
}

fn pushes_nothing(mocks: &mut Mocks) {
    mocks.git.expect_push_leased().never();
}

fn ended(world: &mut World, mocks: &Mocks, kind: &str) -> Ran {
    try_ended(world, mocks, kind).unwrap()
}

fn try_ended(world: &mut World, mocks: &Mocks, kind: &str) -> Result<Ran, Failure> {
    let job = world.job(KEY);
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let picture = world.pictured(KEY);
    let folder = world.worktree();
    let rebase = Rebase {
        rebases: mocks.rebases(&state_dir),
        repo: &repo,
        pr: &pr,
        folder: &folder,
        picture: &picture,
    };
    rebase.ended(&mut world.ctx(NOW), kind, &job, None)
}

#[test]
fn a_rebase_is_pushed_with_a_lease_on_the_head_it_started_from() {
    let mut world = World::behind("pushed");
    world.started();
    let mut mocks = rebased();
    lands(&mut mocks);
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(matches!(ran, Ran::Done(_, "rebased")));
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.note("rebase-start", KEY), None);
    assert_eq!(
        world.note(RebasedFrom::NOTE, KEY).as_deref(),
        Some("0000111")
    );
}

#[test]
fn a_pr_merged_or_closed_by_hand_meanwhile_is_not_pushed_to() {
    for (name, state) in [
        ("merged-by-hand", PrState::Merged { sha: "c1".into() }),
        ("closed-by-hand", PrState::Closed),
    ] {
        let mut world = World::behind(name);
        world.started();
        let mut mocks = signed_in();
        mocks.host.expect_state().return_const(state);
        pushes_nothing(&mut mocks);
        let ran = ended(&mut world, &mocks, "rebase");
        assert!(matches!(ran, Ran::Waits(why) if why.contains("nothing is pushed")));
        assert_eq!(world.state(KEY), Pr::BehindMain, "the check reads its end");
        assert_eq!(world.note("rebase-start", KEY), None);
    }
}

#[test]
fn the_lease_is_on_the_start_head_not_the_newest_picture() {
    let mut world = solving("moved-picture");
    world.started();
    world.picture(KEY, picture("cccc333"));
    let mut mocks = rebased();
    lost(&mut mocks);
    let ran = ended(&mut world, &mocks, "conflict");
    assert!(matches!(ran, Ran::Done(_, "conflict lease lost")));
}

#[test]
fn a_lost_lease_says_pushed_meanwhile_and_ends_the_job() {
    let mut world = World::behind("lost");
    world.started();
    let mut mocks = rebased();
    lost(&mut mocks);
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(matches!(ran, Ran::Done(_, "rebase lease lost")));
    let last = Last::read(&world.ctx(NOW), KEY).unwrap().unwrap();
    assert_eq!(
        (last.state.as_str(), last.why.as_str()),
        ("skipped", "lease")
    );
    assert!(last.text.contains("pushed meanwhile"), "{}", last.text);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.note(RebasedFrom::NOTE, KEY), None);
}

#[test]
fn a_solved_conflict_is_pushed_with_a_lease() {
    let mut world = solving("solved");
    world.started();
    let mut mocks = rebased();
    lands(&mut mocks);
    let ran = ended(&mut world, &mocks, "conflict");
    assert!(matches!(ran, Ran::Done(_, "solved")));
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_base_that_moved_pushes_nothing() {
    let mut world = solving("base-moved");
    world.keep_note("rebase-start", KEY, &format!("0000111 bbbb000 {UPSTREAM}"));
    let mut mocks = rebased();
    pushes_nothing(&mut mocks);
    let (ran, lines) = prw_core::log::captured(|| ended(&mut world, &mocks, "conflict"));
    assert!(matches!(ran, Ran::Done(_, "base moved")));
    assert_eq!(
        lines,
        [format!(
            "{KEY}: the base moved while the conflict was solved; PR Watch looks again at its next check"
        )]
    );
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn no_start_head_pushes_nothing() {
    let mut world = solving("no-start");
    let mut mocks = rebased();
    pushes_nothing(&mut mocks);
    let (ran, lines) = prw_core::log::captured(|| ended(&mut world, &mocks, "conflict"));
    assert!(matches!(ran, Ran::Done(_, "no start head")));
    assert_eq!(
        lines,
        [format!(
            "{KEY}: no start head was kept for this rebase, so nothing is pushed; PR Watch looks again at its next check"
        )]
    );
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_start_head_that_cannot_be_read_pushes_nothing_and_stays_for_the_next_check() {
    for kind in ["rebase", "conflict"] {
        let mut world = if kind == "rebase" {
            World::behind("start-unread")
        } else {
            solving("start-unread-solved")
        };
        world.started();
        let before = (world.state(KEY), world.job(KEY));
        world.break_note("rebase-start", KEY);
        let mut mocks = rebased();
        pushes_nothing(&mut mocks);

        let (ran, lines) =
            prw_core::log::captured(|| try_ended(&mut world, &mocks, kind).map(|_| ()));

        assert!(ran.is_err(), "{kind}: {lines:?}");
        assert_eq!((world.state(KEY), world.job(KEY)), before, "{kind}");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains(KEY), "{lines:?}");
        assert!(lines[0].contains("start head could not be read"));
        assert!(!lines[0].contains("no start head was kept"));
        world.mend_note("rebase-start", KEY);
        assert_eq!(
            world.note("rebase-start", KEY),
            Some(format!("0000111 aaaa111 {UPSTREAM}"))
        );

        let mut mocks = rebased();
        lands(&mut mocks);
        let ran = ended(&mut world, &mocks, kind);
        assert!(matches!(ran, Ran::Done(_, "rebased" | "solved")), "{kind}");
        assert_eq!(world.state(KEY), Pr::InReview, "{kind}");
    }
}

#[test]
fn a_rebase_that_replays_nothing_pushes_nothing_and_says_nothing() {
    let mut world = World::behind("nothing");
    world.keep_note("rebase-start", KEY, &format!("bbbb222 aaaa111 {UPSTREAM}"));
    let mut mocks = rebased();
    pushes_nothing(&mut mocks);
    mocks.host.expect_comment_once().never();
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(matches!(ran, Ran::Done(_, "already on its base")));
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn nothing_is_pushed_while_gh_is_logged_in_as_someone_else() {
    let mut world = World::behind("mallory");
    world.watches(&json!({"repo": "acme/orders", "name": "orders", "me": "me"}));
    world.started();
    let mut mocks = Mocks::default();
    mocks.signed_in("mallory");
    mocks.git.expect_rebase_open().returning(|_| Ok(false));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    pushes_nothing(&mut mocks);
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(
        matches!(&ran, Ran::Waits(why) if why == "GitHub token does not post as you: nothing is pushed")
    );
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

fn still_open(answer: fn() -> Result<bool, Failed>) -> Mocks {
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.git.expect_rebase_open().returning(move |_| answer());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.git.expect_resolve().returning(|_, name| match name {
        UPSTREAM => "aaaa111".parse().ok(),
        _ => None,
    });
    mocks.git.expect_push_leased().times(0);
    mocks
}

#[test]
fn a_rebase_still_open_in_the_folder_is_never_pushed_and_waits() {
    let open: [fn() -> Result<bool, Failed>; 2] = [
        || Ok(true),
        || Err(Failed::Said("fatal: cannot run git".into())),
    ];
    for (at, answer) in open.into_iter().enumerate() {
        for kind in ["rebase", "conflict"] {
            let mut world = World::behind(&format!("still-open-{at}-{kind}"));
            world.started();
            let mocks = still_open(answer);
            let ran = ended(&mut world, &mocks, kind);
            assert!(
                matches!(&ran, Ran::Waits(why) if why == "git could not say the rebase ended: nothing is pushed"),
                "{kind} {at}"
            );
            assert_eq!(world.state(KEY), Pr::BehindMain);
            assert_eq!(
                world.note("rebase-start", KEY).as_deref(),
                Some(format!("0000111 aaaa111 {UPSTREAM}").as_str())
            );
            assert_eq!(world.note(RebasedFrom::NOTE, KEY), None);
        }
    }
}

#[test]
fn a_clean_checkout_of_yours_follows_the_pushed_head() {
    let mut world = World::behind("follows");
    world.started();
    let yours = world.folder.join("mine");
    std::fs::create_dir_all(yours.join(".git")).unwrap();
    world.watches(&json!({"repo": "acme/orders", "name": "orders", "folder": yours}));
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.git.expect_resolve().returning(|_, name| match name {
        UPSTREAM => "aaaa111".parse().ok(),
        "FETCH_HEAD" => "bbbb222".parse().ok(),
        _ => "0000111".parse().ok(),
    });
    let held = yours.clone();
    mocks
        .git
        .expect_worktrees()
        .returning(move |_| Ok(vec![(held.clone(), Some(format!("refs/heads/{BRANCH}")))]));
    mocks.git.expect_clean().returning(|_| true);
    mocks
        .git
        .expect_rebasing_branches()
        .returning(|_| Ok(Vec::new()));
    mocks.git.expect_rebase_open().returning(|_| Ok(false));
    mocks.git.expect_fetch_branch().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_reset_keep()
        .withf(move |at, new| at == yours && new.as_str() == "bbbb222")
        .times(1)
        .returning(|_, _| true);
    lands(&mut mocks);
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(matches!(ran, Ran::Done(_, "rebased")));
}

fn checked(world: &World, mocks: &mut Mocks, passed: bool) {
    world.watches(&json!({"repo": "acme/orders", "name": "orders",
        "auto_rebase": {"check": "test -f c.txt"}}));
    let place = world.worktree();
    mocks
        .programs
        .expect_run_check()
        .withf(move |at, command, limit| {
            at == place && command == "test -f c.txt" && *limit == Duration::from_mins(30)
        })
        .times(1)
        .returning(move |_, _, _| Ok((passed, "the tests broke".into())));
}

#[test]
fn a_passing_check_runs_in_the_worktree_and_lets_the_push_go() {
    let mut world = World::behind("check-passes");
    world.started();
    let mut mocks = rebased();
    checked(&world, &mut mocks, true);
    lands(&mut mocks);
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(matches!(ran, Ran::Done(_, "rebased")));
}

#[test]
fn a_failing_check_stops_the_push() {
    let mut world = World::behind("check-fails");
    world.started();
    let mut mocks = rebased();
    checked(&world, &mut mocks, false);
    pushes_nothing(&mut mocks);
    let ran = ended(&mut world, &mocks, "rebase");
    assert!(matches!(&ran, Ran::Skipped(why) if why == "the check failed (test -f c.txt)"));
    let last = Last::read(&world.ctx(NOW), KEY).unwrap().unwrap();
    assert_eq!(last.state, "skipped");
    assert_eq!(last.detail, "the tests broke");
}

#[test]
fn a_pr_on_a_rebased_base_replays_only_its_own_commits() {
    let mut world = World::behind("replays-own");
    world.keep_note(RebasedFrom::NOTE, "orders#166", "cccc166");
    let below = Picture {
        key: "orders#166".into(),
        ..picture("aaaa166")
    };
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_merge_base()
        .withf(|_, old, new| old == "cccc166" && new == "HEAD")
        .returning(|_, old, _| Ok(old.parse().unwrap()));
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let picture = world.pictured(KEY);
    let folder = world.worktree();
    let rebase = Rebase {
        rebases: mocks.rebases(&state_dir),
        repo: &repo,
        pr: &pr,
        folder: &folder,
        picture: &picture,
    };
    let target = rebase
        .target_in(
            &DirectCtx::on(&mut world.ctx(NOW)),
            None,
            Some(&below),
            None,
        )
        .unwrap()
        .unwrap();
    assert_eq!(target.since.as_deref(), Some("cccc166"));
    assert_eq!(target.base, "main");
}

fn plan_session_in(world: &mut World, state: &str) {
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let record = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Plan,
        key: prw_sessions::sessionkey::SessionKey::parse("ORD-5"),
        host: Some(sid.clone()),
        ..prw_sessions::record::Record::new(sid)
    };
    prw_sessions::record::Record::claim(&mut world.conn, &record, false).unwrap();
    plan_session_in_state(world, state);
}

fn plan_session_in_state(world: &World, state: &str) {
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?1",
                prw_store::store::params![state],
            )
        })
        .unwrap();
}

#[test]
fn a_skip_word_at_a_prompt_is_kept_and_told_once_after_the_prompt() {
    let mut world = with_ticket_session("skip-prompt", "waits_for_approval");
    let state_dir = world.state_dir.clone();
    let skip = crate::guards::Skip::new("lease", "pushed meanwhile".into());
    let shown = world.ctx(NOW).picture(KEY).unwrap();
    let mut sessions = prw_core::sessions::MockSessions::new();
    sessions.expect_send().times(1).returning(|_, _| Ok(()));

    Last::skipped_in(
        &DirectCtx::on(&mut world.ctx(NOW)),
        &state_dir,
        &sessions,
        &shown,
        &skip,
    )
    .unwrap();

    assert!(world.note("rebase-held", KEY).is_some());
    plan_session_in_state(&world, "idle");
    for _ in 0..2 {
        Last::resend(&mut world.ctx(NOW), &state_dir, &sessions);
    }
    assert_eq!(world.note("rebase-held", KEY), None);
}

fn skipped(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    let skip = crate::guards::Skip::new("lease", "pushed meanwhile".into());
    let shown = world.pictured(KEY);
    let mut ctx = world.ctx(NOW);
    Last::skipped_in(
        &DirectCtx::on(&mut ctx),
        &state_dir,
        &mocks.sessions,
        &shown,
        &skip,
    )
    .unwrap();
}

fn auto_fix(world: &World, on: bool) {
    prw_store::keep::Keep::on(&world.conn)
        .put_switch(KEY, prw_pr::autofix::SWITCH, on)
        .unwrap();
}

fn with_ticket_session(name: &str, state: &str) -> World {
    let world = with_ticket_session_and_no_switch(name, state);
    auto_fix(&world, true);
    world
}

fn with_ticket_session_and_no_switch(name: &str, state: &str) -> World {
    let mut world = World::new(name);
    let card = Picture {
        ticket: Some("ORD-5".parse().unwrap()),
        ..picture("0000111")
    };
    world.pr(KEY, Pr::BehindMain, card);
    plan_session_in(&mut world, state);
    world
}

fn holding_a_skip_word(name: &str) -> World {
    let mut world = with_ticket_session(name, "waits_for_approval");
    skipped(&mut world, &no_send());
    assert!(world.note("rebase-held", KEY).is_some());
    world
}

fn no_send() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();
    mocks
}

fn one_send() -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_send()
        .withf(|_, line| line.contains("PR Watch did not rebase orders#167: pushed meanwhile"))
        .times(1)
        .returning(|_, _| Ok(()));
    mocks
}

fn resent(world: &mut World, mocks: &Mocks) -> Vec<String> {
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    prw_core::log::captured(|| Last::resend(&mut ctx, &state_dir, &mocks.sessions)).1
}

#[test]
fn a_skip_that_repeats_at_the_same_head_and_base_is_told_once() {
    let mut world = with_ticket_session("skip-repeats", "idle");
    let mocks = one_send();

    skipped(&mut world, &mocks);
    let first = world.note("rebase-result", KEY);
    skipped(&mut world, &mocks);

    assert_eq!(world.note("rebase-result", KEY), first);
}

fn sessions_table(world: &World, from: &str, to: &str) {
    prw_store::testhelp::TestDb::rename_table(&world.state_dir.db(), from, to).unwrap();
}

fn told_once_when_idle(world: &mut World) {
    plan_session_in_state(world, "idle");
    let mocks = one_send();
    for _ in 0..2 {
        resent(world, &mocks);
    }
    assert_eq!(world.note("rebase-held", KEY), None);
}

#[test]
fn a_held_word_stays_while_the_session_cannot_be_read_and_is_told_after() {
    let mut world = holding_a_skip_word("held-session-unread");
    sessions_table(&world, "sessions", "sessions_gone");
    assert!(world.ctx(NOW).picture(KEY).is_ok());

    let lines = resent(&mut world, &no_send());

    assert!(world.note("rebase-held", KEY).is_some());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains(KEY) && lines[0].contains("no such table"));
    sessions_table(&world, "sessions_gone", "sessions");
    told_once_when_idle(&mut world);
}

#[test]
fn a_held_word_stays_while_the_pr_cannot_be_read() {
    let mut world = holding_a_skip_word("held-pr-unread");
    plan_session_in_state(&world, "idle");
    world.damage_picture(KEY);

    let lines = resent(&mut world, &no_send());

    assert!(world.note("rebase-held", KEY).is_some());
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains(KEY) && lines[0].contains("EOF"));
    assert!(lines[1].starts_with(&format!("{KEY}: its held rebase line stays")));
}

#[test]
fn a_skip_word_whose_session_cannot_be_read_is_kept_and_told_after() {
    let mut world = with_ticket_session("skip-session-unread", "idle");
    sessions_table(&world, "sessions", "sessions_gone");

    skipped(&mut world, &no_send());

    assert!(world.note("rebase-held", KEY).is_some());
    sessions_table(&world, "sessions_gone", "sessions");
    told_once_when_idle(&mut world);
}

#[test]
fn a_skip_word_the_sender_cannot_read_the_record_for_is_kept_and_told_once_after() {
    let mut world = with_ticket_session("skip-sender-unread", "idle");
    let db = world.state_dir.db();
    TestDb::set_schema(&db, SCHEMA + 1).unwrap();

    skipped(&mut world, &no_send());
    resent(&mut world, &no_send());

    assert!(world.note("rebase-held", KEY).is_some());
    TestDb::set_schema(&db, SCHEMA).unwrap();
    told_once_when_idle(&mut world);
}

#[test]
fn a_held_word_is_dropped_once_its_session_ended_or_is_gone() {
    for (name, change) in [
        ("held-ended", "UPDATE sessions SET state = 'ended'"),
        ("held-gone", "DELETE FROM sessions"),
    ] {
        let mut world = holding_a_skip_word(name);
        world.conn.write(|tx| tx.exec(change, [])).unwrap();
        resent(&mut world, &no_send());
        assert_eq!(world.note("rebase-held", KEY), None, "{name}");
    }
}

#[test]
fn a_held_word_is_dropped_once_its_pr_has_no_ticket_or_no_stored_facts() {
    for (name, change) in [
        (
            "held-no-ticket",
            "UPDATE pictures SET facts = json_remove(facts, '$.ticket')",
        ),
        ("held-no-facts", "DELETE FROM pictures"),
    ] {
        let mut world = holding_a_skip_word(name);
        plan_session_in_state(&world, "idle");
        world.conn.write(|tx| tx.exec(change, [])).unwrap();
        assert_eq!(world.pictured(KEY).ticket, None, "{name}");
        resent(&mut world, &no_send());
        assert_eq!(world.note("rebase-held", KEY), None, "{name}");
    }
}

#[test]
fn a_skip_word_is_not_sent_or_held_when_the_prs_auto_fix_was_never_set() {
    let mut world = with_ticket_session_and_no_switch("skip-no-switch", "idle");
    skipped(&mut world, &no_send());
    assert_eq!(world.note("rebase-held", KEY), None);
}

#[test]
fn a_skip_word_is_not_sent_or_held_when_settings_has_auto_fix_off() {
    let mut world = with_ticket_session("skip-settings-off", "idle");
    let config = json!({"me": "me", "notifications": false, "auto_fix": {"on": false},
        "repos": [{"repo": "acme/orders", "name": "orders"}]});
    std::fs::write(world.state_dir.config(), config.to_string()).unwrap();
    skipped(&mut world, &no_send());
    assert_eq!(world.note("rebase-held", KEY), None);
}

#[test]
fn a_skip_word_is_sent_once_when_auto_fix_is_on() {
    let mut world = with_ticket_session("skip-switch-on", "idle");
    skipped(&mut world, &one_send());
    assert_eq!(world.note("rebase-held", KEY), None);
}

#[test]
fn a_held_word_is_dropped_when_auto_fix_goes_off_and_stays_unsaid_when_it_is_on_again() {
    let mut world = holding_a_skip_word("held-switch-off");
    plan_session_in_state(&world, "idle");
    auto_fix(&world, false);
    resent(&mut world, &no_send());
    assert_eq!(world.note("rebase-held", KEY), None);
    auto_fix(&world, true);
    resent(&mut world, &no_send());
}

#[test]
fn a_skip_word_whose_auto_fix_switch_cannot_be_read_is_kept_and_told_after() {
    let mut world = with_ticket_session("skip-switch-unread", "idle");
    let damage = "UPDATE switches SET value = CAST('x' AS BLOB) WHERE name = 'auto_fix'";
    let damaged = world.conn.write(|tx| tx.exec(damage, [])).unwrap();
    assert_eq!(damaged, 1);

    skipped(&mut world, &no_send());
    let lines = resent(&mut world, &no_send());

    assert!(world.note("rebase-held", KEY).is_some());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("its Auto-fix switch was not read"));
    auto_fix(&world, true);
    told_once_when_idle(&mut world);
}

fn marker(world: &World) -> std::path::PathBuf {
    world
        .state_dir
        .checkouts()
        .join(".repos")
        .join(world.repo().name.as_str())
        .join(".git/prw-fetched/pushed")
}

fn cloned(world: &World) {
    let marker = marker(world);
    std::fs::create_dir_all(marker.parent().unwrap().parent().unwrap()).unwrap();
}

#[test]
fn a_rebase_that_lands_marks_the_clone_so_the_next_reads_fetch() {
    let mut world = World::behind("marks-the-clone");
    world.started();
    cloned(&world);
    let mut mocks = rebased();
    lands(&mut mocks);
    ended(&mut world, &mocks, "rebase");
    assert!(marker(&world).exists());
}

#[test]
fn a_lost_lease_leaves_the_clone_unmarked() {
    let mut world = World::behind("lost-no-mark");
    world.started();
    cloned(&world);
    let mut mocks = rebased();
    lost(&mut mocks);
    ended(&mut world, &mocks, "rebase");
    assert!(!marker(&world).exists());
}

#[test]
fn a_stopped_session_whose_stop_cannot_be_read_gets_no_line() {
    let mut world = with_ticket_session("stop-unread", "idle");
    prw_sessions::tell::Tell::of("fix-orders-167", KEY)
        .stop(&mut world.conn)
        .unwrap();

    TestDb::hide_note(&world.conn, "tellstopped", KEY).unwrap();
    skipped(&mut world, &no_send());
    let lines = resent(&mut world, &no_send());
    assert!(world.note("rebase-held", KEY).is_some());
    assert_eq!(lines.len(), 1, "{lines:?}");

    TestDb::show_note(&world.conn, "tellstopped", KEY).unwrap();
    resent(&mut world, &no_send());
    assert_eq!(world.note("rebase-held", KEY), None);
}
