use prw_action::action::Told;
use prw_core::git::Failed;
use prw_core::githost::{Why, Wrote};
use prw_core::table::Who;
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::checkouts::{REBASE_STOPPED, UNSAVED};
use prw_store::testhelp::TestDb;
use prw_types::prkey::PrKey;

use crate::settled::{Close, Outcome, Place};
use crate::world::{picture, Mocks, World, FIRST, KEY, NOW};

use super::*;

fn draft(name: &str) -> World {
    let base = picture();
    let card = Picture {
        flags: prw_pr::picture::PrFlags {
            draft: true,
            ..base.flags
        },
        ..base
    };
    World::holding(name, Pr::Draft, card)
}

fn pressed_ready(world: &mut World, mocks: &Mocks) -> Said {
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let fixes = mocks.fixes(&state_dir);
    Press::ready(&mut world.ctx(NOW), fixes, &repo, &pr, "orders #167")
}

#[test]
fn mark_ready_marks_the_pr_ready_once_and_clears_the_draft() {
    let mut world = draft("ready");
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_ready()
        .withf(|repo, number| {
            repo.repo.as_str() == "acme/orders" && *number == prw_types::PrNumber::new(167)
        })
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));

    let (done, line) = pressed_ready(&mut world, &mocks);

    assert!(done, "{line}");
    assert_eq!(line, "orders #167: marked ready on GitHub");
    assert!(!world.picture().flags.draft);
    assert_ne!(world.state(), Pr::Draft);
}

#[test]
fn a_refused_mark_ready_keeps_the_draft_and_says_why() {
    let mut world = draft("refused");
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_ready()
        .times(1)
        .returning(|_, _| Wrote::Refused(Why("you may not".into())));

    let (done, line) = pressed_ready(&mut world, &mocks);

    assert!(!done);
    assert_eq!(line, "orders #167: you may not");
    assert!(world.picture().flags.draft);
    assert_eq!(world.state(), Pr::Draft);
}

fn dirty(name: &str) -> World {
    let world = World::holding(name, Pr::Fixing, picture());
    let pr: PrKey = KEY.parse().unwrap();
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(world.state_dir.pr_worktree(&pr).join(".git")).unwrap();
    world
}

fn held_checkout() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks
}

fn pressed_row(world: &mut World, mocks: &Mocks, how: Tell) -> Said {
    let state_dir = world.state_dir.clone();
    let fixes = mocks.fixes(&state_dir);
    let mut ctx = world.ctx(NOW);
    let lane = prw_pr::lane::DirectCtx::on(&mut ctx);
    Press::told_row_in(&lane, fixes, KEY, "orders #167", how)
}

#[test]
fn the_keep_button_that_clashes_says_so_and_starts_no_session() {
    let mut world = dirty("clash");
    let mut mocks = held_checkout();
    let aside = prw_core::git::Aside::new("1111111".parse().unwrap());
    let returned = aside.clone();
    mocks
        .git
        .expect_set_aside()
        .returning(move |_, _| Ok(Some(returned.clone())));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    let expected = aside.clone();
    mocks
        .git
        .expect_bring_back()
        .withf(move |_, back, with_index| *back == expected && !with_index)
        .returning(|_, _, _| Err(Failed::Said("conflict".into())));
    mocks.git.expect_reset_hard().returning(|_| Ok(()));
    mocks.git.expect_remove_untracked().returning(|_| Ok(()));
    mocks
        .git
        .expect_bring_back()
        .withf(move |_, back, with_index| *back == aside && *with_index)
        .returning(|_, _, _| Ok(()));

    let (done, line) = pressed_row(&mut world, &mocks, Tell::Keep);

    assert!(!done);
    assert!(
        line.starts_with("orders #167: ") && line.contains("clash"),
        "{line}"
    );
    assert_eq!(world.sessions(), []);
}

#[test]
fn the_set_aside_button_leaves_a_clean_checkout_at_the_head() {
    let mut world = dirty("throw");
    let mut mocks = held_checkout();
    mocks.git.expect_set_aside().returning(|_, _| Ok(None));
    mocks.git.expect_force_detach().returning(|_, _| Ok(()));
    mocks.git.expect_remove_untracked().returning(|_| Ok(()));

    let (done, line) = pressed_row(&mut world, &mocks, Tell::Throw);

    assert!(done, "{line}");
    assert_eq!(
        line,
        "orders #167: leftover files set aside, its copy is at the PR's head"
    );
    assert_eq!(world.sessions(), []);
}

#[test]
fn set_aside_after_a_blocked_rebase_promises_only_a_look_at_the_next_check() {
    let mut world = dirty("throw-rebase");
    world.enter(Pr::YourCall, &format!("{REBASE_STOPPED}: {UNSAVED}"));
    let mut mocks = held_checkout();
    mocks.git.expect_set_aside().returning(|_, _| Ok(None));
    mocks.git.expect_force_detach().returning(|_, _| Ok(()));
    mocks.git.expect_remove_untracked().returning(|_| Ok(()));

    let (done, line) = pressed_row(&mut world, &mocks, Tell::Throw);

    assert!(done, "{line}");
    assert_eq!(world.state(), Pr::BehindMain);
    assert!(
        line.ends_with("; back in Behind main: PR Watch looks again at its next check"),
        "{line}"
    );
}

fn moved_onto_the_head() -> Mocks {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let moved = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&moved);
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_rebasing().returning(|_| false);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks.git.expect_head().returning(move |_| {
        Ok(if seen.load(Ordering::SeqCst) {
            "aaaa111"
        } else {
            "bbbb222"
        }
        .parse()
        .unwrap())
    });
    let aside = prw_core::git::Aside::new("2222222".parse().unwrap());
    let returned = aside.clone();
    mocks
        .git
        .expect_set_aside()
        .times(1)
        .returning(move |_, _| Ok(Some(returned.clone())));
    mocks
        .git
        .expect_detach()
        .withf(|_, head| head == "aaaa111")
        .times(1)
        .returning(move |_, _| {
            moved.store(true, Ordering::SeqCst);
            Ok(())
        });
    mocks
        .git
        .expect_bring_back()
        .withf(move |_, back, with_index| *back == aside && !with_index)
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
}

#[test]
fn the_keep_button_moves_the_changes_onto_the_head_and_starts_a_fix_session_there() {
    let mut world = dirty("keep-starts");
    world.found("f1");
    world.auto_fix();
    let mut mocks = moved_onto_the_head();
    mocks.git.expect_add_all().times(1).returning(|_| Ok(()));
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_list().returning(Vec::new);

    let (done, line) = pressed_row(&mut world, &mocks, Tell::Keep);

    assert!(done, "{line}");
    let sessions = world.sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].kind, prw_core::session::Kind::Fix);
}

#[test]
fn keep_says_the_changes_are_kept_when_the_findings_cannot_be_read() {
    let mut world = dirty("keep-unread");
    let db = world.state_dir.db();
    let mut mocks = moved_onto_the_head();
    mocks.git.expect_add_all().times(1).returning(move |_| {
        prw_store::testhelp::TestDb::rename_table(&db, "items", "items_gone").unwrap();
        Ok(())
    });
    mocks.sessions.expect_start().never();

    let said = pressed_row(&mut world, &mocks, Tell::Keep);

    assert_eq!(
        said,
        (
            false,
            "orders #167: changes kept, but no fix session started: PR Watch cannot read this PR's findings now; press again in a moment".into()
        )
    );
    assert_eq!(world.sessions(), []);
}

const UNREAD_PR: &str =
    "orders #167: PR Watch cannot read what it stored about this PR; the next check reads it again";

#[test]
fn a_press_on_a_pr_that_cannot_be_read_never_calls_it_someone_elses() {
    let mut world = held_for("press-unread", true);
    world.unread_picture(KEY);
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();

    let sent = Press::send(&mut world.ctx(NOW), &state_dir, &mocks.sessions, &pr, &[]);
    let told = pressed_row(&mut world, &mocks, Tell::Session(Ok(Told::Start)));

    assert_eq!(sent, (false, UNREAD_PR.into()));
    assert_eq!(told, (false, UNREAD_PR.into()));
}

fn started_on_what_was_already_there(name: &str) -> (World, Mocks) {
    let mut world = dirty(name);
    world.already_there("f1");
    world.enter(Pr::WaitsForApproval, "only old findings");
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_rebasing().returning(|_| false);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_staged().returning(|_| Ok(true));
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_list().returning(Vec::new);
    let start = Tell::Session(Ok(Told::Start));
    let (done, line) = pressed_row(&mut world, &mocks, start);
    assert!(done, "{line}");
    (world, mocks)
}

fn settled_fixed(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let folder = state_dir.pr_worktree(&pr).display().to_string();
    let close = Close {
        outcome: Outcome::Fixed,
        why: "",
        reply: None,
        message: None,
        place: Place::Folder(Some(&folder)),
        git: &mocks.git,
        words_missing: false,
    };
    close
        .settle(&mut world.ctx(NOW), &state_dir, &pr, "f1")
        .unwrap();
}

fn settled_and_staged(world: &mut World, mocks: &Mocks) {
    settled_fixed(world, mocks);
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    prw_push::PushParts {
        git: &mocks.git,
        host: &mocks.host,
        sessions: &mocks.sessions,
        programs: &mocks.programs,
        resolve_login: false,
    }
    .stage()
    .run(&mut world.ctx(NOW), &state_dir, &pr, None, None, false)
    .unwrap();
}

#[test]
fn a_fix_session_you_start_in_waits_for_github_takes_the_fix_job_and_stages() {
    let (mut world, mocks) = started_on_what_was_already_there("old-start");
    assert_eq!(world.state(), Pr::Fixing);

    settled_and_staged(&mut world, &mocks);

    assert_eq!(world.item_state("f1"), "staged");
    assert_eq!(world.state(), Pr::Staged);
}

#[test]
fn a_fix_session_left_in_waits_for_github_still_settles_and_stages() {
    let (mut world, mocks) = started_on_what_was_already_there("old-left");
    world.enter(Pr::WaitsForApproval, "as an older version left it");

    settled_and_staged(&mut world, &mocks);

    assert_eq!(world.item_state("f1"), "staged");
    assert_eq!(world.state(), Pr::Staged);
}

#[test]
fn an_idle_fix_session_keeps_its_job_until_its_fix_is_staged() {
    let (mut world, mut mocks) = started_on_what_was_already_there("old-idle");
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    settled_fixed(&mut world, &mocks);
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'idle'", []))
        .unwrap();
    let state_dir = world.state_dir.clone();

    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));

    assert_eq!(world.state(), Pr::Fixing);
}

fn in_state(world: &World, state: &str) {
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?1, event_at = ?2",
                prw_store::store::params![state, prw_types::clock::now()],
            )
        })
        .unwrap();
}

#[test]
fn a_send_at_a_prompt_is_kept_and_goes_once_at_the_check_after_the_prompt() {
    let mut world = World::holding("send-held", Pr::Fixing, picture());
    world.found("c1");
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let record = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Fix,
        pr: KEY.into(),
        host: Some(sid.clone()),
        ..prw_sessions::record::Record::new(sid)
    };
    prw_sessions::record::Record::claim(&mut world.conn, &record, false).unwrap();
    in_state(&world, "waits_for_approval");
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let mut held = Mocks::default();
    held.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    held.sessions.expect_send().never();

    let (done, line) = Press::send(&mut world.ctx(NOW), &state_dir, &held.sessions, &pr, &[]);

    assert!(!done && line.contains("waits for your approval"), "{line}");
    assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
    in_state(&world, "idle");
    let mut after = Mocks::default();
    after
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    after
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    for _ in 0..2 {
        crate::act::Act::each(&mut world.ctx(NOW), after.fixes(&state_dir));
        in_state(&world, "idle");
    }
    assert_eq!(world.note("send-held", KEY), None);
}

#[test]
fn a_held_send_stays_kept_while_a_job_of_its_pr_runs() {
    let mut world = World::holding("send-held-job", Pr::Fixing, picture());
    world.found("c1");
    prw_store::keep::Keep::on(&world.conn)
        .note_put("send-held", KEY, "c1")
        .unwrap();
    let jobs = prw_store::prjob::MockJobSpawning::runs(KEY);
    world.reg.run_jobs_on(std::sync::Arc::new(jobs));
    let state_dir = world.state_dir.clone();
    let sessions = Mocks::default();

    Press::resend(&mut world.ctx(NOW), &state_dir, &sessions.sessions).unwrap();

    assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
}

fn held_for(name: &str, with_session: bool) -> World {
    let mut world = World::holding(name, Pr::Fixing, picture());
    world.found("c1");
    if with_session {
        let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
        let record = prw_sessions::record::Record {
            kind: prw_core::session::Kind::Fix,
            pr: KEY.into(),
            host: Some(sid.clone()),
            ..prw_sessions::record::Record::new(sid)
        };
        prw_sessions::record::Record::claim(&mut world.conn, &record, false).unwrap();
        in_state(&world, "idle");
    }
    prw_store::keep::Keep::on(&world.conn)
        .note_put("send-held", KEY, "c1")
        .unwrap();
    world
}

fn sending(
    send: impl Fn() -> Result<(), prw_core::session::ClientError> + Send + 'static,
) -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    mocks.sessions.expect_send().returning(move |_, _| send());
    mocks
}

fn resent(world: &mut World, mocks: &Mocks) -> Vec<String> {
    let state_dir = world.state_dir.clone();
    let (done, lines) =
        prw_core::log::captured(|| Press::resend(&mut world.ctx(NOW), &state_dir, &mocks.sessions));
    done.unwrap();
    lines
}

#[test]
fn a_held_send_kept_after_a_failed_try_goes_once_at_the_next_check() {
    let mut world = held_for("send-held-again", true);
    let lines = resent(
        &mut world,
        &sending(|| Err(prw_core::session::ClientError::NotRunning("gone".into()))),
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
    let typed = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let count = std::sync::Arc::clone(&typed);
    let working = sending(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    });

    resent(&mut world, &working);
    resent(&mut world, &working);

    assert_eq!(typed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(world.note("send-held", KEY), None);
}

#[test]
fn a_held_send_whose_items_are_all_settled_is_dropped_and_logged() {
    let mut world = held_for("send-held-settled", true);
    PrItem::of(KEY, "c1")
        .advance(&mut world.ctx(NOW), ItemEvent::MarkDone, Who::You, "")
        .unwrap();
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    let lines = resent(&mut world, &mocks);

    assert_eq!(world.note("send-held", KEY), None);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(resent(&mut world, &mocks), Vec::<String>::new());
}

#[test]
fn a_held_send_of_a_closed_pr_is_dropped() {
    let mut world = held_for("send-held-closed", true);
    let mut ctx = world.ctx(NOW);
    let pulled = prw_pr::request::PullRequest::load(&ctx, KEY).unwrap();
    pulled
        .enter(&mut ctx, Pr::Closed, Who::Check, "closed on GitHub")
        .unwrap();
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    let lines = resent(&mut world, &mocks);

    assert_eq!(world.note("send-held", KEY), None);
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn a_held_send_with_no_session_on_the_pr_stays_kept() {
    let mut world = held_for("send-held-nobody", false);
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    let lines = resent(&mut world, &mocks);

    assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn a_held_send_whose_picture_cannot_be_read_stays_kept() {
    let mut world = held_for("send-held-unread", true);
    prw_store::keep::Keep::on(&world.conn)
        .put_picture(prw_pr::engine::PR, KEY, NOW + 1, "not a picture")
        .unwrap();
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    let lines = resent(&mut world, &mocks);

    assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines[1],
        format!("send to my session: kept for the next check: {UNREAD_PR}")
    );
}

#[test]
fn a_held_send_stays_kept_while_telling_is_stopped() {
    let mut world = held_for("send-held-stopped", true);
    tell::Tell::of("fix-orders-167", KEY)
        .stop(&mut world.conn)
        .unwrap();
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    let lines = resent(&mut world, &mocks);

    assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn a_held_send_stays_kept_while_its_session_or_the_stop_cannot_be_read() {
    for case in ["session", "stop"] {
        let mut world = held_for(&format!("send-held-unread-{case}"), true);
        tell::Tell::of("fix-orders-167", KEY)
            .stop(&mut world.conn)
            .unwrap();
        if case == "session" {
            world.session_kind("fix-orders-167", "unread");
        } else {
            TestDb::hide_note(&world.conn, "tellstopped", KEY).unwrap();
        }
        let mut mocks = Mocks::default();
        mocks.sessions.expect_send().never();

        let lines = resent(&mut world, &mocks);

        assert_eq!(world.note("send-held", KEY).as_deref(), Some("c1"));
        assert_eq!(lines.len(), 1, "{case}: {lines:?}");
        assert!(
            lines[0].contains("its session could not be read: "),
            "{case}: {lines:?}"
        );
    }
}

#[test]
fn a_press_on_a_session_that_cannot_be_read_says_so_and_changes_nothing() {
    let mut world = held_for("tell-unread", true);
    world.session_kind("fix-orders-167", "unread");

    let (done, line) = pressed_row(
        &mut world,
        &Mocks::default(),
        Tell::Session(Ok(Told::Stop {
            session: "fix-orders-167",
            name: "",
        })),
    );

    assert!(!done);
    assert!(
        line.starts_with("orders #167: its session could not be read: "),
        "{line}"
    );
    assert_eq!(world.note("tellstopped", KEY), None);
}

#[test]
fn a_merged_pr_whose_picture_cannot_be_read_does_not_stop_the_held_send_of_another() {
    let mut world = held_for("send-held-merged", true);
    world.pr_at(FIRST, Pr::InReview, picture());
    let mut ctx = world.ctx(NOW);
    let other = prw_pr::request::PullRequest::load(&ctx, FIRST).unwrap();
    other
        .enter(&mut ctx, Pr::Merged, Who::Check, "merged on GitHub")
        .unwrap();
    world.unread_picture(FIRST);
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    let state_dir = world.state_dir.clone();

    let lines = prw_core::log::captured(|| {
        crate::act::Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));
    })
    .1;

    assert_eq!(world.note("send-held", KEY), None);
    let named = format!("{FIRST}: ");
    let named = lines.iter().filter(|line| line.starts_with(&named));
    assert_eq!(named.count(), 1, "{lines:?}");
}

fn checked_beside(state_dir: &StateDir, typed: &std::sync::Arc<std::sync::atomic::AtomicU32>) {
    let count = std::sync::Arc::clone(typed);
    let mocks = sending(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    });
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::register(&mut reg);
    let mut ctx = Ctx::at(&mut conn, &reg, state_dir, NOW);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    Press::resend(&mut ctx, state_dir, &mocks.sessions).unwrap();
}

#[test]
fn two_checks_at_the_same_moment_type_a_held_send_once() {
    let mut world = held_for("send-held-twice", true);
    let typed = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (count, beside) = (std::sync::Arc::clone(&typed), world.state_dir.clone());
    let first = sending(move || {
        checked_beside(&beside, &count);
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    });

    resent(&mut world, &first);

    assert_eq!(typed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(world.note("send-held", KEY), None);
}

fn pushes_by_itself(world: &mut World, on: bool) -> Said {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    Press::push_switch(&mut world.ctx(NOW), &state_dir, &pr, on)
}

fn kept_push_switch(world: &World) -> Option<bool> {
    prw_store::keep::Keep::on(&world.conn)
        .switch(KEY, PUSH_SWITCH)
        .unwrap()
}

#[test]
fn the_auto_push_switch_says_a_failed_read() {
    let mut world = World::holding("push-switch-unread", Pr::InReview, picture());
    world.auto_fix();
    world.unread_auto_fix();

    let (done, line) = pushes_by_itself(&mut world, true);

    assert!(!done, "{line}");
    assert!(line.contains("could not be read"), "{line}");
    assert!(!line.contains("is off"), "{line}");
    assert_eq!(kept_push_switch(&world), None);
}

#[test]
fn the_auto_push_switch_turns_on_while_auto_fix_is_on() {
    let mut world = World::holding("push-switch-on", Pr::InReview, picture());
    world.auto_fix();

    let (done, line) = pushes_by_itself(&mut world, true);

    assert!(done, "{line}");
    assert_eq!(kept_push_switch(&world), Some(true));
}

#[test]
fn the_auto_push_switch_is_refused_while_auto_fix_is_off() {
    let mut world = World::holding("push-switch-off", Pr::InReview, picture());

    let (done, line) = pushes_by_itself(&mut world, true);

    assert!(!done, "{line}");
    assert!(line.contains("its Auto-fix is off"), "{line}");
    assert_eq!(kept_push_switch(&world), None);
}

#[test]
fn login_resolution_follows_account_presence() {
    for (name, host_name, resolve_login) in [
        ("fix-no-acc", "fix-no-acc.example.test", false),
        ("fix-with-acc", "fix-with-acc.example.test", true),
    ] {
        let mut world = World::holding(name, Pr::InReview, crate::world::commented());
        let cfg = serde_json::json!({
            "notifications": false,
            "repos": [{
                "repo": "acme/orders",
                "name": "orders",
                "host": host_name
            }]
        });
        std::fs::write(world.state_dir.config(), cfg.to_string()).unwrap();
        prw_store::keep::Replies::on(&world.conn)
            .put(&world.reg, KEY, "t-1", "Fixed.", NOW)
            .unwrap();
        let mut mocks = Mocks::default();
        mocks
            .host
            .expect_thread_talk()
            .returning(|_, _| Ok(Some(prw_core::githost::ThreadTalk::default())));
        mocks
            .host
            .expect_reply()
            .times(1)
            .returning(|_, _, _, _| Wrote::Done(String::new()));
        if resolve_login {
            mocks
                .host
                .expect_login()
                .withf(move |h| h == host_name)
                .times(1)
                .returning(|_| Ok("me".parse().unwrap()));
        } else {
            mocks.host.expect_login().never();
        }
        let state_dir = world.state_dir.clone();
        let mut fixes = mocks.fixes(&state_dir);
        fixes.resolve_login = resolve_login;
        let pr: PrKey = KEY.parse().unwrap();
        let post = fixes.post();
        let watched = Press::post_open(&world.ctx(NOW), &state_dir, &pr).unwrap();
        let repo = post.resolved(&watched);
        let posting = Press::post_claim(&mut world.ctx(NOW), &state_dir, repo, &pr, "t-1").unwrap();
        let delivered = post.deliver(&posting.claimed, &posting.reply);
        let (ok, line) = Press::post_settle(&mut world.ctx(NOW), &pr, "t-1", &posting, delivered);
        assert!(ok, "{line}");
    }
}

#[test]
fn send_on_one_finding_keeps_earlier_told_findings_and_next_check_sends_nothing() {
    let mut world = World::holding("send-keeps-earlier", Pr::Fixing, picture());
    world.auto_fix();
    world.found("f1");
    world.found("f2");
    let id: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = Record {
        kind: prw_core::session::Kind::Fix,
        host: Some(id.clone()),
        pr: KEY.into(),
        state: "idle".into(),
        ..Record::new(id.clone())
    };
    Record::claim(&mut world.conn, &session, false).unwrap();
    let t1 = NOW;
    let t2 = NOW + 15 * 60;
    tell::Tell::of(id.as_str(), KEY)
        .heard(&mut world.conn, "f1", t1)
        .unwrap();

    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let mut mocks = Mocks::default();
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log_press = std::sync::Arc::clone(&sent);
    mocks.sessions.expect_send().returning(move |_, text| {
        log_press.lock().unwrap().push(text.to_string());
        Ok(())
    });

    let (done, line) = Press::send(
        &mut world.ctx(t2),
        &state_dir,
        &mocks.sessions,
        &pr,
        &["f2"],
    );
    assert!(done, "{line}");

    let heard = tell::Tell::of(id.as_str(), KEY)
        .read_heard(&world.conn)
        .unwrap();
    assert_eq!(heard.at("f1"), Some(t1));
    assert_eq!(heard.at("f2"), Some(t2));

    let pic = world.picture();
    let open = Open::read(&world.ctx(t2), KEY, &pic).unwrap();
    let text = open.work(&world.ctx(t2), KEY, &pic, None);
    let again = Sender::new(&state_dir, &mocks.sessions)
        .once(&mut world.conn, t2, &session, KEY, &open.heard(), &text)
        .unwrap();

    assert!(
        !again,
        "next check sent again; messages: {:?}",
        sent.lock().unwrap()
    );
    assert_eq!(sent.lock().unwrap().len(), 1);
}
