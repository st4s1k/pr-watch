//! Settings › Usage in prw, end to end: `prw` run as a program in the sandbox with the fake gh, the fake claude, and a
//! fake usage address (`PRW_PLAN_ADDRESS`, the testkit's HTTP server). With the read off nothing asks the address; turning
//! it on picks the first limits; the tab's numbers come from the address and the Claude Code logs here (a reply counts
//! once); a pass over the week budget waits, its card says so, one notification a day says PR Watch waits, and a session
//! of any kind is refused; a failed read is estimated for an hour, then says why and gives one Errors record.
use crate::common;
use crate::common::server::Server;
use crate::common::session_id;
use prw_core::session::Kind;

use std::fs;

use common::usageworld::{api, plant_log, usage_server, world, PATH, PLAN};
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::FakeJira;

const T0: &str = "2026-11-04T12:00:00Z";
const T_6: &str = "2026-11-04T12:06:00Z";
const T_61: &str = "2026-11-04T13:01:00Z";
const T_70: &str = "2026-11-04T13:10:00Z";
const T_80: &str = "2026-11-04T13:20:00Z";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "max_lines": 1000, "at_once": {"prs": 1, "mine": 1}}}"#;

fn notified(w: &World) -> usize {
    fs::read_to_string(w.log("notified")).map_or(0, |text| text.lines().count())
}

#[test]
fn the_plans_usage_is_read_only_when_turned_on_and_its_limits_hold_a_pass() {
    let w = World::new(CONFIG);
    world(&w);
    let fake = FakeJira::start(&[(&format!("GET {PATH}"), PLAN)]);
    let address = format!("{}{PATH}", fake.url);

    // a pass of PR Watch's, and Claude Code logs: its own (3700 units) and yours (7400)
    let folder = w.folder("orders-201");
    let started = w.start(
        "a",
        "review",
        &[
            "--repo",
            "orders",
            "--pr",
            "201",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let claude = w.session(started["id"].as_str().unwrap()).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    plant_log(&w, &claude, 740);
    plant_log(&w, "yours", 1480);

    // the read is off: the tab says what PR Watch used, and nothing asks the address
    let server = usage_server(&w, T0, &address);
    let off = api(&server, "/api/usage");
    assert_eq!(off["read"], false);
    assert_eq!(
        off["lines"][1],
        "Turn on the read to see your plan and this in %."
    );
    assert!(
        off["lines"][0]
            .as_str()
            .unwrap()
            .starts_with("PR Watch this week on this Mac: 1 pass"),
        "{off}"
    );
    assert!(fake.seen().is_empty(), "the read is off");

    // turning it on with no limit set picks the first ones
    let form = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": true, "max_lines": 1000}, "usage": {"read": true}});
    let saved = server
        .api("POST", "/api/config", &json!({"config": form}))
        .json();
    assert_eq!(saved["ok"], true, "{saved}");
    let usage = serde_json::from_str::<Value>(
        &fs::read_to_string(w.s.state().join("config.json")).unwrap(),
    )
    .unwrap()["usage"]
        .clone();
    assert_eq!(
        (
            usage["week"].as_i64(),
            usage["stop_week"].as_i64(),
            usage["stop_window"].as_i64()
        ),
        (Some(20), Some(90), Some(90))
    );
    assert!(usage["window"].is_null(), "{usage}");

    // the tab's numbers come from the address; a reply counts once; the reading is kept 5 minutes
    let tab = api(&server, "/api/usage");
    assert_eq!(tab["read"], true);
    assert_eq!(
        tab["lines"][0],
        "PR Watch: about 12 % of your week on this Mac, 17 % of the window"
    );
    assert_eq!(
        tab["lines"][1],
        "Your whole week: 37 % used · resets Sun 00:00 · 5 h window 52 % · read 12:00"
    );
    assert_eq!(
        tab["kinds"][0],
        json!({"label": "Reviews", "facts": "1 pass · Opus", "share": "12 %"})
    );
    assert_eq!(
        tab["head"],
        "PR Watch: week 12 % of its 20 % · under the budget line, now at 13 %"
    );
    assert_eq!(tab["limits"]["week"], 20);
    // the choices of the limits' lists are the answer's, so the window offers what a save takes
    assert_eq!(tab["limits"]["shares"], json!([5, 10, 20, 30, 50]));
    assert_eq!(tab["limits"]["stops"], json!([70, 80, 90]));
    assert_eq!(tab["failed"], Value::Null);
    api(&server, "/api/usage");
    assert_eq!(fake.seen().len(), 1);
    let agent = fake.seen()[0].header("user-agent").map(str::to_string);
    assert!(
        agent.is_some_and(|agent| agent.starts_with("claude-code/")),
        "the plan read names itself like Claude Code"
    );

    // the week budget is full for one more pass: the review waits, its card says why, one notification a day
    let (args, log) = (w.log("b-args"), w.log("b"));
    let mut env = tag_env(&args, &log).to_vec();
    let (notify, zone) = (w.log("notified"), "0");
    env.extend([
        ("PRW_PLAN_ADDRESS", address.as_str()),
        ("PRW_PLAN_TOKEN", "token"),
        ("PRW_ZONE_OFFSET_MINUTES", zone),
        ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
    ]);
    *w.now.borrow_mut() = T0.into();
    for _ in 0..2 {
        let run = w.run(&env, "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let cards = w.s.prw(&["cards", "--json"]).json();
    let card = cards["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["key"] == "orders#202")
        .unwrap()
        .clone();
    let held = &card["queued"]["held"];
    assert_eq!(
        (held["reason"].as_str(), held["limit"].as_str()),
        (Some("usage"), Some("week budget")),
        "{card}"
    );
    assert_eq!(held["until"], "2026-11-07T12:00:00Z");
    // the page reads the same hold as usageWait, with the line a session of yours runs, and no place in the queue
    let page = api(&server, "/api/status");
    let waiting = page["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pr| pr["number"] == 202)
        .unwrap()
        .clone();
    assert_eq!(
        waiting["queued"]["usageWait"],
        json!({"limit": "week budget", "until": "2026-11-07T12:00:00Z", "prompt": "Use the prw-pr-review skill on orders PR 202"}),
        "{waiting}"
    );
    assert_eq!(
        waiting["queued"].get("place"),
        None,
        "a hold takes the place away"
    );
    assert!(
        w.session(session_id(Kind::Review, "", "orders", "202"))
            .is_none(),
        "nothing started"
    );
    assert_eq!(
        api(&server, "/api/usage")["waits"],
        "Waits: week budget · goes on about Sat 12:00"
    );
    assert_eq!(notified(&w), 1, "one a day");
    assert!(fs::read_to_string(w.log("notified"))
        .unwrap()
        .contains("PR Watch waits for its week budget until about Sat 12:00"));

    // a session of any kind is refused the same way
    let refused = w.run(
        &env,
        "",
        &[
            "sessions",
            "start",
            "fix",
            "--repo",
            "orders",
            "--pr",
            "203",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    assert_ne!(refused.code, 0);
    assert!(
        refused.err.contains("PR Watch waits for its week budget"),
        "{}",
        refused.err
    );

    // a chat's session is held by the same limit: it does not start and the refusal names the limit
    let chat = w.run(
        &env,
        "",
        &[
            "sessions",
            "start",
            "chat",
            "--ticket",
            "chat-1",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    assert_ne!(chat.code, 0);
    assert!(
        chat.err.contains("PR Watch waits for its week budget"),
        "{}",
        chat.err
    );

    // Open in my session: your own session on the held PR, in your folder of the repo, started with the line a pass
    // would run; the limit does not hold it, and the PR's pass stays in line
    let yours = w.folder("orders-yours");
    let config = w.s.state().join("config.json");
    let mut kept: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    kept["repos"][0]["folder"] = json!(yours.to_str().unwrap());
    fs::write(&config, kept.to_string()).unwrap();
    let press = |key: &str| server.api("POST", "/api/usage/mine", &json!({ "key": key }));
    assert_eq!(press("orders").code, 400, "no PR named");
    let free = press("orders#203");
    assert_eq!(free.code, 409, "no limit holds it: {}", free.body);
    assert!(free.json()["message"]
        .as_str()
        .unwrap()
        .contains("no limit holds it"));
    let opened = press("orders#202");
    assert_eq!(opened.code, 200, "{}", opened.body);
    assert_eq!(
        opened.json()["message"],
        "Your session on orders #202 is open"
    );
    let launched = w.launches("yours", 1).remove(0);
    let args = launched["args"].as_array().unwrap();
    let line = "Use the prw-pr-review skill on orders PR 202";
    assert!(
        args.iter().any(|arg| arg.as_str() == Some(line)),
        "its first prompt is the held line: {args:?}"
    );
    assert!(
        !args
            .iter()
            .any(|arg| arg.as_str().is_some_and(|arg| arg.contains("settings"))),
        "no guard: a session of yours: {args:?}"
    );
    let session = w
        .session(session_id(Kind::Mine, "", "orders", "202"))
        .expect("a session of yours is up");
    assert_eq!(session["pr"], "orders#202");
    assert_eq!(session["folder"], yours.to_str().unwrap());
    let again = press("orders#202");
    assert_eq!(again.code, 409, "it runs already: {}", again.body);
    assert!(again.json()["message"]
        .as_str()
        .unwrap()
        .contains("runs already"));
    assert_eq!(
        api(&server, "/api/status")["repos"][0]["prs"][0]["queued"]["usageWait"]["limit"],
        "week budget",
        "the PR stays in line"
    );
    server.stop();

    // the read fails: estimated for an hour, then it says why, with one Errors record
    let broken = FakeJira::start(&[]);
    let down = format!("{}{PATH}", broken.url);
    let server = usage_server(&w, T_6, &down);
    let tab = api(&server, "/api/usage");
    assert_eq!(tab["failed"], Value::Null);
    assert!(
        tab["lines"][1]
            .as_str()
            .unwrap()
            .ends_with("estimated from the read at 12:00"),
        "{tab}"
    );
    server.stop();
    for now in [T_61, T_70] {
        let server = usage_server(&w, now, &down);
        let tab = api(&server, "/api/usage");
        assert_eq!(
            tab["failed"], "Can't read your plan since 12:00: HTTP 404",
            "{tab}"
        );
        let errors = api(&server, "/api/errors");
        assert_eq!(errors["errors"].as_array().unwrap().len(), 1, "{errors}");
        assert_eq!(
            errors["errors"][0]["message"],
            "Can't read your Claude plan's usage"
        );
        server.stop();
    }

    // a read that works again clears it
    let server = usage_server(&w, T_80, &address);
    let tab = api(&server, "/api/usage");
    assert_eq!(tab["failed"], Value::Null);
    assert!(
        tab["lines"][1].as_str().unwrap().ends_with("read 13:20"),
        "{tab}"
    );
    server.stop();
}

#[test]
fn a_plan_read_that_never_answers_ends_at_its_limit_and_the_checks_go_on() {
    let w = World::new(CONFIG);
    world(&w);
    // an address that takes the call and never answers
    let hang = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}{PATH}", hang.local_addr().unwrap());
    let form = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": true, "max_lines": 1000}, "usage": {"read": true, "week": 20}});
    let notify = w.log("notified");
    let (args, log) = (w.log("hang-args"), w.log("hang"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([
        ("PRW_PLAN_ADDRESS", address.as_str()),
        ("PRW_PLAN_TOKEN", "token"),
        ("PRW_PLAN_LIMIT_MS", "700"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
    ]);
    *w.now.borrow_mut() = T0.into();
    fs::write(w.s.state().join("config.json"), form.to_string()).unwrap();
    let at = std::time::Instant::now();
    let run = w.run(&env, "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        at.elapsed() < std::time::Duration::from_secs(12),
        "the round ended in its normal time"
    );
    let server = Server::start(&w.s, &env);
    let tab = api(&server, "/api/usage");
    assert_eq!(tab["read"], true);
    assert!(
        format!("{tab}").contains("Can't read"),
        "the usage says it could not read: {tab}"
    );
    server.stop();
}

mod usage_plans {
    //! Settings › Usage follows the plan, end to end: `prw serve` reading a fake usage address. A plan with no 5-hour limit
    //! (its answer has no `five_hour`, or null) is no failed read and has no 5-hour line; the plan's name (Claude Code's
    //! login names it) comes first; a plan with both limits shows both, and with no name shows none.
    use crate::common;

    use common::usageworld::{api, usage_server_of, PATH};
    use common::World;
    use testkit::FakeJira;

    const T0: &str = "2026-11-04T12:00:00Z";
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "usage": {"read": true}}"#;
    const WEEK: &str =
        r#""seven_day": {"utilization": 37, "resets_at": "2026-11-08T00:00:00+00:00"}"#;
    const WINDOW: &str =
        r#""five_hour": {"utilization": 52, "resets_at": "2026-11-04T14:00:00.000000+00:00"}"#;

    /// The tab's head line for an answer made of `parts`, read as a plan of `plan_type`.
    fn head_of(parts: &[&str], plan_type: Option<&str>) -> String {
        let w = World::new(CONFIG);
        let answer = format!("{{{}}}", parts.join(", "));
        let fake = FakeJira::start(&[(&format!("GET {PATH}"), &answer)]);
        let server = usage_server_of(&w, T0, &format!("{}{PATH}", fake.url), plan_type);
        let tab = api(&server, "/api/usage");
        assert!(tab["failed"].is_null(), "{tab}");
        tab["lines"][0].as_str().unwrap().to_string()
    }

    #[test]
    fn the_tab_shows_only_the_limits_the_plan_has_with_its_name() {
        let week = "Your whole week: 37 % used · resets Sun 00:00";
        // Ultra: the answer has no 5-hour figure
        assert_eq!(
            head_of(&[WEEK], Some("ultra")),
            format!("Ultra · {week} · read 12:00")
        );
        // the 5-hour figure is null
        assert_eq!(
            head_of(&[r#""five_hour": null"#, WEEK], Some("max")),
            format!("Max · {week} · read 12:00")
        );
        // both limits, and the name
        assert_eq!(
            head_of(&[WINDOW, WEEK], Some("pro")),
            format!("Pro · {week} · 5 h window 52 % · read 12:00")
        );
        // both limits, no name: as before
        assert_eq!(
            head_of(&[WINDOW, WEEK], None),
            format!("{week} · 5 h window 52 % · read 12:00")
        );
    }
}
