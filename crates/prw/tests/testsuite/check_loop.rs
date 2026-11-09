//! The check loop inside `prw serve`, part 1 end to end: `prw serve` runs as a program in the testkit's sandbox with
//! the fake gh, the clock fixed (`PRW_NOW`), time sped up (`PRW_TIME_SCALE=120`: a minute is half a second) and a
//! stand-in for the notifications (`PRW_NOTIFY_LOG`). One scenario in five worlds: the interval with its events and
//! steps, Manual with Check now, the hours, GitHub unreachable, and the power.
use crate::common;

mod errors;
mod mainred;
mod page;
mod refs;
mod sessions;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

use common::ghworld::{answer, node, world_for};
use common::server::Server;
use common::{wait, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const INSIDE: &str = "2026-11-02T10:00:00Z";
const OUTSIDE: &str = "2026-11-02T22:00:00Z";
const QUIET: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]"#;

fn config(extra: &str) -> String {
    format!("{QUIET}{extra}}}")
}

/// The fake gh's world: PR 167 of orders, with an open thread of each of `threads`' authors; the list of open PRs
/// answers after `slow_ms`.
fn world(threads: &[&str], slow_ms: u64) -> String {
    let thread = |by: &str| {
        json!({"id": format!("t-{by}"), "isResolved": false,
            "comments": {"nodes": [{"author": {"login": by, "name": format!("Name of {by}")}}]}})
    };
    let pr = node(
        167,
        "me",
        "ORD-5 Add the thing",
        json!({"reviewThreads": {"nodes": threads.iter().map(|by| thread(by)).collect::<Vec<_>>()}}),
    );
    let mut list = answer(
        &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
        &[],
        "167\n".into(),
    );
    list["sleep_ms"] = json!(slow_ms);
    json!({"answers": [
        list,
        answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, pr)]).to_string()),
    ]})
    .to_string()
}

fn serve(s: &Sandbox, now: &str) -> Server {
    let notified = s.home().join("notified.log");
    let env = [
        ("PRW_NOW", now),
        ("PRW_TIME_SCALE", "120"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
    ];
    Server::start(s, &env)
}

fn lines(path: PathBuf) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

fn log(s: &Sandbox, name: &str) -> Vec<String> {
    lines(s.state().join("logs").join(format!("{name}.log")))
}

/// How many checks ended: each leaves one summary line in the actions log.
fn checks(s: &Sandbox) -> usize {
    log(s, "actions")
        .iter()
        .filter(|line| line.contains(" check: "))
        .count()
}

fn notified(s: &Sandbox) -> Vec<Value> {
    lines(s.home().join("notified.log"))
        .iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn act(server: &Server, word: &str) -> Value {
    server
        .api("POST", "/api/action", &json!({"action": word}))
        .json()
}

fn quiet_for(secs: f64) {
    std::thread::sleep(Duration::from_secs_f64(secs));
}

#[test]
fn the_check_loop_runs_by_its_rules_and_reports_what_changed() {
    interval_events_steps_and_the_daily_step();
    manual_and_check_now();
    after_hours();
    github_unreachable();
    claude_unreachable();
    shut_down_and_power_on();
}

fn interval_events_steps_and_the_daily_step() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 60"#));
    s.world(&world(&[], 0));
    std::fs::create_dir_all(s.state().join("logs")).unwrap();
    std::fs::write(
        s.state().join("logs/old.log"),
        "2026-10-30T08:00:00Z an old line\n",
    )
    .unwrap();
    let server = serve(&s, INSIDE);

    // At once, then every 60 s: three checks in two minutes. The first look at a PR is no news.
    assert!(wait(|| checks(&s) >= 3), "{:?}", log(&s, "actions"));
    assert!(log(&s, "events").is_empty(), "{:?}", log(&s, "events"));
    assert!(notified(&s).is_empty());

    // The daily step ran once at the start: the log of an earlier day is archived.
    assert!(s
        .state()
        .join("logs/archive/old-2026-10-30.log.gz")
        .is_file());

    // The steps of the check, in the order it runs them, each with its seconds and lines.
    // Read one that has ended: the next check (every half second here) may already have begun and shows "running".
    let mut steps = json!({});
    assert!(wait(|| {
        steps = server.api("GET", "/api/check-steps", &json!({})).json();
        !steps["endedAt"].is_null()
    }));
    let keys: Vec<&str> = steps["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["github", "cards", "act", "jira"]);
    for step in steps["steps"].as_array().unwrap() {
        assert!(
            step["seconds"].is_number() && step["lines"].is_array(),
            "{step}"
        );
    }
    assert_eq!(steps["steps"][0]["state"], "done");
    assert_eq!(steps["steps"][0]["summary"], "1 repo, 1 PRs");
    assert_eq!(steps["steps"][3]["state"], "skipped");
    whole_steps(&steps);
    assert!(steps["last"].is_object(), "the check before is kept");

    // A new comment: one line in events.log and one notification, and no more at the checks after.
    s.world(&world(&["dana"], 0));
    assert!(wait(
        || log(&s, "events").len() == 1 && notified(&s).len() == 1
    ));
    let before = checks(&s);
    assert!(wait(|| checks(&s) >= before + 3));
    assert_eq!(log(&s, "events").len(), 1);
    assert!(log(&s, "events")[0].ends_with(" orders #167: comment from dana"));
    let told = notified(&s);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["message"], "orders #167: comment from dana");
    assert_eq!(told[0]["card"], "orders/167");
    server.stop();
}

/// Milliseconds into the day of a stamp `2026-11-02T10:00:00.123Z`.
fn ms(stamp: &Value) -> i64 {
    let at = stamp.as_str().unwrap();
    let number = |from: usize, to: usize| at[from..to].parse::<i64>().unwrap();
    ((number(11, 13) * 60 + number(14, 16)) * 60 + number(17, 19)) * 1000 + number(20, 23)
}

/// The steps come back whole: a time bar per repo with its calls, each step its own start and seconds (adding up to
/// no more than the check took), a line for every switch, and a line for every PR.
fn whole_steps(steps: &Value) {
    let list = steps["steps"].as_array().unwrap();
    let last = list.last().unwrap();
    let took = ms(&last["startedAt"]) + (last["seconds"].as_f64().unwrap() * 1000.0) as i64
        - ms(&list[0]["startedAt"]);
    let sum: f64 = list
        .iter()
        .map(|step| step["seconds"].as_f64().unwrap())
        .sum();
    assert!(
        sum * 1000.0 <= took as f64 + 1.0,
        "{sum} s of steps in {took} ms"
    );
    for pair in list.windows(2) {
        assert!(
            ms(&pair[0]["startedAt"]) <= ms(&pair[1]["startedAt"]),
            "{pair:?}"
        );
    }
    let read = &list[0];
    assert_eq!(read["atOnce"], 1);
    let repo = &read["repos"][0];
    assert_eq!(repo["name"], "orders");
    assert!(repo["error"].is_null() && repo["slow"] == false, "{repo}");
    let calls: Vec<&str> = repo["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| call["name"].as_str().unwrap())
        .collect();
    assert_eq!(calls, ["open PRs", "PRs 1–1", "main base"]);
    assert!(
        ms(&repo["start"]) <= ms(&repo["calls"][0]["start"])
            && ms(&repo["calls"][1]["end"]) <= ms(&repo["end"])
    );
    let acts: Vec<&str> = list[2]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        acts,
        [
            "Auto-rebase: nothing to move",
            "Reviews: nothing new",
            "Auto-merge: nothing new",
            "Auto-push: nothing new"
        ]
    );
    assert_eq!(list[2]["summary"], "nothing to do");
    let pr = &steps["prs"][0];
    assert_eq!(
        (pr["repo"].as_str(), pr["number"].as_u64()),
        (Some("orders"), Some(167))
    );
    let said = pr["said"][0]["text"].as_str().unwrap();
    assert!(["first look", "no change"].contains(&said), "{said}");
}

fn manual_and_check_now() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 0"#));
    s.world(&world(&[], 0));
    let server = serve(&s, INSIDE);

    // Manual: nothing checks by itself.
    quiet_for(1.0);
    assert_eq!(checks(&s), 0);
    assert!(s.gh_calls().is_empty(), "{:?}", s.gh_calls());
    let status = act(&server, "status")["status"]["watcher"].clone();
    assert_eq!(status["mode"], "manual");
    assert_eq!(status["power"], "on");

    // Check now runs one check and says what it did.
    let first = act(&server, "run");
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["message"], "nothing new");
    assert_eq!(checks(&s), 1);
    s.world(&world(&["dana"], 0));
    let second = act(&server, "run");
    assert_eq!(second["message"], "orders #167: comment from dana");
    assert_eq!(checks(&s), 2);

    // Pressed during a check, it waits for the next one: two presses, two checks.
    s.world(&world(&["dana"], 1200));
    let (one, two) = std::thread::scope(|scope| {
        let first = scope.spawn(|| act(&server, "run"));
        quiet_for(0.4);
        let second = act(&server, "run");
        (first.join().unwrap(), second)
    });
    assert_eq!(
        (one["ok"].as_bool(), two["ok"].as_bool()),
        (Some(true), Some(true))
    );
    assert_eq!(checks(&s), 4);
    quiet_for(1.0);
    assert_eq!(checks(&s), 4, "Manual goes on checking nothing");
    server.stop();
}

fn after_hours() {
    let s = Sandbox::new(PRW);
    s.config(&config(
        r#", "check_interval": 60, "after_hours_interval": 3600,
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"}"#,
    ));
    s.world(&world(&[], 0));
    let server = serve(&s, OUTSIDE);
    assert!(wait(|| checks(&s) == 1));
    // Two minutes pass at the fast clock: the hour holds.
    quiet_for(1.5);
    assert_eq!(checks(&s), 1);
    let mode = act(&server, "status")["status"]["watcher"]["mode"].clone();
    assert_eq!(mode, "after hours · every 1 h");
    server.stop();
}

fn github_unreachable() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 60"#));
    s.world(
        &json!({"answers": [{"args": [], "stderr": "error connecting to api.github.com", "code": 1}]})
            .to_string(),
    );
    let server = serve(&s, INSIDE);
    let paused = |s: &Sandbox| {
        log(s, "actions")
            .iter()
            .filter(|line| line.ends_with("paused: can't reach GitHub"))
            .count()
    };
    assert!(wait(|| paused(&s) == 1));
    quiet_for(1.5);
    assert_eq!(paused(&s), 1, "one line, not one per try");
    assert_eq!(checks(&s), 0);
    for call in s.gh_calls() {
        assert_eq!(call, ["api", "rate_limit"], "nothing but the look");
    }
    let status = act(&server, "status")["status"]["watcher"].clone();
    assert_eq!(status["paused"]["text"], "paused: can't reach GitHub");

    // It answers again: the checks go on by themselves.
    s.world(&world(&[], 0));
    assert!(wait(|| checks(&s) >= 1));
    assert!(wait(|| log(&s, "actions")
        .iter()
        .any(|line| line.ends_with("GitHub answers again"))));
    assert!(act(&server, "status")["status"]["watcher"]["paused"].is_null());
    server.stop();
}

/// Claude Code cannot be used (logged out) and its servers do not answer: the loop pauses, waiting for Claude. Once
/// they answer, even a real logout is no pause, only the Health line.
fn claude_unreachable() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 60"#));
    s.world(&world(&[], 0));
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let url = format!("http://127.0.0.1:{port}/");
    let notified = s.home().join("notified.log");
    let env = [
        ("PRW_NOW", INSIDE),
        ("PRW_TIME_SCALE", "120"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
        ("FAKE_CLAUDE_LOGGED_OUT", "1"),
        ("PRW_CLAUDE_URL", url.as_str()),
    ];
    let server = Server::start(&s, &env);
    let paused = |s: &Sandbox| {
        log(s, "actions")
            .iter()
            .filter(|line| line.ends_with("paused: can't reach Claude"))
            .count()
    };
    assert!(wait(|| paused(&s) == 1));
    assert_eq!(checks(&s), 0, "nothing is checked while Claude is away");
    let status = act(&server, "status")["status"].clone();
    assert_eq!(
        status["watcher"]["paused"]["text"],
        "paused: can't reach Claude"
    );

    // Its servers answer (a 404 is an answer): the checks go on, the logout stays Health's own line.
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    assert!(wait(|| checks(&s) >= 1));
    assert!(wait(|| log(&s, "actions")
        .iter()
        .any(|line| line.ends_with("Claude answers again"))));
    assert!(act(&server, "status")["status"]["watcher"]["paused"].is_null());
    server.stop();
}

fn shut_down_and_power_on() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 60"#));
    s.world(&world(&[], 0));
    let server = serve(&s, INSIDE);
    assert!(wait(|| checks(&s) >= 1));

    let down = s.prw(&["shutdown", "--json"]);
    assert_eq!(down.code, 0, "{}", down.err);
    assert_eq!(down.json()["status"]["watcher"]["power"], "shut down");
    assert!(wait(|| act(&server, "status")["status"]["watcher"]
        ["running"]
        == false));
    let ended = checks(&s);
    quiet_for(1.5);
    assert_eq!(checks(&s), ended, "nothing runs while shut down");

    // Also after a restart.
    server.stop();
    let server = serve(&s, INSIDE);
    quiet_for(1.5);
    assert_eq!(checks(&s), ended);
    assert_eq!(
        s.prw(&["status", "--json"]).json()["status"]["watcher"]["power"],
        "shut down"
    );
    let again = s.prw(&["reopen"]);
    assert!(again.out.contains("shut down"), "{}", again.out);

    // Power on checks at once.
    let up = s.prw(&["power-on"]);
    assert_eq!(up.code, 0, "{}", up.err);
    assert!(wait(|| checks(&s) > ended));
    server.stop();
}
