use std::sync::Arc;

use prw_core::git::{Failed, Files};
use prw_core::session::ClientError;
use prw_core::table::Who;
use prw_pr::pr::Pr;
use prw_sessions::testhelp::TestSessions;
use prw_store::checkouts::{FIX_STOPPED, UNSAVED};
use prw_store::prjob::MockJobSpawning;
use prw_store::testhelp::TestDb;

use crate::world::{commented, picture, Mocks, World, FIRST, KEY, NOW};

use super::*;

const MINUTE: i64 = 60;

fn checked(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));
}

#[test]
fn a_check_hands_a_fix_session_to_its_job_and_leaves_a_pr_whose_job_runs() {
    for (name, jobs) in [
        ("handed", MockJobSpawning::starts_once(KEY, PrWork::Fix)),
        ("runs", MockJobSpawning::runs(KEY)),
    ] {
        let mut world = World::holding(name, Pr::Fixing, commented());
        world.found("f1");
        world.auto_fix();
        world.reg.run_jobs_on(Arc::new(jobs));

        checked(&mut world, &Mocks::default());

        assert_eq!(world.state(), Pr::Fixing, "{name}");
        assert_eq!(world.sessions(), [], "{name}");
        let job = world.job();
        assert_eq!(world.note("fixfails", &job), None, "{name}");
    }
}

fn log_of_a_check(world: &mut World, mocks: &Mocks) -> Vec<String> {
    log_of_a_check_at(world, mocks, NOW)
}

fn log_of_a_check_at(world: &mut World, mocks: &Mocks, now: i64) -> Vec<String> {
    let state_dir = world.state_dir.clone();
    log::captured(|| Act::each(&mut world.ctx(now), mocks.fixes(&state_dir))).1
}

fn read_again_at_its_limit(world: &mut World, mocks: &Mocks, now: i64) {
    let state_dir = world.state_dir.clone();
    let mut found = vec![world.picture()];
    let reread = prw_rebase::Reread {
        parts: mocks.rebases(&state_dir),
    };
    reread.run(&mut world.ctx(now).round(&[], &[], &mut found));
}

fn to_fix_beside_another(name: &str, other: Pr) -> World {
    let mut world = World::holding(name, Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    world.pr_at(FIRST, other, picture());
    world
}

fn starts_its_fix_and_names(world: &mut World, mocks: &Mocks, unread: &str, case: &str) {
    let jobs = MockJobSpawning::starts_once(KEY, PrWork::Fix);
    world.reg.run_jobs_on(Arc::new(jobs));

    let log = log_of_a_check(world, mocks);

    let named = format!("{unread}: ");
    assert!(
        log.iter().any(|line| line.starts_with(&named)),
        "{case}: {log:?}"
    );
}

#[test]
fn a_pr_whose_picture_cannot_be_read_does_not_stop_the_fix_of_the_next() {
    for (case, other) in [("in-review", Pr::InReview), ("in-fixing", Pr::Fixing)] {
        let mut world = to_fix_beside_another(&format!("unread-picture-{case}"), other);
        world.unread_picture(FIRST);

        starts_its_fix_and_names(&mut world, &Mocks::default(), FIRST, case);
    }
}

fn lose_the_state_of(state_dir: &StateDir, key: &str) {
    prw_store::store::open(&state_dir.db())
        .unwrap()
        .write(|tx| {
            tx.exec(
                "UPDATE states SET state = 'no-such-state' WHERE tbl = 'pr' AND key = ?1",
                [key],
            )
        })
        .unwrap();
}

#[test]
fn a_pr_whose_row_cannot_be_read_does_not_stop_the_fix_of_the_next() {
    let unread = "orders#101";
    let mut world = to_fix_beside_another("unread-row", Pr::Fixing);
    let stopped = format!("{FIX_STOPPED} 3 times: {UNSAVED} in the folder");
    world.enter_at(FIRST, Pr::YourCall, &stopped);
    world.pr_at(unread, Pr::Fixing, picture());
    let folder = world.state_dir.pr_worktree(&FIRST.parse().unwrap());
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    let state_dir = world.state_dir.clone();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(move |_| {
        lose_the_state_of(&state_dir, unread);
        false
    });
    mocks
        .git
        .expect_head()
        .returning(|_| Err(Failed::Said("broken".into())));

    starts_its_fix_and_names(&mut world, &mocks, unread, "after the list");
}

#[test]
fn a_failed_list_of_sessions_starts_no_fix_session() {
    let mut world = to_fix_beside_another("unread-sessions", Pr::InReview);
    let id: prw_types::SessionId = "fix-1".parse().unwrap();
    let session = Record {
        kind: Kind::Fix,
        pr: FIRST.into(),
        ..Record::new(id)
    };
    Record::claim(&mut world.conn, &session, false).unwrap();
    world.session_kind("fix-1", "unread");
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));

    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));

    let log = log_of_a_check(&mut world, &mocks);

    assert_eq!(world.state(), Pr::Fixing);
    let named = log.iter().filter(|line| line.starts_with("fix: "));
    assert_eq!(named.count(), 1, "{log:?}");
}

#[test]
fn a_job_of_a_pr_moved_out_of_fixing_meanwhile_starts_no_session() {
    let mut world = World::holding("moved", Pr::Staged, commented());
    world.auto_fix();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();

    Act::one(&mut world.ctx(NOW), mocks.fixes(&state_dir), KEY).unwrap();

    assert_eq!(world.state(), Pr::Staged);
    assert_eq!(world.sessions(), []);
}

#[test]
fn the_third_failed_fix_start_puts_the_pr_in_your_call_with_the_reason() {
    let mut world = World::holding("third", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_clone_repo()
        .times(3)
        .returning(|_, _| Err(Failed::Said("could not clone".into())));

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::Fixing, "two failures retry");
    assert_eq!(world.note("fixfails", &job).as_deref(), Some("2"));

    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::YourCall);
    let why = world.why();
    assert!(
        why.starts_with("The fix session did not start 3 times: orders: could not clone"),
        "{why}"
    );
    assert_eq!(world.note("fixfails", &job), None);
}

#[test]
fn a_failed_move_to_your_call_keeps_the_count_so_the_next_failed_start_moves_the_pr() {
    let mut world = World::holding("failed-move", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_clone_repo()
        .times(4)
        .returning(|_, _| Err(Failed::Said("could not clone".into())));
    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    TestDb::refuse_updates(&world.state_dir.db(), "states", "locked").unwrap();
    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::Fixing);
    assert_eq!(world.note("fixfails", &job).as_deref(), Some("2"));

    TestDb::accept_updates(&world.state_dir.db(), "states").unwrap();
    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::YourCall);
    let why = world.why();
    assert!(
        why.starts_with("The fix session did not start 3 times"),
        "{why}"
    );
    assert_eq!(world.note("fixfails", &job), None);
}

fn with_a_copy(world: &World, changed: impl Fn() -> Vec<String> + Send + 'static) -> Mocks {
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000123".parse().unwrap()));
    mocks
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(move |_, _| Ok(changed()));
    mocks
}

fn starts_one_session(mocks: &mut Mocks) {
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_list().returning(Vec::new);
}

fn open_errors(world: &World) -> usize {
    let errors = prw_errors::Record::list(&world.conn, true).unwrap();
    errors.iter().filter(|one| !one.resolved()).count()
}

fn fault_on_the_card(world: &World) -> Option<String> {
    let cards = prw_cards::Card::all_in(&world.conn, &world.reg, &world.state_dir).unwrap();
    let card = cards.into_iter().find(|card| card.key == KEY);
    card.unwrap().fix_fault
}

fn cut_the_instructions_list(world: &World) -> std::path::PathBuf {
    let list = world.state_dir.join("instructions/list.json");
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    std::fs::write(&list, "{").unwrap();
    list
}

#[test]
fn an_instructions_list_that_cannot_be_read_keeps_the_pr_in_fixing_until_it_is_mended() {
    let mut world = World::holding("cut-list", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    let list = cut_the_instructions_list(&world);
    let mut mocks = with_a_copy(&world, Vec::new);
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks
        .sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    starts_one_session(&mut mocks);

    for minutes in [0, 35, 71, 180] {
        let now = NOW + minutes * MINUTE;
        let log = log_of_a_check_at(&mut world, &mocks, now);
        read_again_at_its_limit(&mut world, &mocks, now);
        let line = format!(
            "{KEY}: the fix session did not start: Could not start: your instructions list cannot be read: "
        );
        assert!(
            log.iter().any(|one| one.contains(&line)),
            "minute {minutes}: {log:?}"
        );
        assert_eq!(world.state(), Pr::Fixing, "minute {minutes}");
        assert_eq!(world.note("fixfails", &job), None, "minute {minutes}");
        let shown = fault_on_the_card(&world).unwrap_or_default();
        assert!(
            shown.starts_with("the fix session did not start: Could not start: your instructions"),
            "minute {minutes}: {shown}"
        );
    }
    assert_eq!(open_errors(&world), 1);

    std::fs::write(&list, r#"{"items": []}"#).unwrap();
    let mended = NOW + 182 * MINUTE;
    let log = log_of_a_check_at(&mut world, &mocks, mended);
    read_again_at_its_limit(&mut world, &mocks, mended);

    let started = format!("{KEY}: the fix session ");
    assert!(
        log.iter()
            .any(|one| one.contains(&started) && one.ends_with(" started")),
        "{log:?}"
    );
    assert_eq!(
        world.state(),
        Pr::Fixing,
        "the new session has time to work"
    );
    assert_eq!(open_errors(&world), 0);
    assert_eq!(fault_on_the_card(&world), None);
}

#[test]
fn a_start_that_fails_for_the_pr_s_own_reason_does_not_move_its_limit() {
    let mut world = World::holding("own-reason", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let mocks = with_a_copy(&world, || vec!["b.txt".into()]);

    let late = NOW + 71 * MINUTE;
    log_of_a_check_at(&mut world, &mocks, late);
    assert_eq!(world.state(), Pr::Fixing, "one failure retries");
    read_again_at_its_limit(&mut world, &mocks, late);

    assert_eq!(world.state(), Pr::YourCall);
    let why = world.why();
    assert!(why.contains("no fix session lives (none started)"), "{why}");
}

#[test]
fn the_third_failed_fix_start_s_your_call_says_what_the_read_found() {
    let mut world = World::holding("third-read", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let mocks = with_a_copy(&world, || vec!["b.txt".into()]);

    for _ in 0..3 {
        checked(&mut world, &mocks);
    }

    assert_eq!(world.state(), Pr::YourCall);
    let why = world.why();
    assert!(
        why.starts_with("The fix session did not start 3 times")
            && why.contains("; the read found: ")
            && why.contains("1 unsaved file")
            && why.contains("its folder is at"),
        "{why}"
    );
}

#[test]
fn a_start_that_works_in_between_clears_the_count() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let mut world = World::holding("clears-count", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    let cleaned = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&cleaned);
    let mut mocks = with_a_copy(&world, move || {
        if seen.load(Ordering::SeqCst) {
            Vec::new()
        } else {
            vec!["b.txt".into()]
        }
    });
    mocks.git.expect_detach().times(1).returning(|_, _| Ok(()));
    starts_one_session(&mut mocks);

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(world.note("fixfails", &job).as_deref(), Some("2"));

    cleaned.store(true, Ordering::SeqCst);
    checked(&mut world, &mocks);

    assert_eq!(world.sessions().len(), 1);
    assert_eq!(world.note("fixfails", &job), None);
    assert_eq!(world.state(), Pr::Fixing, "why: {}", world.why());
}

#[test]
fn a_last_fix_session_that_cannot_be_read_starts_no_session_past_the_limit() {
    let mut world = World::holding("last-fix-unread", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    keep::Keep::on(&world.conn)
        .note_put(STARTED, &job, "1")
        .unwrap();
    let last = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        state: "working".into(),
        ..Record::new("ORD-5-orders-167-fix".parse().unwrap())
    };
    Record::claim(&mut world.conn, &last, false).unwrap();
    let set = |world: &World, change: &'static str| {
        world.conn.write(|tx| tx.exec(change, [KEY])).unwrap();
    };
    set(
        &world,
        "UPDATE sessions SET state = 'ended', restarted = 'unread' WHERE pr = ?1",
    );
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_clone_repo()
        .returning(|_, _| Err(Failed::Said("a start was tried".into())));
    let state_dir = world.state_dir.clone();

    let turned = Act::one(&mut world.ctx(NOW), mocks.fixes(&state_dir), KEY);

    assert!(turned.is_err());
    assert_eq!(world.note("fixfails", &job), None, "no start was tried");
    assert_eq!(world.state(), Pr::Fixing);

    set(&world, "UPDATE sessions SET restarted = 1 WHERE pr = ?1");
    Act::one(&mut world.ctx(NOW), mocks.fixes(&state_dir), KEY).unwrap();
    assert_eq!(world.state(), Pr::YourCall);
    let why = world.why();
    assert!(
        why.starts_with("2 fix sessions ended with work waiting"),
        "{why}"
    );
}

#[test]
fn auto_fix_starts_no_session_for_findings_already_there() {
    let mut world = World::holding("old-only", Pr::Fixing, crate::world::picture());
    world.already_there("f1");
    world.auto_fix();

    checked(&mut world, &Mocks::default());

    assert_eq!(world.sessions(), []);
    assert_ne!(world.state(), Pr::Fixing);
}

#[test]
fn a_claimed_pr_never_hands_over_a_fix_job() {
    let mut world = World::holding("claimed-no-handover", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    prw_store::keep::Keep::on(&world.conn)
        .note_put(prw_pr::autofix::CLAIMED, KEY, "a terminal")
        .unwrap();
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));

    checked(&mut world, &Mocks::default());
}

#[test]
fn a_fix_job_starts_no_session_while_the_sessions_cannot_be_read() {
    let picture = Picture {
        ticket: "ORD-5".parse().ok(),
        ..commented()
    };
    let mut world = World::holding("holder-unread", Pr::Fixing, picture);
    world.found("f1");
    world.auto_fix();
    let job = world.job();
    TestSessions::yours(&world.folder, "ORD-5 by hand").unwrap();
    let damaged = "fix-shop-9".parse().unwrap();
    TestSessions::damaged_running(&mut world.conn, &damaged).unwrap();
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_clone_repo()
        .returning(|_, _| Err(Failed::Said("a start was tried".into())));
    let state_dir = world.state_dir.clone();

    let turned = Act::one(&mut world.ctx(NOW), mocks.fixes(&state_dir), KEY);

    assert_eq!(world.note("fixfails", &job), None, "a start was tried");
    let why = turned.unwrap_err().line;
    assert!(
        why.starts_with("PR Watch cannot read its sessions right now: "),
        "{why}"
    );
    assert_eq!(world.state(), Pr::Fixing);

    Record::remove(&mut world.conn, &damaged).unwrap();
    let ((), said) =
        log::captured(|| Act::one(&mut world.ctx(NOW), mocks.fixes(&state_dir), KEY).unwrap());
    assert_eq!(world.note("fixfails", &job), None, "a start was tried");
    assert!(
        said.iter().any(|line| line.contains("ORD-5 by hand")),
        "{said:?}"
    );
}

#[test]
fn a_damaged_session_that_ended_stops_no_fix_session() {
    let mut world = World::holding("ended-unread", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    TestSessions::damaged_ended(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let jobs = MockJobSpawning::starts_once(KEY, PrWork::Fix);
    world.reg.run_jobs_on(Arc::new(jobs));

    checked(&mut world, &Mocks::default());

    assert_eq!(world.state(), Pr::Fixing);
}

fn fix_session_on(world: &mut World, id: &str, key: &str) {
    let sid: prw_types::SessionId = id.parse().unwrap();
    let session = Record {
        kind: Kind::Fix,
        pr: key.into(),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &session, false).unwrap();
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'idle' WHERE id = ?1", [id]))
        .unwrap();
}

fn tells_only(id: &'static str) -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
        .sessions
        .expect_send()
        .withf(move |host, _| host.as_str() == id)
        .times(1)
        .returning(|_, _| Ok(()));
    mocks
}

#[test]
fn a_merged_pr_whose_session_cannot_be_read_is_named_and_the_next_is_told() {
    let mut world = World::holding("merged-unread", Pr::InReview, commented());
    world.pr_at(FIRST, Pr::InReview, commented());
    for key in [FIRST, KEY] {
        let mut ctx = world.ctx(NOW);
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged on GitHub")
            .unwrap();
    }
    fix_session_on(&mut world, "fix-1", FIRST);
    fix_session_on(&mut world, "fix-2", KEY);
    world.session_kind("fix-1", "unread");
    let (state_dir, mocks) = (world.state_dir.clone(), tells_only("fix-2"));

    let (done, lines) =
        log::captured(|| Act::merged(&mut world.ctx(NOW), &state_dir, &mocks.sessions));

    done.unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with(&format!("{FIRST}: ")), "{lines:?}");
}

#[test]
fn a_session_whose_stop_cannot_be_read_is_told_nothing_in_one_line() {
    let mut world = to_fix_beside_another("telling-stop-unread", Pr::InReview);
    fix_session_on(&mut world, "fix-2", KEY);
    Tell::of("fix-2", KEY).stop(&mut world.conn).unwrap();
    prw_store::testhelp::TestDb::hide_note(&world.conn, "tellstopped", KEY).unwrap();
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    let (state_dir, ctx) = (world.state_dir.clone(), &mut world.ctx(NOW));

    let (done, log) = log::captured(|| Act::one(ctx, mocks.fixes(&state_dir), KEY));

    done.unwrap();

    let named = log.iter().filter(|line| line.contains("fix-2"));
    assert_eq!(named.count(), 1, "{log:?}");
}

#[test]
fn pr_gate_hold_pauses_late_clock_auto_resumes_and_handles_overrides() {
    use prw_core::plan::Plan;
    use prw_pr::engine::PrGate;
    use prw_pr::late::Late;

    let mut world = World::holding("fix-gate-hold", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let reopen = NOW + 3600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(NOW));
    let pr_key: prw_types::prkey::PrKey = KEY.parse().unwrap();
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "notifications": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_fix": {"on": true},
            "auto_push": {"on": true},
            "post_every_reply": {"on": true},
            "sessions": {"cli": "claude", "usage_fallback": false},
            "usage": {"read": true, "stop_window": 90}
        })
        .to_string(),
    )
    .unwrap();
    let skill = world.state_dir.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-fix\n---\n").unwrap();

    let make_mocks = |world: &World| {
        let mut mocks = with_a_copy(world, Vec::new);
        mocks.git.expect_detach().returning(|_, _| Ok(()));
        mocks
            .sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        mocks.sessions.expect_list().returning(Vec::new);
        mocks.notifier.expect_send().returning(|_, _| ());
        mocks
    };

    let closed_plan = move || {
        Ok(Plan {
            week: 95.0,
            week_reset: prw_types::clock::stamp(reopen),
            window: Some(95.0),
            window_reset: Some(prw_types::clock::stamp(reopen)),
            kind: None,
        })
    };

    let mut closed = make_mocks(&world);
    closed.claude.expect_plan().returning(closed_plan);
    let log = log_of_a_check_at(&mut world, &closed, NOW);
    assert_eq!(world.state(), Pr::WaitingForGate, "{log:?}");
    let gate = PrGate::read(&world.conn, KEY)
        .unwrap()
        .expect("pr-gate kept");
    assert_eq!(gate.resume_to, "fixing");
    assert_eq!(gate.limit, "5 h stop");
    assert_eq!(gate.until, reopen);

    let def = *world
        .reg
        .table(prw_pr::engine::PR)
        .unwrap()
        .state("waiting_for_gate")
        .unwrap();
    let late = Late::of(&world.conn, true)
        .state(
            prw_pr::engine::PR,
            KEY,
            NOW,
            def,
            &prw_core::config::Settings::of(&world.state_dir),
            NOW + 86_400,
        )
        .unwrap();
    assert!(late.is_none(), "stuck clock pauses in WaitingForGate");

    let later = NOW + 600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(later));
    let mut open = make_mocks(&world);
    open.claude.expect_plan().returning(move || {
        Ok(Plan {
            week: 10.0,
            week_reset: prw_types::clock::stamp(reopen),
            window: Some(10.0),
            window_reset: Some(prw_types::clock::stamp(reopen)),
            kind: None,
        })
    });
    open.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(later), open.fixes(&state_dir));
    assert_eq!(world.state(), Pr::Fixing);
    assert_eq!(PrGate::read(&world.conn, KEY).unwrap(), None);

    let after = later + 600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(after));
    {
        let mut ctx = world.ctx(after);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::Fixing, "5 h stop", reopen)
            .unwrap();
    }
    assert_eq!(world.state(), Pr::WaitingForGate);
    let mut manual = make_mocks(&world);
    manual.claude.expect_plan().returning(closed_plan);
    manual
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mut ctx = world.ctx(after);
    let (ok, said) = crate::press::Press::tell_row_in(
        &prw_pr::lane::DirectCtx::on(&mut ctx),
        &state_dir,
        Ok(manual.fixes(&state_dir)),
        &pr_key,
        prw_action::action::Tell::Session(Ok(prw_action::action::Told::Start)),
    );
    assert!(ok, "{said}");
    assert_eq!(world.state(), Pr::Fixing);
    assert_eq!(PrGate::read(&world.conn, KEY).unwrap(), None);

    {
        let mut ctx = world.ctx(after + 10);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::Fixing, "5 h stop", reopen)
            .unwrap();
    }
    assert_eq!(world.state(), Pr::WaitingForGate);
    {
        let mut ctx = world.ctx(after + 20);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged on GitHub")
            .unwrap();
    }
    assert_eq!(world.state(), Pr::Merged);
    assert_eq!(PrGate::read(&world.conn, KEY).unwrap(), None);
    std::env::remove_var("PRW_NOW");
}

#[test]
fn gate_reopen_skips_fixing_when_findings_are_closed() {
    use prw_core::plan::Plan;
    use prw_pr::engine::PrGate;
    use prw_pr::picture::Review;

    let mut world = World::holding("fix-gate-reopen-closed", Pr::Fixing, commented());
    world.found("f1");
    world.auto_fix();
    let reopen = NOW + 3600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(NOW));
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "notifications": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_fix": {"on": true},
            "sessions": {"cli": "claude", "usage_fallback": false},
            "usage": {"read": true, "stop_window": 90}
        })
        .to_string(),
    )
    .unwrap();
    {
        let mut ctx = world.ctx(NOW);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::Fixing, "5 h stop", reopen)
            .unwrap();
    }
    {
        let mut ctx = world.ctx(NOW + 30);
        PrItem::close_all(&mut ctx, KEY).unwrap();
    }
    let mut clean = picture();
    clean.reviews.push(Review {
        mine: true,
        head: clean.head.clone(),
        ..Review::default()
    });
    prw_store::keep::Keep::on(&world.conn)
        .put_picture(PR, KEY, NOW + 30, &serde_json::to_string(&clean).unwrap())
        .unwrap();

    let mut mocks = Mocks::default();
    mocks.claude.expect_plan().returning(move || {
        Ok(Plan {
            week: 10.0,
            week_reset: prw_types::clock::stamp(reopen),
            window: Some(10.0),
            window_reset: Some(prw_types::clock::stamp(reopen)),
            kind: None,
        })
    });
    mocks.sessions.expect_start().never();
    mocks.sessions.expect_list().returning(Vec::new);
    mocks
        .sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));

    let state_dir = world.state_dir.clone();
    let version_before = PullRequest::load(&world.ctx(NOW + 60), KEY)
        .unwrap()
        .version();
    Act::each(&mut world.ctx(NOW + 60), mocks.fixes(&state_dir));

    let after = PullRequest::load(&world.ctx(NOW + 60), KEY).unwrap();
    assert_eq!(after.state(), Pr::WaitsForApproval);
    assert_eq!(
        after.version(),
        version_before + 1,
        "must leave WaitingForGate directly without re-entering Fixing"
    );
    assert_eq!(PrGate::read(&world.conn, KEY).unwrap(), None);
    std::env::remove_var("PRW_NOW");
}
