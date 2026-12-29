use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use prw_core::githost::{MockGitHost, Wrote};
use prw_core::reach::Reach;
use prw_pr::fact::Fact;
use prw_pr::picture::{Checks as Required, FailedCheck, Picture};
use prw_pr::pr::Pr;
use prw_pr::rerun::Rerun;
use prw_sessions::testhelp::TestSessions;
use prw_store::prjob::{MockJobSpawning, PrWork};

use crate::world::{Mocks, World};

use super::*;

const KEY: &str = "orders#167";
const RUN: &str = "https://github.com/acme/orders/actions/runs/555/job/9";
const NOW: i64 = 20_000 * 86_400;

fn pressed(ctx: &mut Ctx, pr: &PrKey, check: &str, host: &dyn GitHost) -> (bool, String) {
    let checks = match Checks::hosted(pr, check, Ok(host)) {
        Ok(checks) => checks,
        Err(said) => return said,
    };
    let plan = match Checks::rerun_plan(ctx, pr, check) {
        Ok(plan) => plan,
        Err(said) => return said,
    };
    let outcome = checks.rerun_call(&plan);
    Checks::rerun_keep(ctx, &plan, outcome)
}

fn red(url: &str) -> Picture {
    Picture {
        head: "a000167".parse().ok(),
        base: "main".into(),
        checks: Required {
            failing: 1,
            rows: vec![FailedCheck {
                name: "test".into(),
                url: url.into(),
                ..FailedCheck::default()
            }],
            ..Required::default()
        },
        ..Picture::default()
    }
}

fn runs_again_once() -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_failed_runs()
        .returning(|_, _| Ok(vec!["555".to_string()]));
    host.expect_rerun_failed()
        .withf(|_, run| run == "555")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    host
}

#[test]
fn checks_shell_reruns_failed_check_once_and_hands_over_session_job() {
    let mut world = World::new("checks-shell");
    world.pr(KEY, Pr::InReview, red(RUN));
    let host = runs_again_once();
    let checks = Checks::of(&host);
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    let rows = Rerun::of(&world.conn, KEY).unwrap();
    assert_eq!(rows[0].0, "test");
    assert!(rows[0].1.ok);

    let mocks = Mocks::default();
    let mut parts = mocks.merge();
    parts.git = None;
    world.enter(KEY, Pr::CheckFailing);
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_once(KEY, PrWork::Check)));
    let ((), said) = log::captured(|| {
        Checks::sessions(&mut world.ctx(NOW), &parts).unwrap();
    });
    assert_eq!(said, [format!("{KEY}: check session started")]);
}

const FORBIDDEN: &str = "Resource not accessible (HTTP 403)";
const NOT_FOUND: &str = "Not Found (HTTP 404)";

struct Unlisted {
    world: World,
    mocks: Mocks,
    asked: Arc<AtomicUsize>,
}

impl Unlisted {
    fn new(name: &str, why: impl Fn() -> HostError + Send + 'static) -> Unlisted {
        let mut world = World::new(name);
        world.pr(KEY, Pr::InReview, red(RUN));
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let mut mocks = Mocks::default();
        mocks.host.expect_failed_runs().returning(move |_, _| {
            count.fetch_add(1, Ordering::SeqCst);
            Err(why())
        });
        mocks.host.expect_rerun_failed().never();
        Unlisted {
            world,
            mocks,
            asked,
        }
    }

    fn refused(name: &str, line: &'static str) -> Unlisted {
        Unlisted::new(name, || HostError::from_line(line.into()))
    }

    fn round(&mut self) -> Vec<String> {
        let ((), said) = log::captured(|| {
            Checks::of(&self.mocks.host)
                .rerun(&mut self.world.ctx(NOW))
                .unwrap();
        });
        said
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    fn picture(&mut self) -> Picture {
        self.world.ctx(NOW).fresh_picture(KEY).unwrap()
    }
}

fn a_refused_list_goes_on(name: &str, line: &'static str) {
    let mut unlisted = Unlisted::refused(name, line);
    let said = unlisted.round();
    unlisted.round();
    assert_eq!(unlisted.asked(), 1);
    let picture = unlisted.picture();
    assert!(!picture.check_flags.rerun_due);
    assert_eq!(Fact::first(&picture), Fact::ChecksRed);
    assert_eq!(
        said,
        [format!(
            "{KEY}: GitHub refused the list of its failed runs, so the check is not run again: {line}"
        )]
    );
}

#[test]
fn a_red_check_goes_on_when_the_sign_in_may_not_list_its_failed_runs() {
    a_refused_list_goes_on("list-forbidden", FORBIDDEN);
}

#[test]
fn a_red_check_goes_on_when_github_finds_no_list_of_its_failed_runs() {
    a_refused_list_goes_on("list-not-found", NOT_FOUND);
}

#[test]
fn a_new_commit_after_a_refused_list_asks_for_its_own_list() {
    let mut unlisted = Unlisted::refused("list-new-head", FORBIDDEN);
    unlisted.round();
    unlisted.world.picture(
        KEY,
        Picture {
            head: "b000167".parse().ok(),
            ..red(RUN)
        },
    );
    assert!(unlisted.picture().check_flags.rerun_due);
    unlisted.round();
    assert_eq!(unlisted.asked(), 2);
    assert!(!unlisted.picture().check_flags.rerun_due);
}

fn an_unanswered_list_is_asked_for_again(name: &str, why: impl Fn() -> HostError + Send + 'static) {
    let mut unlisted = Unlisted::new(name, why);
    unlisted.round();
    unlisted.round();
    assert_eq!(unlisted.asked(), 2);
    assert!(unlisted.picture().check_flags.rerun_due);
}

#[test]
fn a_list_that_timed_out_is_asked_for_again_at_the_next_check() {
    an_unanswered_list_is_asked_for_again("list-timed-out", || HostError::TimedOut);
}

#[test]
fn a_list_that_was_not_reached_is_asked_for_again_at_the_next_check() {
    an_unanswered_list_is_asked_for_again("list-unreached", || HostError::Unreached {
        reach: Reach::Offline,
        why: "no such host".into(),
    });
}

#[test]
fn a_pr_that_cannot_be_read_stops_no_re_run_of_another() {
    let mut world = World::new("checks-unread");
    let unread = "orders#100";
    world.pr(unread, Pr::InReview, red(RUN));
    world.damage_picture(unread);
    world.pr(KEY, Pr::InReview, red(RUN));
    let host = runs_again_once();

    let (done, said) = log::captured(|| Checks::of(&host).rerun(&mut world.ctx(NOW)));

    assert!(done.is_ok(), "{done:?}");
    assert!(said[1].starts_with(&format!("{unread}: ")), "{said:?}");
    assert!(Rerun::of(&world.conn, KEY).unwrap()[0].1.ok);
}

#[test]
fn a_check_call_moves_check_failing_to_your_call_once() {
    let mut world = World::new("call");
    world.pr(KEY, Pr::CheckFailing, red(RUN));
    let pr = KEY.parse().unwrap();
    Checks::call(&mut world.ctx(NOW), &pr, "The test needs a secret.").unwrap();
    assert_eq!(world.state(KEY), Pr::YourCall);
    assert!(Checks::call(&mut world.ctx(NOW), &pr, "Once more.").is_err());
}

#[test]
fn rerun_plan_without_head_does_not_fabricate_dummy_sha() {
    let mut world = World::new("no-head-rerun");
    let mut pic = red(RUN);
    pic.mine = true;
    pic.head = None;
    world.pr(KEY, Pr::InReview, pic);
    let pr = KEY.parse().unwrap();
    let running = Checks::rerun_plan(&world.ctx(NOW), &pr, "test").unwrap();
    assert_eq!(running.plan.head, "");
}

#[test]
fn rerun_button_takes_optional_checks_and_drafts_while_automatic_rerun_skips_them() {
    let mut world = World::new("rerun-optional-and-draft");
    let optional_only = Picture {
        head: "a000167".parse().ok(),
        base: "main".into(),
        checks: Required {
            failing: 0,
            optional: vec![FailedCheck {
                name: "lint".into(),
                url: RUN.into(),
                ..FailedCheck::default()
            }],
            ..Required::default()
        },
        ..Picture::default()
    };
    world.pr(KEY, Pr::InReview, optional_only);
    let pr = KEY.parse().unwrap();

    let mut auto = Mocks::default();
    auto.host.expect_failed_runs().never();
    auto.host.expect_rerun_failed().never();
    Checks::of(&auto.host).rerun(&mut world.ctx(NOW)).unwrap();

    let mut press = Mocks::default();
    press
        .host
        .expect_rerun_failed()
        .withf(|_, run| run == "555")
        .times(2)
        .returning(|_, _| Wrote::Done(String::new()));
    let (ok, said) = pressed(&mut world.ctx(NOW), &pr, "lint", &press.host);
    assert!(ok, "{said}");
    let rows = Rerun::of(&world.conn, KEY).unwrap();
    assert_eq!(rows[0].0, "lint");
    assert_eq!(rows[0].1.by, "you");

    let mut draft_pic = red(RUN);
    draft_pic.flags.draft = true;
    world.picture(KEY, draft_pic);
    Checks::of(&auto.host).rerun(&mut world.ctx(NOW)).unwrap();
    let (ok, said) = pressed(&mut world.ctx(NOW), &pr, "test", &press.host);
    assert!(ok, "{said}");
}

#[test]
fn a_check_session_waits_while_the_sessions_cannot_be_read_and_the_other_prs_get_their_turn() {
    let other = "orders#168";
    let mut world = World::new("sessions-unread");
    std::env::set_var("CLAUDE_CONFIG_DIR", &*world.state_dir);
    let card = Picture {
        ticket: "ORD-5".parse().ok(),
        ..red(RUN)
    };
    world.pr(KEY, Pr::CheckFailing, card);
    world.pr(other, Pr::CheckFailing, red(RUN));
    prw_store::keep::Keep::on(&world.conn)
        .note_put(prw_pr::autofix::CLAIMED, other, "a terminal")
        .unwrap();
    TestSessions::yours(&world.state_dir, "ORD-5 by hand").unwrap();
    let damaged = "fix-shop-9".parse().unwrap();
    TestSessions::damaged_running(&mut world.conn, &damaged).unwrap();
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));
    let mocks = Mocks::default();
    let check = |world: &mut World| {
        log::captured(|| Checks::sessions(&mut world.ctx(NOW), &mocks.merge()).unwrap()).1
    };
    let claimed = format!("{other}: left alone: {other} is claimed by a terminal");

    let said = check(&mut world);
    assert!(
        said.len() == 2
            && said[0].starts_with(&format!(
                "{KEY}: PR Watch cannot read its sessions right now: "
            ))
            && said[1].starts_with(&claimed),
        "{said:?}"
    );

    Record::remove(&mut world.conn, &damaged).unwrap();
    let said = check(&mut world);
    assert!(
        said.len() == 2
            && said[0].contains("ORD-5 is held by your session ORD-5 by hand")
            && said[1].starts_with(&claimed),
        "{said:?}"
    );
}

#[test]
fn a_pr_that_cannot_be_read_stops_no_check_session_of_another() {
    let mut world = World::new("sessions-unread-pr");
    let unread = "orders#100";
    world.pr(unread, Pr::CheckFailing, red(RUN));
    world.damage_picture(unread);
    world.pr(KEY, Pr::CheckFailing, red(RUN));
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_once(KEY, PrWork::Check)));
    let mocks = Mocks::default();

    let (done, said) = log::captured(|| Checks::sessions(&mut world.ctx(NOW), &mocks.merge()));

    assert!(done.is_ok(), "{done:?}");
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[1].starts_with(&format!("{unread}: ")), "{said:?}");
    assert_eq!(said[2], format!("{KEY}: check session started"));
}

#[test]
fn an_unreadable_sessions_table_stops_check_sessions_at_once() {
    let mut world = World::new("sessions-table-gone");
    for key in ["orders#101", "orders#102", "orders#103"] {
        world.pr(key, Pr::CheckFailing, red(RUN));
    }
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));
    prw_store::testhelp::TestDb::rename_table(&world.state_dir.db(), "sessions", "sessions_gone")
        .unwrap();
    let mocks = Mocks::default();

    let (done, said) = log::captured(|| Checks::sessions(&mut world.ctx(NOW), &mocks.merge()));

    let why = done.expect_err("store error must stop the step");
    assert!(why.store, "{why:?}");
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn begin_in_enters_waiting_for_gate_through_write_lane_on_read_only_read() {
    use prw_core::plan::Plan;
    use prw_pr::engine::PrGate;
    use prw_pr::lane::CtxLane;

    struct ReadOnlyReadLane<'a> {
        state_dir: &'a StateDir,
        reg: &'a prw_store::registry::Registry,
        now: i64,
    }

    impl CtxLane for ReadOnlyReadLane<'_> {
        fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
            let mut conn = prw_store::store::read(&self.state_dir.db()).unwrap();
            let mut ctx = Ctx::at(&mut conn, self.reg, self.state_dir, self.now);
            Ok(job(&mut ctx))
        }

        fn write<T: Send + 'static>(
            &self,
            job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
        ) -> Result<T, Failure> {
            let mut conn = prw_store::store::open(&self.state_dir.db()).unwrap();
            let mut ctx = Ctx::at(&mut conn, self.reg, self.state_dir, self.now);
            Ok(job(&mut ctx))
        }
    }

    let mut world = World::new("check-gate-readonly-lane");
    let reopen = NOW + 3600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(NOW));
    std::env::set_var("HOME", &*world.state_dir);
    std::env::set_var("CLAUDE_CONFIG_DIR", world.state_dir.join("claude"));
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "sessions": {"cli": "claude", "usage_fallback": false},
            "usage": {"read": true, "stop_window": 90}
        })
        .to_string(),
    )
    .unwrap();
    let skill = world.state_dir.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-fix\n---\n").unwrap();
    let pr_key: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr_key);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    world.pr(
        KEY,
        Pr::CheckFailing,
        Picture {
            branch: "ORD-5-check".into(),
            ..red(RUN)
        },
    );

    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "a000167".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("a000167".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks.claude.expect_plan().returning(move || {
        Ok(Plan {
            week: 95.0,
            week_reset: prw_types::clock::stamp(reopen),
            window: Some(95.0),
            window_reset: Some(prw_types::clock::stamp(reopen)),
            kind: None,
        })
    });
    mocks.notifier.expect_send().returning(|_, _| ());
    mocks.sessions.expect_list().returning(Vec::new);
    mocks
        .sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));

    let lane = ReadOnlyReadLane {
        state_dir: &world.state_dir,
        reg: &world.reg,
        now: NOW,
    };
    let merge = mocks.merge();
    let result = (CheckSession { key: KEY })
        .begin_in(&lane, Some(&merge))
        .expect("begin_in must not fail on read-only read lane");
    let said = result
        .expect("check session attempted")
        .expect("held cleanly");
    assert!(said.contains("Waiting for gate"), "{said}");
    assert_eq!(world.state(KEY), Pr::WaitingForGate);
    let gate = PrGate::read(&world.conn, KEY)
        .unwrap()
        .expect("pr-gate saved");
    assert_eq!(gate.resume_to, "check_failing");
    assert_eq!(gate.until, reopen);
    std::env::remove_var("PRW_NOW");
}

#[test]
fn gate_reopen_skips_check_failing_when_checks_are_green() {
    use prw_core::plan::Plan;
    use prw_pr::engine::PrGate;
    use prw_pr::picture::Review;

    let mut world = World::new("check-gate-reopen-green");
    let reopen = NOW + 3600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(NOW));
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_merge": {"on": true},
            "sessions": {"cli": "claude", "usage_fallback": false},
            "usage": {"read": true, "stop_window": 90}
        })
        .to_string(),
    )
    .unwrap();
    world.pr(KEY, Pr::CheckFailing, red(RUN));
    {
        let mut ctx = world.ctx(NOW);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::CheckFailing, "5 h stop", reopen)
            .unwrap();
    }
    let green = Picture {
        key: KEY.into(),
        mine: true,
        head: "a000167".parse().ok(),
        base: "main".into(),
        main: "main".into(),
        checks: Required {
            passed: 2,
            total: 2,
            ..Required::default()
        },
        reviews: vec![
            Review {
                mine: true,
                head: "a000167".parse().ok(),
                ..Review::default()
            },
            Review {
                by: "ann".into(),
                state: "APPROVED".into(),
                head: "a000167".parse().ok(),
                by_a_person: true,
                ..Review::default()
            },
        ],
        merge_facts: prw_pr::picture::MergeFacts {
            review_decision: "APPROVED".into(),
            ..Default::default()
        },
        ..Picture::default()
    };
    world.picture(KEY, green);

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
    let merge = mocks.merge();
    let mut ctx = world.ctx(NOW + 60);
    ctx.auto_branch.merge = true;
    Checks::sessions(&mut ctx, &merge).unwrap();

    assert_eq!(world.state(KEY), Pr::Merging);
    assert_eq!(PrGate::read(&world.conn, KEY).unwrap(), None);
    std::env::remove_var("PRW_NOW");
}
