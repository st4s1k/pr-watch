use std::path::Path;

use prw_core::githost::CheckRun;
use prw_store::store;

use super::*;

const AT: &str = "2026-11-02T10:00:00Z";
const DETAILS: &str = "https://github.com/acme/orders/actions/runs/7/job/8";
const RED_AT: &str = "2026-11-02T09:22:00Z";

fn run(name: &str, conclusion: &str, completed: &str) -> CheckRun {
    CheckRun {
        name: Some(name.into()),
        url: Some(DETAILS.into()),
        status: "completed".into(),
        conclusion: conclusion.into(),
        sha: "abc1234def5678".into(),
        started: "2026-11-02T09:10:00Z".into(),
        completed: completed.into(),
    }
}

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: None,
        folder: String::new(),
    }
}

fn told(subtitle: &str, message: &str, url: &str) -> Notice {
    Notice {
        subtitle: subtitle.into(),
        message: message.into(),
        url: url.into(),
        group: "pr-watch-main-orders".into(),
        card: String::new(),
    }
}

#[test]
fn main_going_red_and_green_again_is_told_once_each() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let green = vec![run("build (ubuntu-latest)", "success", RED_AT)];
    let red = vec![
        run("lint", "success", "2026-11-02T09:20:00Z"),
        run("build (ubuntu-latest)", "failure", RED_AT),
        run("Stale main", "failure", "2026-11-02T09:30:00Z"),
        run("dependabot", "failure", "2026-11-02T09:31:00Z"),
    ];
    let back = vec![run(
        "build (ubuntu-latest)",
        "success",
        "2026-11-02T09:55:00Z",
    )];
    let went_red = told(
        "orders: main went red",
        "build (ubuntu-latest) failed on main at 09:22",
        DETAILS,
    );
    let green_again = told(
        "orders: main is green again",
        "red for 38 min",
        "https://github.com/acme/orders/commits/main",
    );
    let reads = [
        (Some(&green), None),
        (Some(&red), Some(went_red)),
        (Some(&red), None),
        (None, None),
        (Some(&back), Some(green_again)),
        (Some(&back), None),
    ];
    for (at, (runs, expected)) in reads.into_iter().enumerate() {
        let before = Main::of("orders").ci(&conn);
        let read = Ci::at(before.as_ref(), AT);
        let ci = runs.map_or_else(|| read.failed("HTTP 502"), |runs| read.of(runs));
        let notice = Main::of("orders").turn(&mut conn, &repo(), &ci, AT);
        assert_eq!(notice, expected, "turn {}", at + 1);
        let kept = Main::of("orders").ci(&conn).unwrap();
        if runs.is_none() {
            assert_eq!(kept["state"], "red", "{kept}");
            assert_eq!(kept["redSince"], RED_AT);
            assert!(kept["error"].as_str().unwrap().contains("502"), "{kept}");
            assert_eq!(kept["failedAt"], AT, "{kept}");
        }
        if runs == Some(&back) {
            assert_eq!(kept["state"], "green", "{kept}");
            assert!(
                kept["redSince"].is_null() && kept["error"].is_null(),
                "{kept}"
            );
        }
    }
}

fn runs_of(runs: Vec<CheckRun>) -> prw_core::githost::MockGitHost {
    let mut reads = prw_core::githost::MockGitHost::new();
    reads
        .expect_branch_tips()
        .returning(|_, _, _| Ok(Vec::new()));
    reads
        .expect_check_runs()
        .withf(|repo, commit| repo.repo.as_str() == "acme/orders" && commit == BRANCH)
        .returning(move |_, _| Ok(runs.clone()));
    reads
}

#[test]
fn a_check_reads_each_main_and_tells_it_going_red_once() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let green = runs_of(vec![run("build (ubuntu-latest)", "success", RED_AT)]);
    let red = runs_of(vec![run("build (ubuntu-latest)", "failure", RED_AT)]);
    let shas = HashMap::new();
    assert_eq!(check(&green, &mut conn, &[repo()], &shas, now), []);
    assert_eq!(
        check(&red, &mut conn, &[repo()], &shas, now),
        [told(
            "orders: main went red",
            "build (ubuntu-latest) failed on main at 09:22",
            DETAILS,
        )]
    );
    assert_eq!(check(&red, &mut conn, &[repo()], &shas, now), []);
    assert_eq!(Main::of("orders").red(&conn), Some(true));
}

#[test]
fn unchanged_main_sha_skips_check_runs_unless_running() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let sha: CommitSha = "abc1234def5678".parse().unwrap();
    let mut shas = HashMap::new();
    shas.insert("orders".to_string(), sha);

    let green = runs_of(vec![run("build", "success", RED_AT)]);
    assert_eq!(check(&green, &mut conn, &[repo()], &shas, now), []);

    let idle = prw_core::githost::MockGitHost::new();
    assert_eq!(check(&idle, &mut conn, &[repo()], &shas, now + 60), []);
    let kept = Main::of("orders").ci(&conn).unwrap();
    assert_eq!(kept["state"], "green");
    assert_eq!(kept["readAt"], clock::stamp(now + 60));

    let mut running_run = run("build", "", "");
    running_run.status = "in_progress".into();
    let running = runs_of(vec![running_run]);
    let mut changed_shas = HashMap::new();
    changed_shas.insert("orders".to_string(), "def5678abc1234".parse().unwrap());
    assert_eq!(
        check(&running, &mut conn, &[repo()], &changed_shas, now + 120),
        []
    );
    assert_eq!(Main::of("orders").ci(&conn).unwrap()["state"], "running");

    let mut recheck = prw_core::githost::MockGitHost::new();
    recheck
        .expect_check_runs()
        .times(1)
        .returning(|_, _| Ok(vec![run("build", "success", RED_AT)]));
    assert_eq!(check(&recheck, &mut conn, &[repo()], &shas, now + 180), []);
    assert_eq!(Main::of("orders").ci(&conn).unwrap()["state"], "green");
}

#[test]
fn branch_tips_error_skips_check_runs_and_uses_ten_second_limit() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let shas = HashMap::new();

    let green = runs_of(vec![run("build", "success", RED_AT)]);
    assert_eq!(check(&green, &mut conn, &[repo()], &shas, now), []);

    let mut slow = prw_core::githost::MockGitHost::new();
    slow.expect_branch_tips()
        .times(1)
        .withf(|_, branches, limit| branches == [BRANCH] && *limit <= Duration::from_secs(10))
        .returning(|_, _, _| Err(prw_core::HostError::TimedOut));
    slow.expect_check_runs().times(0);

    assert_eq!(check(&slow, &mut conn, &[repo()], &shas, now + 60), []);
    let kept = Main::of("orders").ci(&conn).unwrap();
    assert_eq!(kept["state"], "green");
    assert!(kept["error"].as_str().is_some(), "{kept}");
}

#[test]
fn absent_main_sha_calls_branch_tips_while_present_skips_it() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let sha: CommitSha = "abc1234def5678".parse().unwrap();

    let green = runs_of(vec![run("build", "success", RED_AT)]);
    assert_eq!(
        check(&green, &mut conn, &[repo()], &HashMap::new(), now),
        []
    );

    let mut present = prw_core::githost::MockGitHost::new();
    present.expect_branch_tips().times(0);
    present.expect_check_runs().times(0);
    let mut shas = HashMap::new();
    shas.insert("orders".to_string(), sha);
    assert_eq!(check(&present, &mut conn, &[repo()], &shas, now + 60), []);

    let mut absent = prw_core::githost::MockGitHost::new();
    absent
        .expect_branch_tips()
        .times(1)
        .returning(|_, names, _| {
            Ok(vec![prw_core::githost::Keyed {
                key: names[0].clone(),
                result: Ok(Some("abc1234def5678".parse().unwrap())),
            }])
        });
    absent.expect_check_runs().times(0);
    assert_eq!(
        check(&absent, &mut conn, &[repo()], &HashMap::new(), now + 120),
        []
    );
}
