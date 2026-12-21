use std::sync::Arc;

use prw_core::githost::{MockGitHost, Wrote};
use prw_pr::picture::{Checks as Required, FailedCheck, Picture};
use prw_pr::pr::Pr;
use prw_pr::rerun::Rerun;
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

#[test]
fn checks_shell_reruns_failed_check_once_and_hands_over_session_job() {
    let mut world = World::new("checks-shell");
    world.pr(KEY, Pr::InReview, red(RUN));
    let mut host = MockGitHost::new();
    host.expect_failed_runs()
        .returning(|_, _| Ok(vec!["555".to_string()]));
    host.expect_rerun_failed()
        .withf(|_, run| run == "555")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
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
