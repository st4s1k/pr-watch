use crate::common;
use num_traits::ToPrimitive;
use prw_types::whole::Whole;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

use common::ghworld::{answer, node, open_list, user, world_for};
use common::server::Server;
use common::{wait, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const INSIDE: &str = "2026-11-02T10:00:00Z";
const QUIET: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]"#;

fn config(extra: &str) -> String {
    format!("{QUIET}{extra}}}")
}

fn thread(by: &str) -> Value {
    json!({"id": format!("t-{by}"), "isResolved": false,
        "comments": {"nodes": [{"author": {"login": by, "name": format!("Name of {by}")}}]}})
}

fn answered_thread(by: &str, answer_by: &str) -> Value {
    let mut answered = thread(by);
    answered["last"] = json!({"nodes": [{"databaseId": 2, "author": {"login": answer_by},
        "body": "Done.", "url": "https://github.com/acme/orders/pull/167#discussion_r2",
        "createdAt": "2026-11-02T09:59:00Z"}]});
    answered
}

fn world(threads: &[&str], slow_ms: u64) -> String {
    let threads: Vec<Value> = threads.iter().map(|by| thread(by)).collect();
    world_with(&threads, slow_ms)
}

fn world_with(threads: &[Value], slow_ms: u64) -> String {
    let pr = node(
        167,
        "me",
        "ORD-5 Add the thing",
        &json!({"reviewThreads": {"nodes": threads}}),
    );
    let mut list = open_list("acme/orders", &[167]);
    list["sleep_ms"] = json!(slow_ms);
    json!({"answers": [
        user("me"),
        list,
        answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr)]).to_string()),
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

fn checks(s: &Sandbox) -> usize {
    log(s, "actions")
        .iter()
        .filter(|line| line.contains(" check: "))
        .count()
}

fn act(server: &Server, word: &str) -> Value {
    let button = match word {
        "status" => prw_action::action::LoopButton::Status,
        "run" => prw_action::action::LoopButton::Run,
        other => panic!("unexpected loop word {other}"),
    };
    server
        .press_button_async(prw_action::action::Button::Loop(button))
        .json()
}

fn quiet_for(secs: f64) {
    std::thread::sleep(Duration::from_secs_f64(secs));
}

#[test]
fn the_check_loop_runs_by_its_rules_and_reports_what_changed() {
    let worlds: [fn(); 6] = [
        interval_events_steps_and_the_daily_step,
        manual_and_check_now,
        github_unreachable,
        github_rate_limited,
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

    assert!(wait(|| checks(&s) >= 3), "{:?}", log(&s, "actions"));
    assert!(log(&s, "events").is_empty(), "{:?}", log(&s, "events"));

    assert!(s
        .state()
        .join("logs/archive/old-2026-10-30.log.gz")
        .is_file());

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
    assert_eq!(keys, ["github", "act", "jira", "slack"]);
    for step in steps["steps"].as_array().unwrap() {
        assert!(
            step["seconds"].is_number() && step["lines"].is_array(),
            "{step}"
        );
    }
    assert_eq!(steps["steps"][0]["state"], "done");
    assert_eq!(steps["steps"][0]["summary"], "1 repo, 1 PRs");
    assert_eq!(steps["steps"][2]["state"], "skipped");
    assert_eq!(steps["steps"][3]["state"], "skipped");
    whole_steps(&steps);
    assert!(steps["last"].is_object(), "the check before is kept");

    s.world(&world(&["dana"], 0));
    assert!(wait(|| log(&s, "events").len() == 1));
    let before = checks(&s);
    assert!(wait(|| checks(&s) >= before + 3));
    assert_eq!(log(&s, "events").len(), 1);
    assert!(log(&s, "events")[0].ends_with(" orders #167: comment from dana"));
    server.stop();
}

fn ms(stamp: &Value) -> i64 {
    let at = stamp.as_str().unwrap();
    let number = |from: usize, to: usize| at[from..to].parse::<i64>().unwrap();
    ((number(11, 13) * 60 + number(14, 16)) * 60 + number(17, 19)) * 1000 + number(20, 23)
}

fn whole_steps(steps: &Value) {
    let list = steps["steps"].as_array().unwrap();
    let last = list.last().unwrap();
    let took = ms(&last["startedAt"]) + Whole::of(last["seconds"].as_f64().unwrap() * 1000.0)
        - ms(&list[0]["startedAt"]);
    let sum: f64 = list
        .iter()
        .map(|step| step["seconds"].as_f64().unwrap())
        .sum();
    assert!(
        sum * 1000.0 <= took.to_f64().unwrap() + 1.0,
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
    assert_eq!(calls, ["probe", "open PRs", "main base"]);
    assert!(
        ms(&repo["start"]) <= ms(&repo["calls"][0]["start"])
            && ms(&repo["calls"][2]["end"]) <= ms(&repo["end"])
    );
    let acts: Vec<&str> = list[1]["lines"]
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
    assert_eq!(list[1]["summary"], "nothing to do");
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

    quiet_for(1.0);
    assert_eq!(checks(&s), 0);
    assert!(s.github_seen().is_empty(), "{:?}", s.github_seen());
    let status = act(&server, "status")["status"]["watcher"].clone();
    assert_eq!(status["manual"], true);
    assert_eq!(status["power"], "on");

    let first = act(&server, "run");
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["message"], "nothing new");
    assert_eq!(checks(&s), 1);
    s.world(&world(&["dana"], 0));
    let second = act(&server, "run");
    assert_eq!(second["message"], "orders #167: comment from dana");
    assert_eq!(checks(&s), 2);
    s.world(&world_with(&[answered_thread("dana", "omar")], 0));
    let third = act(&server, "run");
    assert_eq!(third["message"], "orders #167: comment from omar");
    assert_eq!(checks(&s), 3);

    s.world(&world_with(&[answered_thread("dana", "omar")], 1200));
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
    assert_eq!(checks(&s), 5);
    quiet_for(1.0);
    assert_eq!(checks(&s), 5, "Manual goes on checking nothing");
    server.stop();
}

#[test]
fn a_check_asked_from_the_command_line_leaves_status_answered_while_it_runs() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 0"#));
    let mut held: Value = serde_json::from_str(&world(&[], 0)).unwrap();
    held["answers"][1]["until"] = json!("go");
    s.world(&held.to_string());
    let server = serve(&s, INSIDE);

    std::thread::scope(|scope| {
        let run = scope.spawn(|| s.prw(&["run", "--json"]));
        assert!(wait(|| s
            .github_seen()
            .iter()
            .any(|call| call.contains("pullRequests(states: [OPEN]"))));
        let status = s.prw(&["status", "--json"]);
        std::fs::write(s.root().join("go"), "").unwrap();
        assert_eq!(status.code, 0, "{}", status.err);
        assert_eq!(status.json()["ok"], true, "{}", status.out);
        let run = run.join().unwrap();
        assert_eq!(run.code, 0, "{}", run.err);
    });
    server.stop();
}

fn github_unreachable() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 60"#));
    s.world(
        &json!({"answers": [
            {"call": "GET ", "drop": true},
            {"call": "POST ", "drop": true}]})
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
    let seen_before = s.github_seen().len();
    quiet_for(1.5);
    assert_eq!(paused(&s), 1, "one line, not one per try");
    assert_eq!(checks(&s), 0);
    for call in s.github_seen().into_iter().skip(seen_before) {
        assert_eq!(
            call, "GET rate_limit",
            "while paused only rate_limit probes"
        );
    }
    let status = act(&server, "status")["status"]["watcher"].clone();
    assert_eq!(status["paused"]["text"], "paused: can't reach GitHub");

    s.world(&world(&[], 0));
    assert!(wait(|| checks(&s) >= 1));
    assert!(wait(|| log(&s, "actions")
        .iter()
        .any(|line| line.ends_with("GitHub answers again"))));
    assert!(act(&server, "status")["status"]["watcher"]["paused"].is_null());
    server.stop();
}

fn github_rate_limited() {
    let s = Sandbox::new(PRW);
    s.config(&config(r#", "check_interval": 60"#));
    s.world(&world(&[], 0));
    let server = serve(&s, INSIDE);
    assert!(wait(|| checks(&s) >= 1), "{:?}", log(&s, "actions"));

    let reset = prw_types::clock::parse("2026-11-02T10:20:00Z").unwrap();
    s.world(
        &json!({"answers": [
            user("me"),
            {
                "call": "POST graphql",
                "headers": {
                    "x-ratelimit-remaining": "0",
                    "x-ratelimit-reset": reset.to_string(),
                    "x-ratelimit-resource": "graphql",
                    "date": "Mon, 02 Nov 2026 10:00:00 GMT"
                },
                "body": {"errors": [{"message": "API rate limit exceeded"}]}
            }
        ]})
        .to_string(),
    );
    let before_limit = checks(&s);
    assert!(
        wait(|| checks(&s) > before_limit),
        "{:?}",
        log(&s, "actions")
    );
    let graphql_after_first = s
        .github_seen()
        .iter()
        .filter(|line| line.starts_with("POST graphql"))
        .count();
    let after_first = checks(&s);
    assert!(
        wait(|| checks(&s) >= after_first + 2),
        "{:?}",
        log(&s, "actions")
    );
    let graphql_after_more = s
        .github_seen()
        .iter()
        .filter(|line| line.starts_with("POST graphql"))
        .count();
    assert_eq!(
        graphql_after_more, graphql_after_first,
        "checks during the rate limit pause make no further graphql calls"
    );
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(status["github"]["kind"], "rate");
    assert_eq!(status["github"]["until"], "2026-11-02T10:20:00Z");
    assert_eq!(status["myPrs"].as_array().unwrap().len(), 1);
    server.stop();
}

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

    let up = s.prw(&["power-on"]);
    assert_eq!(up.code, 0, "{}", up.err);
    assert!(wait(|| checks(&s) > ended));
    server.stop();
}

mod errors {
    use crate::common;

    use std::time::Duration;

    use common::ghworld::answer;
    use common::loopworld::{check_once, get, log, open_errors, pause, serve, world, CONFIG};
    use common::{wait, PRW};
    use serde_json::json;
    use testkit::{FakeJira, Sandbox};

    #[test]
    fn a_drop_leaves_no_error_record_and_the_stuck_limit_never_counts_it() {
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 3600}"#,
        );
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
            json!({"open": 0, "worst": null}),
            "{:?}",
            open_errors(&s)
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
            "nothing left open: {:?}",
            open_errors(&s)
        );
    }

    #[test]
    fn a_check_with_github_and_jira_away_tries_again_only_at_its_first_call() {
        let s = Sandbox::new(PRW);
        s.jira_login();
        s.config(&away_config());
        pause(&s);
        let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
        assert!(wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("paused: can't reach GitHub"))));
        let seen = s.github_seen();
        assert!(seen.len() > 4, "{seen:?}");
        assert!(seen[..4].iter().all(|call| *call == seen[0]), "{seen:?}");
        assert!(
            seen[4..]
                .iter()
                .filter(|call| *call != "GET rate_limit")
                .enumerate()
                .all(|(at, call)| !seen[4..4 + at].contains(call)),
            "a call after the first was tried again: {seen:#?}"
        );
        assert_eq!(
            get(&server, "/api/errors")["summary"],
            json!({"open": 0, "worst": null}),
            "{:?}",
            open_errors(&s)
        );
    }

    #[test]
    fn a_check_with_only_jira_away_ends_and_leaves_no_error_record() {
        let s = Sandbox::new(PRW);
        s.jira_login();
        s.config(&away_config());
        s.world(&world(0, None));
        check_once(&s);
        let actions = log(&s, "actions");
        assert!(
            actions.iter().any(|line| line.contains(" check: ")),
            "{actions:?}"
        );
        assert!(open_errors(&s).is_empty(), "{:?}", open_errors(&s));
    }

    #[test]
    fn a_lost_login_read_leaves_no_error_record_and_the_next_check_shows_your_pr() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let mut back: serde_json::Value = serde_json::from_str(&world(0, None)).unwrap();
        back["answers"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"call": "GET user", "drop": true}));
        s.world(&back.to_string());
        let run = s.prw_with(&[("PRW_TIME_SCALE", "120")], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let actions = log(&s, "actions");
        assert!(
            actions.iter().any(|line| line.contains("1 repos, 0 PRs")),
            "{actions:?}"
        );
        assert!(open_errors(&s).is_empty(), "{:?}", open_errors(&s));

        s.world(&world(0, None));
        check_once(&s);
        let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
        let status = get(&server, "/api/status");
        assert_eq!(status["myPrs"][0]["number"], 167, "{status}");
        assert!(open_errors(&s).is_empty(), "{:?}", open_errors(&s));
    }

    fn away_config() -> String {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", free.local_addr().unwrap());
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 60, "jira_site": site})
            .to_string()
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
    fn a_github_answer_cut_in_the_middle_keeps_cards_pauses_once_and_recovers() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&world(0, None));
        check_once(&s);
        let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
        let has_pr = || {
            get(&server, "/api/status")["myPrs"]
                .as_array()
                .is_some_and(|prs| prs.iter().any(|pr| pr["number"] == 167))
        };
        assert!(
            has_pr(),
            "first good round shows PR #167: {}",
            get(&server, "/api/status")
        );

        let mut cut: serde_json::Value = serde_json::from_str(&world(0, None)).unwrap();
        for entry in cut["answers"].as_array_mut().unwrap() {
            if entry["call"] == "POST graphql" {
                entry["cut_after_bytes"] = json!(12);
            }
        }
        cut["answers"].as_array_mut().unwrap().push(json!({
            "call": "GET rate_limit",
            "body": {"resources": {}},
            "cut_after_bytes": 5
        }));
        s.world(&cut.to_string());

        let paused_lines = || {
            log(&s, "actions")
                .iter()
                .filter(|line| line.ends_with("paused: can't reach GitHub"))
                .count()
        };
        assert!(wait(|| paused_lines() == 1));
        let status = get(&server, "/api/status");
        assert_eq!(
            status["watcher"]["paused"]["text"],
            "paused: can't reach GitHub"
        );
        assert_eq!(paused_lines(), 1, "told once, not once per call");
        assert!(has_pr(), "cards from the last good round stay");
        assert_eq!(
            get(&server, "/api/errors")["summary"],
            json!({"open": 0, "worst": null}),
            "{:?}",
            open_errors(&s)
        );

        s.world(&world(0, None));
        assert!(wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("GitHub answers again"))));
        assert!(wait(
            || get(&server, "/api/status")["watcher"]["paused"].is_null()
        ));
        assert!(has_pr(), "next round works and keeps PR #167");
    }

    #[test]
    fn jira_drop_then_silence_ends_the_check_and_keeps_pr_cards() {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/status", "drop"),
            ("GET /rest/api/3/status", "sleep 500 []"),
            ("GET /rest/api/3/myself", "drop"),
            ("GET /rest/api/3/myself", "sleep 500 {}"),
            ("POST /rest/api/3/search/jql", "drop"),
            ("POST /rest/api/3/search/jql", "sleep 500 {}"),
        ]);
        let s = Sandbox::new(PRW);
        s.jira_login();
        s.config(
            &json!({
                "me": "me",
                "repos": [{"repo": "acme/orders", "name": "orders"}],
                "check_interval": 60,
                "jira_site": jira.url
            })
            .to_string(),
        );
        s.world(&world(0, None));

        for round in 0..2 {
            let run = s.prw_with(&[("PRW_JIRA_LIMIT_MS", "150")], "", &["check", "--once"]);
            assert_eq!(run.code, 0, "round {round}: {}", run.err);
            let prs = s.prw(&["state", "list", "pr", "--json"]).json()["states"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            assert!(
                prs.iter().any(|pr| pr["key"] == "orders#167"),
                "round {round}: PR card still kept: {prs:?}"
            );
            assert!(
                open_errors(&s).is_empty(),
                "round {round}: network drop/silence leaves no error storm: {:?}",
                open_errors(&s)
            );
        }
        assert!(jira.seen().len() >= 2, "{:?}", jira.seen());
    }

    #[test]
    fn check_now_answers_while_a_long_check_runs() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#);
        s.world(&world(3000, None));
        let server = serve(&s, &[("PRW_CHECK_NOW_ANSWER_SECS", "1")]);
        let said = server
            .press_button_async(prw_action::action::Button::Loop(
                prw_action::action::LoopButton::Run,
            ))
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
            .press_button_async(prw_action::action::Button::Loop(
                prw_action::action::LoopButton::Run,
            ))
            .json();
        assert!(
            said["message"].as_str().unwrap().contains("stopped after"),
            "{said}"
        );
        std::thread::sleep(Duration::from_secs(5));
        let read = s
            .github_seen()
            .iter()
            .filter(|call| call.contains("pullRequest(number:"))
            .count();
        assert_eq!(
            read,
            0,
            "the check went on after its limit: {:?}",
            s.github_seen()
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
        ticket_session(&s, "ORD-5");
        let reviewer = json!({"author": {"__typename": "User", "login": "ann"}});
        let search = answer(
            &["api", "graphql"],
            &["is:pr is:merged"],
            &json!({"data": {"search": {"nodes": [
        {"author": {"login": "carl"}, "reviews": {"nodes": [reviewer]}}]}}})
            .to_string(),
        );
        let post = json!({"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "status": 502, "body": {"message": "Bad Gateway"}});
        open_prs_with(
            &s,
            &[mine(
                167,
                ("a000167", common::gitworld::BRANCH, "main"),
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
    fn reviewers_are_never_asked_on_a_draft_or_a_colleagues_pr() {
        use crate::merge::pr_merge::{asked, post, search};
        use common::ghworld::{mine, node, open_prs_with, ticket_session};
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        ticket_session(&s, "ORD-5");
        let (_, mut draft) = mine(167, ("a000167", common::gitworld::BRANCH, "main"), "clean");
        draft["isDraft"] = json!(true);
        let colleague = node(
            168,
            "carl",
            "ORD-5 Add the other thing",
            &json!({"headRefOid": "a000168", "headRefName": "feature/y-168", "baseRefName": "main"}),
        );
        open_prs_with(
            &s,
            &[(167, draft), (168, colleague)],
            vec![search(), post()],
        );
        check_once(&s);
        assert!(asked(&s).is_empty(), "{:?}", asked(&s));
    }

    #[test]
    fn reviewers_are_asked_unless_a_person_other_than_me_already_reviewed() {
        use crate::merge::pr_merge::{asked, post, review, search};
        use common::ghworld::{mine, node, open_prs_with, ticket_session};
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        ticket_session(&s, "ORD-5");
        let (_, mut pr_a) = mine(167, ("a000167", common::gitworld::BRANCH, "main"), "clean");
        pr_a["reviews"] = json!({"nodes": [review("ann", "COMMENTED", "a000167")]});
        let pr_b = node(
            168,
            "me",
            "ORD-5 Add the other thing",
            &json!({
                "headRefOid": "a000168",
                "headRefName": "feature/y-168",
                "baseRefName": "main",
                "reviews": {"nodes": [review("me", "COMMENTED", "a000168")]}
            }),
        );
        open_prs_with(&s, &[(167, pr_a), (168, pr_b)], vec![search(), post()]);
        check_once(&s);
        let calls = asked(&s);
        assert!(
            calls.iter().all(|call| !call.contains("pulls/167")),
            "{calls:?}"
        );
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.contains("pulls/168"))
                .count(),
            1,
            "{calls:?}"
        );
    }

    #[test]
    fn a_group_is_asked_once_not_at_every_check() {
        use crate::merge::pr_merge::{asked, post};
        use common::ghworld::{mine, open_prs_with, ticket_session};
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "groups": {"team": ["ann", "bob"]}, "repos": [{"repo": "acme/orders", "name": "orders", "reviewer_group": "team"}]}"#,
        );
        ticket_session(&s, "ORD-5");
        let pr = mine(167, ("a000167", common::gitworld::BRANCH, "main"), "clean");
        open_prs_with(
            &s,
            std::slice::from_ref(&pr),
            vec![
                json!({"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "has": ["\"ann\""], "body": {}}),
                json!({"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "has": ["\"bob\""], "status": 502, "body": {}}),
            ],
        );
        check_once(&s);

        open_prs_with(&s, &[pr], vec![post()]);
        check_once(&s);
        let calls = asked(&s);
        assert_eq!(
            calls.iter().filter(|call| call.contains("\"ann\"")).count(),
            1,
            "{calls:?}"
        );
        let after_second = calls.len();

        check_once(&s);
        assert_eq!(asked(&s).len(), after_second, "{:?}", asked(&s));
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
        s.install("fake-tty", "claude");
        check_once(&s);
        assert!(open_errors(&s).is_empty(), "works again");
    }
}
mod mainred {
    use crate::common;

    use common::ghworld::open_prs_with;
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

    fn main_is(s: &Sandbox, runs: Vec<Value>) {
        let read = common::ghworld::main_runs(&Value::Array(runs));
        open_prs_with(s, &[], vec![read]);
    }

    fn check(server: &common::server::Server) {
        let done = server
            .press_button_async(prw_action::action::Button::Loop(
                prw_action::action::LoopButton::Run,
            ))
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
    fn main_going_red_is_told_and_the_dot_follows() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        main_is(&s, vec![run("build (ubuntu-latest)", "success", RED_AT)]);
        let server = serve(&s, &[]);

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
        server.stop();
    }

    #[test]
    fn a_quiet_check_asks_github_for_no_check_runs_and_no_branch_tip() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        main_is(&s, vec![run("build", "success", RED_AT)]);
        let server = serve(&s, &[]);
        check(&server);
        check(&server);
        let seen = s.github_seen();
        assert!(
            seen.iter().all(|line| !line.contains("check-runs")),
            "{seen:?}"
        );
        assert!(
            seen.iter()
                .all(|line| !line.contains("b0: ref(qualifiedName")),
            "{seen:?}"
        );
        assert_eq!(dot(&server)["state"], "green");
        server.stop();
    }
}
mod page {
    use crate::common;

    use common::server::Server;
    use common::PRW;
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
            .queue_press(&prw_answers::queue::QueuePress::Workers {
                queue: "prs".into(),
                n: 5,
                ack: false,
            })
            .json();
        assert_eq!(asked["ok"], false, "{asked}");
        assert!(asked["ask"]["costs"].is_array(), "{asked}");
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
    use crate::common;

    use common::gitworld::git_in;
    use common::{wait, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    #[cfg(unix)]
    use common::loopworld::lines;
    use common::loopworld::{get, open_errors, serve, CONFIG};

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
        server.repos_press(&prw_answers::repostool::ReposPress {
            stamp: None,
            act: prw_answers::repostool::ReposAct::RefsFetch,
        });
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
        server.repos_press(&prw_answers::repostool::ReposPress {
            stamp: None,
            act: prw_answers::repostool::ReposAct::RefsFetch,
        });
        assert!(
            open_errors(&s).is_empty(),
            "it works again, so the record closes"
        );
    }

    #[cfg(unix)]
    #[test]
    fn two_syncs_of_the_reference_repos_never_run_at_once() {
        use std::os::unix::fs::PermissionsExt;
        let s = Sandbox::new(PRW);
        let remote = common::gitworld::remote(&s);
        s.config(&refs_config(&remote.teammate));
        let repo = prw_types::hostpath::HostPath::canonical(&remote.teammate).unwrap();
        let trace = s.home().join("git-trace.log");
        let script = format!(
            "#!/bin/sh\nif [ \"$(pwd -P)\" = \"{repo}\" ]; then\n  cmd=\"\"\n  skip=0\n  for arg in \"$@\"; do\n    if [ \"$skip\" = 1 ]; then skip=0; continue; fi\n    if [ \"$arg\" = \"-c\" ] || [ \"$arg\" = \"-C\" ]; then skip=1; continue; fi\n    cmd=\"$arg\"\n    break\n  done\n  echo \"start $cmd\" >> \"{t}\"\n  sleep 0.2\n  /usr/bin/git \"$@\"\n  code=$?\n  echo \"end $cmd\" >> \"{t}\"\n  exit $code\nfi\nexec /usr/bin/git \"$@\"\n",
            repo = repo.display(),
            t = trace.display()
        );
        let wrapper = s.bin().join("git");
        std::fs::write(&wrapper, script).unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let server = serve(&s, &[]);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    server.repos_press(&prw_answers::repostool::ReposPress {
                        stamp: None,
                        act: prw_answers::repostool::ReposAct::RefsFetch,
                    })
                });
            }
        });
        let (mut open, mut most) = (0, 0);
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
                            .replace('\\', "/"),
                    );
                }
            }
        }
        found.retain(|file| !file.starts_with("session-skills/"));
        found.sort();
        found
    }

    fn wild(pattern: &str, text: &str) -> bool {
        match pattern.split_once('*') {
            None => pattern == text,
            Some((head, rest)) => text
                .strip_prefix(head)
                .is_some_and(|tail| (0..=tail.len()).any(|at| wild(rest, &tail[at..]))),
        }
    }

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
        use common::ticketworld::{setup, ticket, T0};
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let server = serve_at(&w, "tab", T0);
        assert_eq!(
            server
                .ticket_press(
                    prw_action::action::TicketWord::Start,
                    &json!({"key": "PRJ-2121"})
                )
                .json()["ok"],
            true
        );
        open_started(&server, "Ticket", &json!({"key": "PRJ-2121"}));
        assert!(wait(|| w.sessions().len() >= 2));
        server.stop();
        w.s.prw(&["auto-review-off"]);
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
        let asset =
            |name: String| json!({"name": name, "browser_download_url": "https://example.test/a"});
        let entry = |tag: &&str| {
            json!({"tag_name": tag, "draft": false, "prerelease": false, "published_at": "2026-10-30T10:00:00Z",
        "body": "### News", "html_url": format!("https://example.test/{tag}"),
        "assets": [asset(format!("PR-Watch-{tag}.zip")), asset(format!("PR-Watch-{tag}.zip.sha256"))]})
        };
        let list: Vec<Value> = tags.iter().map(entry).collect();
        json!({"answers": [{"call": "GET repos/acme/pr-watch/releases?per_page=30", "body": list}]})
            .to_string()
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
                ("PRW_TIME_SCALE", "120"),
            ],
        );
        let looks = |s: &Sandbox| {
            s.github_seen()
                .iter()
                .filter(|call| call.contains("releases"))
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
    fn a_checkout_keeps_a_copy_of_the_note_files_you_edited_before_the_release_replaces_them() {
        let s = Sandbox::new(PRW);
        let remote = testkit::git_remote(s.root());
        let seed = s.root().join("seed");
        let note = |dir: &std::path::Path, text: &str| {
            std::fs::create_dir_all(dir.join("dev/memory")).unwrap();
            std::fs::write(dir.join("dev/memory/note.md"), text).unwrap();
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
        note(&seed, "release one\n");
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
        git_in(&copy, &["config", "core.autocrlf", "false"]);
        note(&seed, "release two\n");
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
        note(&copy, "my own words\n");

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
            std::fs::read_to_string(copy.join("dev/memory/note.md")).unwrap(),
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
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::node;
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use common::loopworld::{check_once, get, serve, CONFIG};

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
            "PRJ-1",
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
        let mut aside = entry("assistant", &json!("a side chain, left out"));
        aside["isSidechain"] = json!(true);
        w.plant_log(
            &claude,
            &[
                entry("user", &json!("Fix the thing")),
                entry(
                    "assistant",
                    &tool(
                        "Bash",
                        json!({"command": "git status", "description": "Look at the tree"}),
                    ),
                ),
                entry("user", &result),
                aside,
                entry(
                    "assistant",
                    &tool("Read", json!({"file_path": "src/lib.rs"})),
                ),
                entry(
                    "assistant",
                    &json!([{"type": "text", "text": "It is fixed."}]),
                ),
                entry("user", &json!("Thanks")),
            ],
        );
        let (args, log) = (w.log("page-args"), w.log("page"));
        let server = Server::start(&w.s, &common::tag_env(&args, &log));
        let ask = prw_answers::sessions::ExportTarget {
            repo: "orders".into(),
            pr: Some(121),
            session: id.clone(),
            ..Default::default()
        };
        let exported = server.terminal_export(&ask);
        assert_eq!(exported.code, 200, "{}", exported.body);
        let said = exported.json();
        assert!(
            said["message"]
                .as_str()
                .unwrap()
                .starts_with(&format!("Saved {id}-")),
            "{said}"
        );
        let path = std::path::Path::new(said["path"].as_str().unwrap());
        assert!(
            path.parent().is_some_and(|dir| dir.ends_with("exports"))
                && path.extension().is_some_and(|e| e == "md"),
            "{}",
            path.display()
        );
        let md = std::fs::read_to_string(path).unwrap();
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
        let shown = w.s.open_calls();
        assert!(
            shown
                .iter()
                .any(|call| call["what"] == "reveal" && call["path"] == said["path"]),
            "{shown:?}"
        );
        std::fs::remove_dir_all(w.s.home().join(".claude/projects")).unwrap();
        let none = server.terminal_export(&ask);
        assert_eq!(none.code, 404, "{}", none.body);
        assert!(none.body.contains("nothing to export"), "{}", none.body);
    }

    #[test]
    fn a_card_names_the_opener_by_display_name() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        common::ghworld::open_prs(&s, &[(201, node(201, "ann", "Fix a thing", &json!({})))]);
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
        common::ghworld::open_prs(&s, &[(201, node(201, "ann", "Fix a thing", &opened))]);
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
        use common::chatworld::{open_started, serve_at};
        use common::ticketworld::{setup, ticket, T0};
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let server = serve_at(&w, "att", T0);
        let id = open_started(&server, "Chat", &json!({"about": "a retry flag"}));
        let files = vec![
            prw_answers::chat::ChatFileAttach {
                name: "run.log".into(),
                b64: "aGVsbG8gbG9n".into(),
            },
            prw_answers::chat::ChatFileAttach {
                name: "server.log".into(),
                b64: "c3RhcnQKVE9LRU49Wng4MVFwTG05MkFiCmVuZA==".into(),
            },
            prw_answers::chat::ChatFileAttach {
                name: "shot.png".into(),
                b64: "iVBORw0KGgpUT0tFTj1aeDgxUXBMbTkyQWI=".into(),
            },
        ];
        let texts = vec![prw_answers::chat::ChatTextAttach {
            name: "Jira comments".into(),
            text: "long text".into(),
        }];
        let sent = server
            .chat_press(&prw_answers::chat::ChatPress::Send {
                id: id.clone(),
                send: prw_answers::chat::ChatSend {
                    text: "see the log".into(),
                    texts,
                    files,
                    start: false,
                },
            })
            .json();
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
                .replace('\\', "/")
                .ends_with(&format!("{place}.txt")),
            "{mine}"
        );
        assert!(
            kept[1]["path"]
                .as_str()
                .unwrap()
                .replace('\\', "/")
                .ends_with(&format!("{place}.log")),
            "{mine}"
        );
        assert!(
            kept[2]["path"]
                .as_str()
                .unwrap()
                .replace('\\', "/")
                .ends_with(&format!("{place}-2.log")),
            "{mine}"
        );
        assert_eq!(read(0), b"long text");
        assert_eq!(read(1), b"hello log");
        assert_eq!(read(2), b"start\nTOKEN=Zx81QpLm92Ab\nend");
        assert_eq!(read(3), b"\x89PNG\r\n\x1a\nTOKEN=Zx81QpLm92Ab");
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
        file(pid, "abc-1", "PRJ-2121 void flag", json!({}));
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
                "PRJ-1",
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
        let sheet = server.get("/api/sessions").json();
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
            shown.contains("PRJ-2121 void flag") && shown.contains("orders-121"),
            "{shown}"
        );
        assert_eq!(row["state"], "open", "idle: it waits for you");
        assert_eq!(
            sheet["live"], 1,
            "your session is not one of PR Watch's: {sheet}"
        );
    }

    fn drafted(w: &common::World, server: &Server) -> (String, Value) {
        use common::chatworld::{get as read, open_started};
        let id = open_started(server, "Chat", &json!({"about": "retry"}));
        let session = session_id(Kind::Chat, &id, "", "");
        let fields = [
            "ticket-draft",
            &id,
            "set",
            "type=Task",
            "project=PRJ",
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
        use common::ticketworld::{world_of, T0};
        let jira = jira_with_create(&[story("PRJ-2121", "Add the gift flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        common::ticketworld::check(&w, T0);
        let before = jira.writes().len();
        let server = serve_at(&w, "act", T0);
        let (id, version) = drafted(&w, &server);
        let version_i64 = version.as_i64();
        let press = prw_answers::newticket::DraftPress::Create { anyway: true };
        std::thread::scope(|scope| {
            let presses: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| server.draft_press(&id, version_i64, &press).json()))
                .collect();
            for press in presses {
                drop(press.join());
            }
        });
        assert_eq!(jira.writes().len(), before + 1, "{:?}", jira.writes());
    }

    #[test]
    fn a_ticket_made_by_the_new_ticket_chat_is_never_planned_by_itself() {
        use common::chatworld::{jira_with_create, serve_at, story};
        use common::ticketworld::{check, check_with, kept, row, save_tickets, world_of, T0};
        let jira = jira_with_create(&[
            story("PRJ-2121", "Add the gift flag to orders"),
            story("PRJ-2300", "Add the retry flag"),
        ]);
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let _remote = common::gitworld::remote(&w.s);
        check(&w, T0);
        let server = serve_at(&w, "act", T0);
        let (id, version) = drafted(&w, &server);
        let made = server
            .draft_press(
                &id,
                version.as_i64(),
                &prw_answers::newticket::DraftPress::Create { anyway: true },
            )
            .json();
        assert_eq!(made["ok"], true, "{made}");
        server.stop();
        save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 2}), None);
        check_with(&w, "2026-11-02T09:01:00Z", "auto");
        assert!(
            w.session(session_id(Kind::Plan, "PRJ-2121", "orders", ""))
                .is_some(),
            "the other story is planned by itself"
        );
        assert_eq!(
            kept(&w, "PRJ-2300"),
            Value::Null,
            "the ticket the chat made is not"
        );
        assert_eq!(row(&w, "PRJ-2300")["button"]["label"], "Start");
    }
}

#[test]
fn dead_server_pauses_check_with_one_failed_call_per_host() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let dead_url = format!("http://{addr}");

    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "check_interval": 60, "repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "acme/api", "name": "api"},
            {"repo": "acme/web", "name": "web"}
        ]}"#,
    );
    let notified = s.home().join("notified.log");
    let server = common::server::Server::start(
        &s,
        &[
            ("PRW_NOW", INSIDE),
            ("PRW_TIME_SCALE", "120"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
            ("PRW_GITHUB_API", dead_url.as_str()),
            ("PRW_REPO_LIMIT_SECS", "8"),
        ],
    );
    assert!(
        wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("paused: can't reach GitHub"))),
        "{:?}",
        log(&s, "actions")
    );
    let calls: Vec<Value> = log(&s, "spans")
        .into_iter()
        .filter_map(|line| {
            let start = line.find('{')?;
            serde_json::from_str::<Value>(&line[start..]).ok()
        })
        .filter(|span| {
            span["span"] == "github.call"
                && span["ok"] == false
                && span["what"]
                    .as_str()
                    .is_some_and(|what| what == "GET teams" || what.contains("graphql"))
        })
        .collect();
    assert_eq!(
        calls.len(),
        1,
        "expected 1 failed read call for host, got {calls:?}"
    );
    let status = act(&server, "status")["status"]["watcher"].clone();
    assert_eq!(status["paused"]["text"], "paused: can't reach GitHub");
    server.stop();
}

#[test]
fn dead_server_with_cached_teams_pauses_with_one_failed_call_per_repo_at_most() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let dead_url = format!("http://{addr}");

    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "check_interval": 60, "repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "acme/api", "name": "api"},
            {"repo": "acme/web", "name": "web"}
        ]}"#,
    );
    let now = prw_types::clock::parse(INSIDE).unwrap();
    let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
    prw_store::keep::Keep::on(&db)
        .note_put(
            "github_teams",
            "github.com",
            &json!({"at": now, "teams": []}).to_string(),
        )
        .unwrap();
    drop(db);

    let notified = s.home().join("notified.log");
    let server = common::server::Server::start(
        &s,
        &[
            ("PRW_NOW", INSIDE),
            ("PRW_TIME_SCALE", "120"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
            ("PRW_GITHUB_API", dead_url.as_str()),
            ("PRW_REPO_LIMIT_SECS", "8"),
        ],
    );
    assert!(
        wait(|| log(&s, "actions")
            .iter()
            .any(|line| line.ends_with("paused: can't reach GitHub"))),
        "{:?}",
        log(&s, "actions")
    );
    let calls: Vec<Value> = log(&s, "spans")
        .into_iter()
        .filter_map(|line| {
            let start = line.find('{')?;
            serde_json::from_str::<Value>(&line[start..]).ok()
        })
        .filter(|span| {
            span["span"] == "github.call"
                && span["ok"] == false
                && span["what"]
                    .as_str()
                    .is_some_and(|what| what == "GET teams" || what.contains("graphql"))
        })
        .collect();
    assert!(
        (1..=3).contains(&calls.len()),
        "expected 1 to 3 failed read calls with cached teams, got {calls:?}"
    );
    let status = act(&server, "status")["status"]["watcher"].clone();
    assert_eq!(status["paused"]["text"], "paused: can't reach GitHub");
    server.stop();
}

#[test]
fn slow_server_keeps_cards_without_pausing_when_repo_sleeps() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "check_interval": 60, "repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "acme/api", "name": "api"}
        ]}"#,
    );
    let order_pr = |title: &str| node(167, "me", title, &json!({}));
    let api_pr = node(209, "me", "API original", &json!({}));
    let two_world = |order_title: &str, api_sleep_ms: u64| {
        let mut api_list = open_list("acme/api", &[209]);
        if api_sleep_ms > 0 {
            api_list["sleep_ms"] = json!(api_sleep_ms);
        }
        json!({"answers": [
            user("me"),
            open_list("acme/orders", &[167]),
            answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, order_pr(order_title))]).to_string()),
            api_list,
            answer(&["api", "graphql"], &["name=api"], &world_for(&[(209, api_pr.clone())]).to_string()),
        ]})
        .to_string()
    };
    s.world(&two_world("ORD-5 First", 0));
    let notified = s.home().join("notified.log");
    let server = common::server::Server::start(
        &s,
        &[
            ("PRW_NOW", INSIDE),
            ("PRW_TIME_SCALE", "120"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
            ("PRW_REPO_LIMIT_SECS", "2"),
        ],
    );
    assert!(wait(|| checks(&s) >= 1), "{:?}", log(&s, "actions"));

    let began = std::time::Instant::now();
    s.world(&two_world("ORD-5 Updated", 20_000));
    assert!(wait(|| checks(&s) >= 2), "{:?}", log(&s, "actions"));
    assert!(began.elapsed().as_secs() < 12, "took {:?}", began.elapsed());
    let status = act(&server, "status")["status"].clone();
    assert!(status["watcher"]["paused"].is_null(), "{status}");
    let mine = status["myPrs"].as_array().unwrap();
    assert!(
        mine.iter()
            .any(|pr| pr["repo"] == "orders" && pr["title"] == "ORD-5 Updated"),
        "{mine:?}"
    );
    assert!(
        mine.iter()
            .any(|pr| pr["repo"] == "api" && pr["title"] == "API original"),
        "{mine:?}"
    );
    server.stop();
}

mod jira_calls {
    use super::common::jiraworld::{calls_by_kind, check, sandbox, Desk};
    use serde_json::json;

    const LIGHT_PAGE: usize = 100;
    const HEAVY_PAGE: usize = 50;
    const STORIES_A_CHECK: usize = 10;

    #[test]
    fn a_check_of_187_tickets_asks_jira_only_for_the_pages_it_has() {
        let desk = Desk::like_the_maintainers();
        let jira = desk.start(HEAVY_PAGE);
        let s = sandbox(&jira, &json!({}));
        desk.seed(&s);

        check(&s);

        let counted = calls_by_kind(&jira);
        let total: usize = counted.iter().map(|(_, n)| n).sum();
        let of = |kind: &str| {
            counted
                .iter()
                .filter(|(name, _)| name.starts_with(kind))
                .map(|(_, n)| n)
                .sum::<usize>()
        };
        let mine_pages = desk.issues.len().div_ceil(LIGHT_PAGE);
        let description_pages = desk.issues.len().div_ceil(HEAVY_PAGE);
        let fixed = [
            "myself",
            "field",
            "project statuses",
            "all statuses",
            "sprint",
            "board configuration",
            "family page",
        ]
        .len();
        assert!(
            total <= mine_pages + description_pages + fixed + STORIES_A_CHECK,
            "{total} calls: {counted:#?}"
        );
        assert!(of("GET /rest/api/3/field") <= 1, "{counted:#?}");
        assert_eq!(
            of("GET /rest/api/3/issue/{key}/comment"),
            STORIES_A_CHECK,
            "{counted:#?}"
        );
        let comments = || {
            calls_by_kind(&jira)
                .iter()
                .filter(|(name, _)| name.starts_with("GET /rest/api/3/issue/{key}/comment"))
                .map(|(_, n)| n)
                .sum::<usize>()
        };
        check(&s);
        let read = comments();
        check(&s);
        assert_eq!(comments(), read, "a story that did not change is not read");
    }
}
