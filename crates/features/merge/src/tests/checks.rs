use std::sync::Arc;

use prw_core::cli::provider::MockProvider;
use prw_core::githost::MockGitHost;
use prw_core::githost::Wrote;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_pr::engine::MAIN_RED;
use prw_pr::picture::{Checks as Required, FailedCheck, Picture};
use prw_pr::pr::Pr;
use prw_pr::rerun::Rerun;
use prw_store::keep;
use prw_store::prjob::MockJobSpawning;
use prw_types::clock;

use crate::world::World;

use super::*;

const KEY: &str = "orders#167";
const RUN: &str = "https://github.com/acme/orders/actions/runs/555/job/9";
const NOW: i64 = 20_000 * 86_400;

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

fn failed_run() -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads
        .expect_failed_runs()
        .returning(|_, _| Ok(vec!["555".to_string()]));
    reads
}

fn reruns_once() -> MockGitHost {
    let mut writes = MockGitHost::new();
    writes
        .expect_rerun_failed()
        .withf(|_, run| run == "555")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    writes
}

fn kept(world: &World) -> Vec<(String, Rerun)> {
    Rerun::of(&world.conn, KEY).unwrap()
}

#[test]
fn a_red_check_runs_its_failed_runs_again_once() {
    let mut world = World::new("rerun");
    world.pr(KEY, Pr::InReview, red(RUN));
    let (reads, writes) = (failed_run(), reruns_once());
    let checks = Checks {
        reads: &reads,
        writes: &writes,
    };
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    let rows = kept(&world);
    let (check, tried) = &rows[0];
    assert_eq!(check, "test");
    assert_eq!(tried.by, "app");
    assert!(tried.ok);
}

#[test]
fn a_check_without_an_actions_run_keeps_no_rerun() {
    let mut world = World::new("outside-ci");
    world.pr(KEY, Pr::InReview, red("https://ci.example.com/build/9"));
    let (reads, writes) = (failed_run(), reruns_once());
    let checks = Checks {
        reads: &reads,
        writes: &writes,
    };
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    assert_eq!(kept(&world), []);
}

#[test]
fn a_pressed_rerun_reruns_its_run_and_keeps_by_you() {
    let mut world = World::new("pressed");
    world.pr(KEY, Pr::InReview, red(RUN));
    let (reads, writes) = (MockGitHost::new(), reruns_once());
    let checks = Checks {
        reads: &reads,
        writes: &writes,
    };
    let (ok, said) = checks.rerun_one(&mut world.ctx(NOW), &KEY.parse().unwrap(), "test");
    assert!(ok, "{said}");
    let rows = kept(&world);
    let (check, tried) = &rows[0];
    assert_eq!(check, "test");
    assert_eq!(tried.by, "you");
    assert_eq!(tried.at, clock::stamp(NOW));
    assert!(tried.ok);
}

fn parts<'a>(
    sessions: &'a MockSessions,
    programs: &'a MockPrograms,
    claude: &'a MockProvider,
    notifier: &'a MockNotifier,
) -> CheckParts<'a> {
    CheckParts {
        git: None,
        branches: None,
        sessions,
        programs,
        claude,
        notifier,
        jira: None,
    }
}

#[test]
fn a_check_hands_a_check_session_to_its_job_and_leaves_a_pr_whose_job_runs() {
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let parts = parts(&sessions, &programs, &claude, &notifier);
    for (name, jobs) in [
        ("handed", MockJobSpawning::starts_once(KEY, PrWork::Check)),
        ("runs", MockJobSpawning::runs(KEY)),
    ] {
        let mut world = World::new(name);
        world.pr(KEY, Pr::CheckFailing, red(RUN));
        world.reg.run_jobs_on(Arc::new(jobs));
        let ((), said) = log::captured(|| {
            Checks::sessions(&mut world.ctx(NOW), &parts).unwrap();
        });
        let handed = [format!("{KEY}: check session started")];
        let expected: &[String] = if name == "handed" { &handed } else { &[] };
        assert_eq!(said, expected, "{name}");
        assert_eq!(world.state(KEY), Pr::CheckFailing, "{name}");
    }
}

#[test]
fn a_check_starts_no_job_for_a_pr_its_check_session_holds() {
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let parts = parts(&sessions, &programs, &claude, &notifier);
    let mut world = World::new("held");
    world.pr(KEY, Pr::CheckFailing, red(RUN));
    let sid: prw_types::SessionId = "check167".parse().unwrap();
    let session = Record {
        kind: Kind::Check,
        pr: KEY.into(),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &session, false).unwrap();
    let mut jobs = MockJobSpawning::new();
    jobs.expect_running()
        .returning(std::collections::HashSet::new);
    jobs.expect_spawn().never();
    world.reg.run_jobs_on(Arc::new(jobs));
    let ((), said) = log::captured(|| {
        Checks::sessions(&mut world.ctx(NOW), &parts).unwrap();
    });
    assert_eq!(said, [format!("{KEY}: check167 holds it already")]);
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
fn a_red_base_is_kept_and_a_green_one_cleared() {
    let mut world = World::new("red-base");
    let mut found = vec![Picture {
        key: KEY.into(),
        mine: true,
        base: "release/1.0".into(),
        ..red(RUN)
    }];
    let (mut reads, writes) = (MockGitHost::new(), MockGitHost::new());
    for (failed, kept) in [(2, Some("1".to_string())), (0, None)] {
        reads.checkpoint();
        reads
            .expect_failed_checks()
            .withf(|_, base| base == "release/1.0")
            .returning(move |_, _| Ok(failed));
        let checks = Checks {
            reads: &reads,
            writes: &writes,
        };
        checks.main(&mut world.round(&mut found));
        let note = keep::Keep::on(&world.conn).note_get(MAIN_RED, "orders:release/1.0");
        assert_eq!(note.unwrap(), kept, "{failed} failed on the base");
    }
}

#[test]
fn a_rerun_github_did_not_answer_is_asked_again_at_the_next_check() {
    let mut world = World::new("rerun-unanswered");
    world.pr(KEY, Pr::InReview, red(RUN));
    let (reads, mut writes) = (failed_run(), MockGitHost::new());
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = std::sync::Arc::clone(&asked);
    writes.expect_rerun_failed().returning(move |_, _| {
        if seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Wrote::Unreached(prw_core::githost::Why("no network".into()))
        } else {
            Wrote::Done(String::new())
        }
    });
    let checks = Checks {
        reads: &reads,
        writes: &writes,
    };
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    checks.rerun(&mut world.ctx(NOW)).unwrap();
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn failed_runs_are_re_run_only_on_my_open_non_draft_prs() {
    let mut world = World::new("rerun-red-only");
    let mut put = |key: &str, picture: Picture| {
        world.pr(key, Pr::InReview, Picture::default());
        let facts = serde_json::to_string(&Picture {
            key: key.into(),
            ..picture
        })
        .unwrap();
        keep::Keep::on(&world.conn)
            .put_picture(prw_pr::engine::PR, key, NOW, &facts)
            .unwrap();
    };
    let mut draft = red(RUN);
    draft.mine = true;
    draft.flags.draft = true;
    let mut merged = red(RUN);
    merged.mine = true;
    merged.merged = true;
    let mut closed = red(RUN);
    closed.mine = true;
    closed.closed = true;
    let mut not_mine = red(RUN);
    not_mine.mine = false;
    let mut mine_open = red(RUN);
    mine_open.mine = true;
    mine_open.head = "a000105".parse().ok();

    assert!(!Checks::red(&draft));
    assert!(!Checks::red(&merged));
    assert!(!Checks::red(&closed));
    assert!(!Checks::red(&not_mine));
    assert!(Checks::red(&mine_open));

    put("orders#101", draft);
    put("orders#102", merged);
    put("orders#103", closed);
    put("orders#104", not_mine);
    put("orders#105", mine_open);

    let mut reads = MockGitHost::new();
    reads
        .expect_failed_runs()
        .withf(|_, head| head.as_str() == "a000105")
        .times(1)
        .returning(|_, _| Ok(vec!["555".to_string()]));
    let writes = reruns_once();
    let checks = Checks {
        reads: &reads,
        writes: &writes,
    };
    checks.rerun(&mut world.ctx(NOW)).unwrap();
}

#[test]
fn the_rerun_button_refuses_a_pr_that_is_not_mine_or_not_red() {
    let mut world = World::new("rerun-button-refused");
    let colleague = "orders#201";
    world.pr(colleague, Pr::InReview, Picture::default());
    let mut not_mine = red(RUN);
    not_mine.key = colleague.into();
    not_mine.mine = false;
    keep::Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            colleague,
            NOW,
            &serde_json::to_string(&not_mine).unwrap(),
        )
        .unwrap();

    let green_key = "orders#202";
    let mut green = red(RUN);
    green.checks.failing = 0;
    world.pr(green_key, Pr::InReview, green);

    let (reads, writes) = (MockGitHost::new(), MockGitHost::new());
    let checks = Checks {
        reads: &reads,
        writes: &writes,
    };
    for key in [colleague, green_key] {
        let pr: prw_types::prkey::PrKey = key.parse().unwrap();
        let (ok, said) = checks.rerun_one(&mut world.ctx(NOW), &pr, "test");
        assert!(!ok, "{key}: {said}");
        assert!(
            said.contains("is not one of your PRs with a red check"),
            "{key}: {said}"
        );
    }
}
