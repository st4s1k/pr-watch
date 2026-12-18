use std::collections::HashMap;
use std::path::Path;

use prw_core::githost::{CheckRun, MainRuns};
use prw_store::check::FailedRepo;
use prw_store::store;
use prw_types::clock;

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

fn check(
    conn: &mut Db,
    repos: &[Repo],
    runs: &HashMap<String, MainRuns>,
    unread: &[FailedRepo],
    now: i64,
) -> Vec<Notice> {
    Reads::of(runs, unread).check(conn, repos, now)
}

fn read_of(runs: Vec<CheckRun>) -> HashMap<String, MainRuns> {
    HashMap::from([("orders".to_string(), MainRuns(Ok(runs)))])
}

fn unread(why: &str) -> Vec<FailedRepo> {
    vec![FailedRepo {
        repo: "orders".into(),
        why: why.into(),
        network: false,
    }]
}

#[test]
fn a_run_again_on_the_same_commit_turns_main_green_and_tells_it_once() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let red = read_of(vec![run("build", "failure", RED_AT)]);
    let green = read_of(vec![run("build", "success", "2026-11-02T09:55:00Z")]);
    let before = read_of(vec![run("build", "success", "2026-11-02T09:00:00Z")]);
    assert_eq!(check(&mut conn, &[repo()], &before, &[], now), []);
    assert_eq!(check(&mut conn, &[repo()], &red, &[], now).len(), 1);
    assert_eq!(Main::of("orders").red(&conn), Some(true));
    assert_eq!(
        check(&mut conn, &[repo()], &green, &[], now),
        [told(
            "orders: main is green again",
            "red for 38 min",
            "https://github.com/acme/orders/commits/main",
        )]
    );
    assert_eq!(Main::of("orders").red(&conn), Some(false));
    assert_eq!(check(&mut conn, &[repo()], &green, &[], now), []);
}

#[test]
fn a_later_red_run_on_a_green_commit_turns_main_red_and_tells_it_once() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let green = read_of(vec![run("build", "success", RED_AT)]);
    let red = read_of(vec![
        run("build", "success", RED_AT),
        run("nightly", "failure", "2026-11-02T09:40:00Z"),
    ]);
    assert_eq!(check(&mut conn, &[repo()], &green, &[], now), []);
    assert_eq!(
        check(&mut conn, &[repo()], &red, &[], now),
        [told(
            "orders: main went red",
            "nightly failed on main at 09:40",
            DETAILS,
        )]
    );
    assert_eq!(Main::of("orders").red(&conn), Some(true));
    assert_eq!(check(&mut conn, &[repo()], &red, &[], now), []);
}

#[test]
fn a_repo_not_read_keeps_its_last_state_with_the_error_and_tells_nothing() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let green = read_of(vec![run("build", "success", RED_AT)]);
    assert_eq!(check(&mut conn, &[repo()], &green, &[], now), []);
    let later = now + 60;
    assert_eq!(
        check(
            &mut conn,
            &[repo()],
            &HashMap::new(),
            &unread("GitHub did not answer in time"),
            later
        ),
        []
    );
    let kept = Main::of("orders").ci(&conn).unwrap();
    assert_eq!(kept["state"], "green");
    assert_eq!(kept["error"], "GitHub did not answer in time");
    assert_eq!(kept["readAt"], clock::stamp(now));
}

#[test]
fn runs_that_could_not_be_read_keep_the_last_state_with_the_error() {
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let now = clock::parse(AT).unwrap();
    let green = read_of(vec![run("build", "success", RED_AT)]);
    assert_eq!(check(&mut conn, &[repo()], &green, &[], now), []);
    let cut = HashMap::from([(
        "orders".to_string(),
        MainRuns(Err(prw_core::HostError::Said("HTTP 502".into()))),
    )]);
    assert_eq!(check(&mut conn, &[repo()], &cut, &[], now + 60), []);
    let kept = Main::of("orders").ci(&conn).unwrap();
    assert_eq!(kept["state"], "green");
    assert_eq!(kept["error"], "HTTP 502");
}
