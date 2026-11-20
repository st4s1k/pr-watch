//! The check loop inside `prw serve`, part 1 end to end: `prw serve` runs as a program in the testkit's sandbox with
//! the fake gh, the clock fixed (`PRW_NOW`), time sped up (`PRW_TIME_SCALE=120`: a minute is half a second) and a
//! stand-in for the notifications (`PRW_NOTIFY_LOG`). One scenario in five worlds: the interval with its events and
//! steps, Manual with Check now, the hours, GitHub unreachable, and the power.
use crate::common;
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
    // Each world has its own sandbox and server, so they run side by side; a panic in one fails the test.
    let worlds: [fn(); 6] = [
        interval_events_steps_and_the_daily_step,
        manual_and_check_now,
        after_hours,
        github_unreachable,
        claude_unreachable,
        shut_down_and_power_on,
    ];
    std::thread::scope(|scope| {
        let running: Vec<_> = worlds.into_iter().map(|world| scope.spawn(world)).collect();
        for handle in running {
            if let Err(panic) = handle.join() {
                std::panic::resume_unwind(panic);
            }
        }
    });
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

mod errors {
    //! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the loop group, settled by running prw. One
    //! small test per behaviour of the old app; a test that fails is ignored and names the item that un-ignores it.
    use crate::common;

    use std::time::Duration;

    use common::ghworld::answer;
    use common::loopworld::{check_once, get, log, open_errors, pause, serve, world, CONFIG};
    use common::{wait, PRW};
    use serde_json::json;
    use testkit::Sandbox;

    #[test]
    fn a_drop_leaves_no_error_record_and_the_stuck_limit_never_counts_it() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        pause(&s);
        let server = serve(
            &s,
            &[("PRW_TIME_SCALE", "120"), ("PRW_CHECK_LIMIT_SECS", "3")],
        );
        assert!(wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("paused: can't reach GitHub"))));
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(
            get(&server, "/api/errors")["summary"],
            json!({"open": 0, "worst": null})
        );
        assert!(
            !log(&s, "actions")
                .iter()
                .any(|line| line.contains("stopped after")),
            "{:?}",
            log(&s, "actions")
        );
        s.world(&world(0, None));
        assert!(wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("GitHub answers again"))));
        assert_eq!(
            get(&server, "/api/errors")["summary"],
            json!({"open": 0, "worst": null}),
            "nothing left open"
        );
    }

    #[test]
    fn no_health_problem_while_paused_for_the_network() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        pause(&s);
        let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
        assert!(wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("paused: can't reach GitHub"))));
        let health = get(&server, "/api/health");
        assert_eq!(health["green"], true, "{health}");
    }

    #[test]
    fn check_now_answers_while_a_long_check_runs() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#);
        s.world(&world(3000, None));
        let server = serve(&s, &[("PRW_CHECK_NOW_ANSWER_SECS", "1")]);
        let said = server
            .api("POST", "/api/action", &json!({"action": "run"}))
            .json();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(
            said["message"], "Check still running: its result shows in Recent",
            "{said}"
        );
        assert!(
            wait(|| log(&s, "actions")
                .iter()
                .any(|line| line.contains(" check: "))),
            "{:?}",
            log(&s, "actions")
        );
    }

    #[test]
    fn a_stuck_check_ends_the_commands_it_started() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#);
        s.world(&world(3000, None));
        let server = serve(&s, &[("PRW_CHECK_LIMIT_SECS", "1")]);
        let said = server
            .api("POST", "/api/action", &json!({"action": "run"}))
            .json();
        assert!(
            said["message"].as_str().unwrap().contains("stopped after"),
            "{said}"
        );
        std::thread::sleep(Duration::from_secs(5));
        let read = s
            .gh_calls()
            .iter()
            .filter(|call| call.contains(&"graphql".to_string()))
            .count();
        assert_eq!(
            read,
            0,
            "the check went on after its limit: {:?}",
            s.gh_calls()
        );
    }

    #[test]
    fn a_failing_step_is_logged_once_in_half_an_hour() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&world(0, Some("HTTP 502: Bad Gateway")));
        let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
        assert!(wait(|| log(&s, "actions")
            .iter()
            .filter(|line| line.contains(" check: "))
            .count()
            >= 6));
        let failing: Vec<String> = log(&s, "actions")
            .into_iter()
            .filter(|line| line.contains("orders") && line.contains("502"))
            .collect();
        assert_eq!(
            failing.len(),
            1,
            "one line, not one per check, not none: {:?}",
            log(&s, "actions")
        );
        server.stop();
    }

    #[test]
    fn ask_for_reviewers_that_gets_no_answer_goes_to_the_errors_panel() {
        use common::ghworld::{mine, open_prs_with, ticket_session};
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        // PR Watch's session worked on the ticket: its PR asks one reviewer
        ticket_session(&s, "ORD-5");
        let reviewer = json!({"author": {"__typename": "User", "login": "ann"}});
        let search = answer(
            &["api", "graphql"],
            &["is:pr is:merged"],
            json!({"data": {"search": {"nodes": [
        {"author": {"login": "carl"}, "reviews": {"nodes": [reviewer]}}]}}})
            .to_string(),
        );
        let post = json!({"args": ["api", "-X", "POST"], "has": ["requested_reviewers"], "stderr": "HTTP 502: Bad Gateway", "code": 1});
        open_prs_with(
            &s,
            &[mine(
                167,
                ("h167", common::gitworld::BRANCH, "main"),
                "clean",
            )],
            vec![search, post],
        );
        check_once(&s);
        assert!(
            log(&s, "actions")
                .iter()
                .any(|line| line.contains("no reviewer asked")),
            "{:?}",
            log(&s, "actions")
        );
        let errors = open_errors(&s);
        assert_eq!(errors.len(), 1, "the Errors panel is told: {errors:?}");
    }

    #[test]
    fn a_rogue_session_is_in_the_errors_panel_at_each_check() {
        use common::ghworld::open_prs;
        let w = common::World::new(CONFIG);
        open_prs(&w.s, &[]);
        assert_eq!(w.s.prw(&["host", "rogue1", "--", "claude"]).code, 0);
        assert!(
            w.s.prw(&["health"]).out.contains("rogue1"),
            "the rogue is real: Health names it"
        );
        check_once(&w.s);
        check_once(&w.s);
        let errors = open_errors(&w.s);
        assert!(
            errors
                .iter()
                .any(|one| one["message"].to_string().to_lowercase().contains("rogue")),
            "{errors:?}"
        );
    }

    #[test]
    fn claude_missing_while_background_reviews_are_wanted_is_in_the_errors_panel() {
        use common::ghworld::open_prs;
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_review": {"on": true}}"#);
        // a machine without Claude Code: not in the sandbox, and not on the real PATH behind it
        s.remove("claude");
        open_prs(&s, &[]);
        let path = format!("{}:/usr/bin:/bin", s.bin().display());
        let run = s.prw_with(&[("PATH", &path)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let errors = open_errors(&s);
        assert!(
            errors
                .iter()
                .any(|one| one["message"].to_string().contains("Claude Code")),
            "{errors:?}"
        );
        // it is installed: the record closes
        s.install("fake-tty", "claude");
        check_once(&s);
        assert!(open_errors(&s).is_empty(), "works again");
    }
}
mod mainred {
    //! Parity of the old app's mainred (bin/mainred/): main's own CI is read for every repo at each check and kept with the
    //! repo (`repos[].mainCi`, the dot before its name), and a repo's main going red, and green again, is told once each.
    //! One scenario through `prw serve` with the fake gh and the stand-in for notifications: green (a first sight tells
    //! nothing), red, red again, a read that fails, green again.
    use crate::common;

    use common::ghworld::{answer, open_prs_with};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use common::loopworld::{get, lines, serve};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#;
    const COMMIT: &str = "abc1234def5678abc1234def5678abc1234def56";
    const RED_AT: &str = "2026-11-02T09:22:00Z";
    const DETAILS: &str = "https://github.com/acme/orders/actions/runs/7/job/8";

    fn run(name: &str, conclusion: &str, completed: &str) -> Value {
        json!({"name": name, "status": "completed", "conclusion": conclusion, "url": DETAILS, "sha": COMMIT,
        "started": "2026-11-02T09:10:00Z", "completed": completed})
    }

    /// The fake gh's world: main's check runs as the read's `--jq` gives them.
    fn main_is(s: &Sandbox, runs: Vec<Value>) {
        let read = answer(
            &[
                "api",
                "repos/acme/orders/commits/main/check-runs?per_page=100",
            ],
            &[],
            Value::Array(runs).to_string(),
        );
        open_prs_with(s, &[], vec![read]);
    }

    fn main_unread(s: &Sandbox) {
        let read = json!({"args": ["api", "repos/acme/orders/commits/main/check-runs?per_page=100"],
        "stderr": "HTTP 502", "code": 1});
        open_prs_with(s, &[], vec![read]);
    }

    fn check(server: &common::server::Server) {
        let done = server
            .api("POST", "/api/action", &json!({"action": "run"}))
            .json();
        assert_eq!(done["ok"], true, "{done}");
    }

    fn notified(s: &Sandbox) -> Vec<Value> {
        lines(s.home().join("notified.log"))
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn dot(server: &common::server::Server) -> Value {
        get(server, "/api/status")["repos"][0]["mainCi"].clone()
    }

    #[test]
    fn main_going_red_and_green_again_is_told_once_each_and_the_dot_follows() {
        // old app: mainred. Test from the item: fake gh with main green, red, then green.
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        main_is(&s, vec![run("build (ubuntu-latest)", "success", RED_AT)]);
        let server = serve(&s, &[]);

        // The first sight of a repo's main tells nothing, green or red; the dot has it.
        check(&server);
        assert!(notified(&s).is_empty(), "{:?}", notified(&s));
        let green = dot(&server);
        assert_eq!(green["state"], "green", "{green}");
        assert_eq!(green["sha"], "abc1234");
        assert_eq!(green["commit"], COMMIT);
        assert_eq!(green["readAt"], "2026-11-02T10:00:00Z");
        assert!(
            green["redSince"].is_null() && green["error"].is_null(),
            "{green}"
        );

        // Main goes red: one notification, the failing check and when, a click opens the check.
        main_is(
            &s,
            vec![
                run("lint", "success", "2026-11-02T09:20:00Z"),
                run("build (ubuntu-latest)", "failure", RED_AT),
                run("Stale main", "failure", "2026-11-02T09:30:00Z"),
                run("dependabot", "failure", "2026-11-02T09:31:00Z"),
            ],
        );
        check(&server);
        let told = notified(&s);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(
            told[0],
            json!({"title": "PR Watch", "message": "build (ubuntu-latest) failed on main at 09:22", "card": "",
            "subtitle": "orders: main went red", "url": DETAILS, "group": "pr-watch-main-orders"})
        );
        let red = dot(&server);
        assert_eq!(red["state"], "red", "{red}");
        assert_eq!(red["redSince"], RED_AT);
        assert_eq!(
            red["failing"],
            json!([{"name": "build (ubuntu-latest)", "url": DETAILS, "at": RED_AT}])
        );

        // Red again, also while a check runs again: no second notification.
        check(&server);
        assert_eq!(notified(&s).len(), 1);

        // A read that fails keeps the last state and says so; nothing is told.
        main_unread(&s);
        check(&server);
        let kept = dot(&server);
        assert_eq!(kept["state"], "red", "{kept}");
        assert_eq!(kept["redSince"], RED_AT);
        assert!(kept["error"].as_str().unwrap().contains("502"), "{kept}");
        assert!(!kept["failedAt"].is_null(), "{kept}");
        assert_eq!(notified(&s).len(), 1);

        // Green again: one notification that replaces the red one, how long it was red, a click opens main's commits.
        main_is(
            &s,
            vec![run(
                "build (ubuntu-latest)",
                "success",
                "2026-11-02T09:55:00Z",
            )],
        );
        check(&server);
        let told = notified(&s);
        assert_eq!(told.len(), 2, "{told:?}");
        assert_eq!(
            told[1],
            json!({"title": "PR Watch", "message": "red for 38 min", "card": "",
            "subtitle": "orders: main is green again",
            "url": "https://github.com/acme/orders/commits/main", "group": "pr-watch-main-orders"})
        );
        let back = dot(&server);
        assert_eq!(back["state"], "green", "{back}");
        assert!(
            back["redSince"].is_null() && back["error"].is_null(),
            "{back}"
        );

        // Green once more: nothing new.
        check(&server);
        assert_eq!(notified(&s).len(), 2);
        server.stop();
    }
}
mod page {
    //! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the fields of the page.
    use crate::common;

    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    use common::loopworld::{check_once, get, serve, world, CONFIG};

    #[test]
    fn the_status_gives_the_time_of_the_last_try_of_the_page_s_own_health() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&world(0, Some("HTTP 502: Bad Gateway")));
        check_once(&s);
        let server = serve(&s, &[]);
        let github = get(&server, "/api/status")["github"].clone();
        assert!(github["triedAt"].is_string(), "{github}");
    }

    #[test]
    fn raising_the_workers_past_four_asks_first_and_says_what_a_review_cost() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_review": {"on": true, "at_once": {"prs": 4, "mine": 1}}}"#);
        let server = serve(&s, &[]);
        let asked = server
            .api(
                "POST",
                "/api/action",
                &json!({"action": "at-once", "queue": "prs", "n": 5}),
            )
            .json();
        assert_eq!(asked["ok"], false, "{asked}");
        assert!(asked["ask"]["costs"].is_array(), "{asked}");
    }

    #[test]
    fn a_time_field_takes_a_number_typed_in_minutes() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = serve(&s, &[]);
        let page = server.page("/settings/checking");
        assert_eq!(page.code, 200);
        let before = page
            .body
            .split("name=\"check_interval\"")
            .next()
            .unwrap_or_default();
        let tag = &before[before.rfind('<').unwrap_or(0)..];
        assert!(tag.starts_with("<input"), "a fixed list, no typing: {tag}");
    }

    #[test]
    fn the_repo_s_own_rule_is_a_row_of_the_rules_list() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}]}"#);
        let server = serve(&s, &[]);
        let page = server.page("/settings/repos").body;
        let rules = page
            .split("id=\"rules-box\"")
            .nth(1)
            .and_then(|rest| rest.split("rule-blank").next())
            .unwrap_or_default();
        assert!(
            rules.contains("Auto review"),
            "no built-in row for orders in the rules list"
        );
    }

    #[test]
    fn no_settings_page_has_a_launch_agent_label_field() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = serve(&s, &[]);
        for key in [
            "general",
            "github",
            "checking",
            "automation",
            "reviews",
            "usage",
            "mine",
            "tickets",
            "repos",
            "jira",
            "updates",
            "claude",
            "phone",
            "advanced",
        ] {
            let page = server.page(&format!("/settings/{key}"));
            assert!(
                !page.body.contains("data-name=\"label\""),
                "{key} has a label field"
            );
        }
    }

    #[test]
    fn a_health_line_has_its_owner_and_rule_and_an_old_error_its_time() {
        use crate::errors::errors_health::health_world;
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&health_world(
            (1, "HTTP 401: Bad credentials"),
            (0, "acme/orders\n"),
        ));
        assert!(s.prw(&["health"]).out.contains("· you · login"));
        s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
        let at = |now: &str, words: &[&str]| s.prw_with(&[("PRW_NOW", now)], "", words);
        at(
            "2026-11-02T10:00:00Z",
            &["report", "The push failed: no write access"],
        );
        let early = at("2026-11-02T10:30:00Z", &["health"]);
        assert_eq!(
            early.out, "PR Watch: green\n",
            "under an hour old: not yet a problem"
        );
        at(
            "2026-11-02T11:10:00Z",
            &["report", "The push failed: no write access"],
        );
        let late = at("2026-11-02T11:15:00Z", &["health"]);
        assert_eq!(late.code, 1, "not green is exit 1");
        assert!(
            late.out.contains("since 10:00 UTC") && late.out.contains("· app · error"),
            "{}",
            late.out
        );
    }

    #[test]
    fn a_config_that_does_not_parse_leaves_the_running_app_on_the_last_good_one() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = serve(&s, &[]);
        let repos = |server: &Server| {
            get(server, "/api/status")["repos"]
                .as_array()
                .map_or(0, Vec::len)
        };
        assert_eq!(repos(&server), 1);
        std::fs::write(s.state().join("config.json"), "{").unwrap();
        assert_eq!(
            repos(&server),
            1,
            "still the repo it knew: {}",
            get(&server, "/api/status")
        );
    }
}
mod refs {
    //! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the reference repos, the state folder, updates and skill edits.
    use crate::common;

    use common::gitworld::git_in;
    use common::{wait, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use common::loopworld::{get, lines, open_errors, serve, CONFIG};

    fn refs_config(folder: &std::path::Path) -> String {
        json!({"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
        "reference_repos": [folder]})
    .to_string()
    }

    #[test]
    fn a_failed_reference_fetch_is_in_the_errors_panel_and_its_recovery_is_told() {
        let s = Sandbox::new(PRW);
        let remote = common::gitworld::remote(&s);
        let gone = s.home().join("gone");
        s.config(&refs_config(&gone));
        let server = serve(&s, &[]);
        server.api("POST", "/api/refs/fetch", &json!({}));
        let kept = std::fs::read_to_string(s.state().join("refs.json")).unwrap_or_default();
        assert!(
            kept.contains("folder not found"),
            "the fetch failed and is recorded: {kept}"
        );
        let errors = open_errors(&s);
        assert_eq!(
            errors.len(),
            1,
            "the failure is in the Errors panel: {errors:?}"
        );
        s.config(&refs_config(&remote.teammate));
        server.api("POST", "/api/refs/fetch", &json!({}));
        assert!(
            open_errors(&s).is_empty(),
            "it works again, so the record closes"
        );
    }

    #[test]
    fn two_syncs_of_the_reference_repos_never_run_at_once() {
        use std::os::unix::fs::PermissionsExt;
        let s = Sandbox::new(PRW);
        let remote = common::gitworld::remote(&s);
        s.config(&refs_config(&remote.teammate));
        let trace = s.home().join("git-trace.log");
        let script = format!("#!/bin/sh\necho \"start $1\" >> {t}\nsleep 0.2\n/usr/bin/git \"$@\"\ncode=$?\necho \"end $1\" >> {t}\nexit $code\n", t = trace.display());
        let wrapper = s.bin().join("git");
        std::fs::write(&wrapper, script).unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let server = serve(&s, &[]);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| server.api("POST", "/api/refs/fetch", &json!({})));
            }
        });
        let (mut open, mut most) = (0, 0);
        // the git commands of the sync only: the program's own (its version, its remote) are not its
        for line in lines(trace).iter().filter(|line| {
            ["rev-parse", "ls-remote", "fetch"]
                .iter()
                .any(|word| line.ends_with(word))
        }) {
            open += if line.starts_with("start") { 1 } else { -1 };
            most = most.max(open);
        }
        assert_eq!(most, 1, "git commands of two syncs ran side by side");
    }

    /// The files under `dir`, relative, with "/" between folders.
    fn files_under(dir: &std::path::Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(path) = todo.pop() {
            for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                let file = entry.path();
                if file.is_dir() {
                    todo.push(file);
                } else {
                    found.push(
                        file.strip_prefix(dir)
                            .unwrap()
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
        // the plugin folder is the installer's, not a file a run of prw leaves
        found.retain(|file| !file.starts_with("session-skills/"));
        found.sort();
        found
    }

    /// `pattern` with `*` for any run of characters.
    fn wild(pattern: &str, text: &str) -> bool {
        match pattern.split_once('*') {
            None => pattern == text,
            Some((head, rest)) => text
                .strip_prefix(head)
                .is_some_and(|tail| (0..=tail.len()).any(|at| wild(rest, &tail[at..]))),
        }
    }

    /// True when a row of `prw paths` (`<name>` is any text; "a, b" is two paths; a trailing "/" is a folder) names `file`.
    fn listed(row: &str, file: &str) -> bool {
        row.split(", ").any(|path| {
            let (folder, path) = (path.ends_with('/'), path.trim_end_matches('/'));
            let (mut wanted, mut have) = (path.split('/'), file.split('/'));
            let pattern = |part: &str| {
                part.split('<')
                    .map(|piece| piece.split_once('>').map_or(piece, |(_, after)| after))
                    .collect::<Vec<_>>()
                    .join("*")
            };
            let same = wanted
                .by_ref()
                .all(|part| have.next().is_some_and(|name| wild(&pattern(part), name)));
            same && (folder || have.next().is_none())
        })
    }

    #[test]
    fn every_path_prw_leaves_in_the_state_folder_is_in_the_table() {
        use common::chatworld::{open_started, serve_at};
        use common::ticketworld::{post, setup, ticket, T0};
        let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
        let server = serve_at(&w, "tab", T0);
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
            true
        );
        open_started(&server, "Ticket", json!({"key": "API-5121"}));
        assert!(wait(|| w.sessions().len() >= 2));
        server.stop();
        let table = w.s.prw(&["paths", "--json"]).json();
        let rows: Vec<String> = table["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["path"].as_str().unwrap().to_string())
            .collect();
        let missing: Vec<String> = files_under(&w.s.state())
            .into_iter()
            .filter(|file| !rows.iter().any(|row| listed(row, file)))
            .collect();
        assert!(missing.is_empty(), "paths the table lacks: {missing:?}");
    }

    fn releases(tags: &[&str]) -> String {
        // an update is a release with its app archive and the archive's checksum attached
        let asset =
            |name: String| json!({"name": name, "browser_download_url": "https://example.test/a"});
        let entry = |tag: &&str| {
            json!({"tag_name": tag, "draft": false, "prerelease": false, "published_at": "2026-10-30T10:00:00Z",
        "body": "### News", "html_url": format!("https://example.test/{tag}"),
        "assets": [asset(format!("PR-Watch-{tag}.zip")), asset(format!("PR-Watch-{tag}.zip.sha256"))]})
        };
        let list: Vec<Value> = tags.iter().map(entry).collect();
        json!({"answers": [{"args": ["api", "repos/acme/pr-watch/releases?per_page=30"], "stdout": json!(list).to_string()}]}).to_string()
    }

    #[test]
    fn a_release_published_minutes_after_the_last_look_is_found_by_a_quick_look() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let app = s
            .root()
            .join("Apps/PR Watch.app/Contents/Resources/pr-watch");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("VERSION"), "v1.0.0").unwrap();
        std::fs::write(app.join("UPSTREAM"), "github.com/acme/pr-watch").unwrap();
        std::fs::write(
            app.join("CHANGELOG.md"),
            "# Changelog\n\n## v1.0.0 · 2026-10-20\n\n### The first\n\n- **Added** It starts.\n",
        )
        .unwrap();
        s.world(&releases(&["v1.0.0"]));
        let place = app.to_string_lossy().into_owned();
        let server = serve(
            &s,
            &[
                ("PRW_RELEASE_DIR", place.as_str()),
                ("PRW_UPDATE_TICK", "on"),
                // five minutes of the quick look take 2.5 s
                ("PRW_TIME_SCALE", "120"),
            ],
        );
        let looks = |s: &Sandbox| {
            s.gh_calls()
                .iter()
                .filter(|call| call.iter().any(|word| word.contains("releases")))
                .count()
        };
        assert!(wait(|| looks(&s) >= 1), "a look at the start");
        s.world(&releases(&["v1.1.0", "v1.0.0"]));
        let found = || get(&server, "/api/status")["update"]["newVersion"] == "v1.1.0";
        assert!(
            wait(found),
            "the quick look found it: {}",
            get(&server, "/api/status")["update"]
        );
    }

    #[test]
    fn a_checkout_keeps_a_copy_of_the_skill_files_you_edited_before_the_release_replaces_them() {
        let s = Sandbox::new(PRW);
        let remote = testkit::git_remote(s.root());
        let seed = s.root().join("seed");
        let skill = |dir: &std::path::Path, text: &str| {
            std::fs::create_dir_all(dir.join("skills/pr-fix")).unwrap();
            std::fs::write(dir.join("skills/pr-fix/SKILL.md"), text).unwrap();
        };
        std::fs::create_dir_all(&seed).unwrap();
        git_in(&seed, &["init", "--quiet", "-b", "main"]);
        git_in(
            &seed,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        let log =
            "# Changelog\n\n## v1.0.0 · 2026-10-20\n\n### The first\n\n- **Added** It starts.\n";
        std::fs::write(seed.join("CHANGELOG.md"), log).unwrap();
        skill(&seed, "release one\n");
        git_in(&seed, &["add", "."]);
        git_in(&seed, &["commit", "--quiet", "-m", "first"]);
        git_in(&seed, &["tag", "v1.0.0"]);
        git_in(&seed, &["push", "--quiet", "origin", "main", "--tags"]);
        let copy = s.root().join("copy");
        git_in(
            s.root(),
            &[
                "clone",
                "--quiet",
                remote.to_str().unwrap(),
                copy.to_str().unwrap(),
            ],
        );
        skill(&seed, "release two\n");
        // the second release is cut after the split: an index, and a file for each release
        std::fs::create_dir_all(seed.join("changelog")).unwrap();
        std::fs::write(
            seed.join("changelog/v1.1.0.md"),
            "## v1.1.0 · 2026-10-30\n\n### More\n\n- **Added** More.\n",
        )
        .unwrap();
        std::fs::write(seed.join("changelog/v1.0.0.md"), &log[13..]).unwrap();
        std::fs::write(
            seed.join("CHANGELOG.md"),
            "# Changelog\n\n## 2026-10\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-10-30 · More\n- [v1.0.0](changelog/v1.0.0.md) · 2026-10-20 · The first\n",
        )
        .unwrap();
        git_in(&seed, &["add", "."]);
        git_in(&seed, &["commit", "--quiet", "-am", "second"]);
        git_in(&seed, &["tag", "v1.1.0"]);
        git_in(&seed, &["push", "--quiet", "origin", "main", "--tags"]);
        skill(&copy, "my own words\n");

        let place = copy.to_string_lossy().into_owned();
        let env = [("PRW_RELEASE_DIR", place.as_str())];
        let seen = s.prw_with(&env, "", &["update", "check", "--json"]).json();
        let titles: Vec<&str> = seen["update"]["changes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|one| one["title"].as_str())
            .collect();
        assert_eq!(
            titles,
            ["v1.1.0"],
            "the notes of the new release, read from its file at its tag: {seen}"
        );
        let done = s.prw_with(&env, "", &["update", "apply", "--json"]).json();
        assert_eq!(done["ok"], true, "{done}");
        assert_eq!(
            std::fs::read_to_string(copy.join("skills/pr-fix/SKILL.md")).unwrap(),
            "release two\n"
        );
        let kept = files_under(&s.state().join("skill-edits"));
        assert!(
            kept.iter().any(|file| std::fs::read_to_string(
                s.state().join("skill-edits").join(file)
            )
            .is_ok_and(|text| text == "my own words\n")),
            "{kept:?}"
        );
    }
}
mod sessions {
    //! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the sessions, the chat, new tickets and the phone.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::node;
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use common::loopworld::{check_once, get, log, serve, CONFIG};

    #[test]
    fn a_session_is_exported_as_the_turns_of_its_claude_log() {
        let w = common::World::new(
            r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#,
        );
        let folder = w.folder("orders-121");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "API-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        let id = w.start("a", "fix", &flags)["id"]
            .as_str()
            .unwrap()
            .to_string();
        let claude = w.session(&id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let entry = common::log_entry;
        let tool =
            |name: &str, input: Value| json!([{"type": "tool_use", "name": name, "input": input}]);
        let long = (1..=9)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        let result = json!([{"type": "tool_result", "content": [{"type": "text", "text": long}]}]);
        let mut aside = entry("assistant", json!("a side chain, left out"));
        aside["isSidechain"] = json!(true);
        w.plant_log(
            &claude,
            &[
                entry("user", json!("Fix the thing")),
                entry(
                    "assistant",
                    tool(
                        "Bash",
                        json!({"command": "git status", "description": "Look at the tree"}),
                    ),
                ),
                entry("user", result),
                aside,
                entry(
                    "assistant",
                    tool("Read", json!({"file_path": "src/lib.rs"})),
                ),
                entry(
                    "assistant",
                    json!([{"type": "text", "text": "It is fixed."}]),
                ),
                entry("user", json!("Thanks")),
            ],
        );
        let (args, log) = (w.log("page-args"), w.log("page"));
        let server = Server::start(&w.s, &common::tag_env(&args, &log));
        let ask = json!({"repo": "orders", "pr": 121, "session": id});
        let exported = server.api("POST", "/api/terminal/export", &ask);
        assert_eq!(exported.code, 200, "{}", exported.body);
        let said = exported.json();
        assert!(
            said["message"]
                .as_str()
                .unwrap()
                .starts_with(&format!("Saved {id}-")),
            "{said}"
        );
        let path = said["path"].as_str().unwrap();
        assert!(
            path.contains("/exports/") && path.ends_with(".md"),
            "{path}"
        );
        let md = std::fs::read_to_string(path).unwrap();
        // the facts, then the turns in order: PR Watch's prompt, Claude (its calls and results are one turn), you
        let order = [
            "# Fix session: orders #121",
            "https://github.com/acme/orders/pull/121",
            "## pr-watch",
            "Fix the thing",
            "## Claude",
            "**Command**: Look at the tree",
            "```sh\ngit status\n```",
            "**Result**",
            "line 6\n```",
            "_… 3 more lines_",
            "**Read** `src/lib.rs`",
            "It is fixed.",
            "## You",
            "Thanks",
        ];
        let mut from = 0;
        for part in order {
            let at = md[from..]
                .find(part)
                .unwrap_or_else(|| panic!("{part:?} is missing or out of order in:\n{md}"));
            from += at + part.len();
        }
        assert!(
            !md.contains("line 7") && !md.contains("a side chain"),
            "{md}"
        );
        assert_eq!(md.matches("## Claude").count(), 1, "one turn: {md}");
        // an earlier export stays; the file is shown on the computer itself
        let shown = w.s.open_calls();
        assert!(
            shown
                .iter()
                .any(|call| call["what"] == "reveal" && call["path"] == path),
            "{shown:?}"
        );
        // a session Claude Code has no log of has nothing to export
        std::fs::remove_dir_all(w.s.home().join(".claude/projects")).unwrap();
        let none = server.api("POST", "/api/terminal/export", &ask);
        assert_eq!(none.code, 404, "{}", none.body);
        assert!(none.body.contains("nothing to export"), "{}", none.body);
    }

    #[test]
    fn a_card_names_the_opener_by_display_name() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        common::ghworld::open_prs(&s, &[(201, node(201, "ann", "Fix a thing", json!({})))]);
        check_once(&s);
        let server = serve(&s, &[]);
        let card = get(&server, "/api/status")["repos"][0]["prs"][0].clone();
        assert_eq!(card["author"], "ann");
        assert_eq!(card["authorName"], "Name of ann", "{card}");
    }

    #[test]
    fn a_card_gives_the_time_its_pr_was_opened_beside_its_last_activity() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let opened = json!({"createdAt": "2026-11-03T08:00:00Z"});
        common::ghworld::open_prs(&s, &[(201, node(201, "ann", "Fix a thing", opened))]);
        check_once(&s);
        let server = serve(&s, &[]);
        let card = get(&server, "/api/status")["repos"][0]["prs"][0].clone();
        assert_eq!(card["createdAt"], "2026-11-03T08:00:00Z", "{card}");
        assert!(
            card["activeAt"].is_string(),
            "its last activity stays: {card}"
        );
    }

    #[test]
    fn a_message_keeps_the_files_sent_with_it_where_the_session_can_read_them() {
        use common::chatworld::{open, serve_at};
        use common::ticketworld::{post, setup, ticket, T0};
        let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
        let server = serve_at(&w, "att", T0);
        let id = open(&server, "New ticket", json!({"about": "a retry flag"}));
        // base64 of "hello log", of "start\nTOKEN=Zx81QpLm92Ab\nend" and of a PNG header with a secret-looking word
        let files = json!([{"name": "run.log", "b64": "aGVsbG8gbG9n"},
        {"name": "server.log", "b64": "c3RhcnQKVE9LRU49Wng4MVFwTG05MkFiCmVuZA=="},
        {"name": "shot.png", "b64": "iVBORw0KGgpUT0tFTj1aeDgxUXBMbTkyQWI="}]);
        let texts = json!([{"name": "Jira comments", "text": "long text"}]);
        let sent = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "see the log", "files": files, "texts": texts}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        let mine = sent["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["who"] == "you")
            .unwrap()
            .clone();
        let kept = mine["fields"]["attachments"].as_array().unwrap().clone();
        let names: Vec<&str> = kept.iter().filter_map(|one| one["name"].as_str()).collect();
        assert_eq!(
            names,
            ["Jira comments", "run.log", "server.log", "shot.png"],
            "{mine}"
        );
        let read = |at: usize| std::fs::read(kept[at]["path"].as_str().unwrap()).unwrap();
        let place = format!("chats/{id}/attach/{}", mine["n"]);
        assert!(
            kept[0]["path"]
                .as_str()
                .unwrap()
                .ends_with(&format!("{place}.txt")),
            "{mine}"
        );
        assert!(
            kept[1]["path"]
                .as_str()
                .unwrap()
                .ends_with(&format!("{place}.log")),
            "{mine}"
        );
        assert!(
            kept[2]["path"]
                .as_str()
                .unwrap()
                .ends_with(&format!("{place}-2.log")),
            "{mine}"
        );
        assert_eq!(read(0), b"long text");
        assert_eq!(read(1), b"hello log");
        // a secret is cut from a text file, and a picture stays as it came
        let cut = String::from_utf8(read(2)).unwrap();
        assert!(
            cut.starts_with("start\n") && cut.ends_with("\nend") && !cut.contains("Zx81QpLm92Ab"),
            "{cut}"
        );
        assert_eq!(read(3), b"\x89PNG\r\n\x1a\nTOKEN=Zx81QpLm92Ab");
        let said = sent["messages"].to_string();
        assert_eq!(
            said.matches("Cut from what the session reads").count(),
            1,
            "{said}"
        );
        // the session is told each file by its name and where it is
        let told = |text: &str| {
            w.log("att").exists()
                && std::fs::read_to_string(w.log("att"))
                    .unwrap()
                    .contains(text)
        };
        for one in &kept {
            let line = format!(
                "[{}: {}]",
                one["name"].as_str().unwrap(),
                one["path"].as_str().unwrap()
            );
            assert!(
                common::wait(|| told(&line)),
                "the session was not told {line}"
            );
        }
    }

    #[test]
    fn your_own_claude_sessions_are_listed_with_their_folder_and_name() {
        let w = common::World::new(CONFIG);
        let folder = w.folder("orders-121");
        let listed = w.s.home().join(".claude/sessions");
        std::fs::create_dir_all(&listed).unwrap();
        // a live process (this test's own) for the session of yours; PR Watch's own session, a headless run and a process
        // that is gone are not yours
        let pid = std::process::id();
        let file = |pid: u32, session: &str, name: &str, more: Value| {
            let mut one = json!({"pid": pid, "sessionId": session, "name": name, "cwd": folder,
            "status": "idle", "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
            one.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            std::fs::write(
                listed.join(format!("{pid}-{session}.json")),
                one.to_string(),
            )
            .unwrap();
        };
        file(pid, "abc-1", "API-5121 void flag", json!({}));
        file(
            pid,
            "abc-2",
            "a headless run",
            json!({"entrypoint": "sdk-cli"}),
        );
        file(4_000_000, "abc-3", "a process that is gone", json!({}));
        let started = w.start(
            "a",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "121",
                "--ticket",
                "API-1",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        let own = w.session(started["id"].as_str().unwrap()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        file(pid, &own, "PR Watch's own session", json!({}));
        let server = serve(&w.s, &[]);
        let sheet = server
            .get(&format!("/api/sessions?t={}", server.token))
            .json();
        let yours: Vec<&Value> = sheet["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["kind"] == "yours")
            .collect();
        assert_eq!(yours.len(), 1, "only the session you opened: {sheet}");
        let row = yours[0];
        assert_eq!(row["job"], "your session", "{row}");
        assert_eq!(row["session"], "abc-1", "{row}");
        let shown = row["own"].as_str().unwrap();
        assert!(
            shown.contains("API-5121 void flag") && shown.contains("orders-121"),
            "{shown}"
        );
        assert_eq!(row["state"], "open", "idle: it waits for you");
        assert_eq!(
            sheet["live"], 1,
            "your session is not one of PR Watch's: {sheet}"
        );
    }

    /// A New ticket chat with a complete draft: its id and the draft's version.
    fn drafted(w: &common::World, server: &Server) -> (String, Value) {
        use common::chatworld::{get as read, open};
        let id = open(server, "New ticket", json!({"about": "retry"}));
        let session = session_id(Kind::Chat, &id, "", "");
        let fields = [
            "ticket-draft",
            &id,
            "set",
            "type=Task",
            "project=api",
            "summary=Add the retry flag",
            "customfield_10300=1 (Orders)",
        ];
        let body = [
            "ticket-draft",
            &id,
            "body",
            "# Add the retry flag\n\nStop after three tries.\n",
        ];
        for words in [&fields[..], &body[..]] {
            assert_eq!(common::ticketworld::say(w, (session, "act"), words).code, 0);
        }
        let draft = read(server, &format!("/api/newticket/draft?chat={id}"));
        (id, draft["version"].clone())
    }

    #[test]
    fn presses_of_create_at_the_same_moment_send_one_create() {
        use common::chatworld::{jira_with_create, serve_at, story};
        use common::ticketworld::{post, world_of, T0};
        let jira = jira_with_create(&[story("API-5121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        common::ticketworld::check(&w, T0);
        let before = jira.writes().len();
        let server = serve_at(&w, "act", T0);
        let (id, version) = drafted(&w, &server);
        let body = json!({"chat": id, "version": version, "anyway": true});
        std::thread::scope(|scope| {
            let presses: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| post(&server, "/api/newticket/create", &body)))
                .collect();
            presses.into_iter().for_each(|press| drop(press.join()));
        });
        assert_eq!(jira.writes().len(), before + 1, "{:?}", jira.writes());
    }

    #[test]
    fn a_ticket_made_by_the_new_ticket_chat_is_never_planned_by_itself() {
        use common::chatworld::{jira_with_create, serve_at, story};
        use common::ticketworld::{check, check_with, post, save_tickets, world_of, T0};
        let jira = jira_with_create(&[
            story("API-5121", "Add the void flag to orders"),
            story("API-5300", "Add the retry flag"),
        ]);
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let _remote = common::gitworld::remote(&w.s);
        check(&w, T0);
        let server = serve_at(&w, "act", T0);
        let (id, version) = drafted(&w, &server);
        let made = post(
            &server,
            "/api/newticket/create",
            &json!({"chat": id, "version": version, "anyway": true}),
        );
        assert_eq!(made["ok"], true, "{made}");
        server.stop();
        save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 2}), None);
        check_with(&w, "2026-11-02T09:01:00Z", "auto");
        assert!(
            w.session(session_id(Kind::Plan, "API-5121", "orders", ""))
                .is_some(),
            "the other story is planned by itself"
        );
        assert!(
            w.session(session_id(Kind::Plan, "API-5300", "orders", ""))
                .is_none(),
            "the ticket the chat made is not"
        );
    }

    #[test]
    fn the_phone_switch_is_written_to_the_settings_log() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let network = s.state().join("network.json");
        std::fs::write(
            &network,
            r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
        )
        .unwrap();
        let net = network.to_string_lossy().into_owned();
        let server = serve(
            &s,
            &[
                ("PRW_NETWORK", net.as_str()),
                ("PRW_PHONE_CLIENTS", "::1/128"),
                ("PRW_PHONE_EVERY", "0.2"),
            ],
        );
        assert_eq!(
            server.api("POST", "/api/phone", &json!({"on": true})).code,
            200
        );
        assert_eq!(
            server.api("POST", "/api/phone", &json!({"on": false})).code,
            200
        );
        let written = log(&s, "settings");
        assert!(
            written.iter().any(|line| line.contains("phone access on")),
            "{written:?}"
        );
        assert!(
            written.iter().any(|line| line.contains("phone access off")),
            "{written:?}"
        );
    }
}

mod phone_switch {
    //! The phone's switch against the server's own follow loop: the loop checks the switch and the network every few
    //! seconds, from the server's first moment, and a press of the switch lands between two of its steps.
    use crate::common;

    use std::fs;
    use std::net::TcpStream;

    use common::server::{stops_listening, Server};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    /// On gives a listener and off leaves none, however the press falls among the loop's checks: the loop runs without
    /// a pause here, so each of the presses meets a check that read the switch before it.
    #[test]
    fn a_press_of_the_phone_switch_holds_against_a_check_that_read_the_switch_before_it() {
        let s = Sandbox::new(PRW);
        let network = s.state().join("network.json");
        fs::write(
            &network,
            r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
        )
        .unwrap();
        let net = network.to_string_lossy().into_owned();
        let server = Server::start(
            &s,
            &[("PRW_NETWORK", net.as_str()), ("PRW_PHONE_EVERY", "0.001")],
        );
        let to = format!("[::1]:{}", server.port);
        for round in 0..30 {
            let on = server.api("POST", "/api/phone", &json!({"on": true}));
            assert_eq!(
                on.json()["phone"]["status"],
                "listening",
                "round {round}: {}",
                on.body
            );
            assert!(
                TcpStream::connect(&to).is_ok(),
                "round {round}: on, and nothing listens"
            );
            let off = server.api("POST", "/api/phone", &json!({"on": false}));
            assert_eq!(off.json()["phone"]["status"], "off", "round {round}");
            assert!(
                stops_listening(&to),
                "round {round}: off, and the listener is still there"
            );
        }
    }
}

mod refs_docs_folder {
    //! A reference folder with no git, read live from disk: a sync records kind docs and a hash of its files that follows
    //! them (hidden names left out), and `prw read refs ls|show|grep|diff|permalink` read the files as they are now.
    use crate::common;

    use std::fs;

    use common::PRW;
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};
    use testkit::Sandbox;

    fn folder() -> (Sandbox, std::path::PathBuf) {
        let s = Sandbox::new(PRW);
        let notes = s.home().join("team-notes");
        fs::create_dir_all(notes.join("guides")).unwrap();
        fs::write(notes.join("guides/onboarding.md"), "start with the queue\n").unwrap();
        fs::write(notes.join(".secret.md"), "queue hidden\n").unwrap();
        s.config(&json!({"me": "me", "reference_repos": [notes.to_string_lossy()]}).to_string());
        (s, notes)
    }

    fn record(s: &Sandbox) -> Value {
        let all: Value =
            serde_json::from_str(&fs::read_to_string(s.state().join("refs.json")).unwrap())
                .unwrap();
        all.as_object().unwrap().values().next().unwrap().clone()
    }

    #[test]
    fn a_sync_of_a_plain_folder_records_docs_and_a_hash_that_follows_its_files() {
        let (s, notes) = folder();
        assert_eq!(s.prw(&["read", "refs", "sync"]).code, 0);
        let first = record(&s);
        assert_eq!(first["kind"], "docs");
        assert_eq!(first["branch"], Value::Null);
        let file = Sha256::digest(b"start with the queue\n");
        let file: String = file.iter().map(|b| format!("{b:02x}")).collect();
        let mut sum = Sha256::new();
        sum.update(format!("guides/onboarding.md\0{file}\n"));
        let expected: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(first["sha"], json!(expected));

        // nothing changed, or only a hidden file: the same hash
        fs::write(notes.join(".more"), "x").unwrap();
        s.prw(&["read", "refs", "sync"]);
        assert_eq!(record(&s)["sha"], first["sha"]);
        // a file changed: another hash
        fs::write(notes.join("guides/onboarding.md"), "start elsewhere\n").unwrap();
        s.prw(&["read", "refs", "sync"]);
        assert_ne!(record(&s)["sha"], first["sha"]);
        let said = s.prw(&["read", "refs", "status"]).out;
        assert!(
            said.contains(&format!(
                "docs {}",
                &record(&s)["sha"].as_str().unwrap()[..7]
            )),
            "{said}"
        );
    }

    #[test]
    fn ls_show_grep_and_diff_read_a_plain_folder_from_disk() {
        let (s, notes) = folder();
        assert_eq!(s.prw(&["read", "refs", "sync"]).code, 0);
        assert_eq!(
            s.prw(&["read", "refs", "ls", "team-notes"]).out,
            "guides/\n"
        );
        assert_eq!(
            s.prw(&["read", "refs", "ls", "team-notes", "guides"]).out,
            "onboarding.md\n"
        );
        // an edit after the sync counts: the folder is read live
        fs::write(
            notes.join("guides/onboarding.md"),
            "start with the queue, edited\n",
        )
        .unwrap();
        let shown = s.prw(&["read", "refs", "show", "team-notes", "guides/onboarding.md"]);
        assert_eq!(shown.out, "start with the queue, edited\n", "{}", shown.err);
        let found = s.prw(&["read", "refs", "grep", "queue", "team-notes"]);
        assert_eq!(found.code, 0, "{}", found.err);
        assert!(
            found.out.contains("team-notes:guides/onboarding.md:1:"),
            "{}",
            found.out
        );
        assert!(!found.out.contains(".secret"), "{}", found.out);
        let none = s.prw(&["read", "refs", "grep", "nowhere", "team-notes"]);
        assert_eq!(none.code, 1);
        assert!(none.err.contains("no match"), "{}", none.err);
        let diff = s.prw(&[
            "read",
            "refs",
            "diff",
            "team-notes",
            "abc",
            "--",
            "guides/onboarding.md",
        ]);
        assert_eq!(
            diff.out, "== guides/onboarding.md\nstart with the queue, edited\n",
            "{}",
            diff.err
        );
        // a read stays inside the folder: no climbing out, no hidden file, no link
        std::os::unix::fs::symlink(s.home(), notes.join("out")).unwrap();
        for target in [
            "../team-notes/guides/onboarding.md",
            ".secret.md",
            "out/team-notes/.secret.md",
        ] {
            let run = s.prw(&["read", "refs", "show", "team-notes", target]);
            assert_eq!(run.code, 1, "{target}");
        }
        let gone = s.prw(&[
            "read",
            "refs",
            "diff",
            "team-notes",
            "abc",
            "--",
            "guides/removed.md",
        ]);
        assert_eq!(gone.out, "== guides/removed.md\n(not there)\n");
        assert_eq!(
            s.prw(&[
                "read",
                "refs",
                "permalink",
                "team-notes",
                "guides/onboarding.md"
            ])
            .out,
            "team-notes/guides/onboarding.md\n"
        );
    }
}
