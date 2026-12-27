use crate::common;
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

    *w.now.borrow_mut() = "2026-11-04T09:00:00Z".into();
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

    let server = usage_server(&w, T0, &address);
    let off = api(&server, "/api/usage");
    assert_eq!(off["read"], false);
    assert_eq!(
        off["lines"][1],
        "Turn on the read to see your plan and this in %."
    );
    let expected_prefix = format!(
        "PR Watch this week on {}: 1 pass",
        prw_types::System::current().this_computer()
    );
    assert!(
        off["lines"][0]
            .as_str()
            .unwrap()
            .starts_with(&expected_prefix),
        "{off}"
    );
    assert!(fake.seen().is_empty(), "the read is off");

    let form = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": true, "max_lines": 1000}, "usage": {"read": true}});
    let saved = server
        .config_save(&prw_answers::settings::ConfigSave {
            stamp: None,
            config: form,
            check: false,
        })
        .json();
    assert_eq!(saved["ok"], true, "{saved}");
    let usage = serde_json::from_str::<Value>(
        &fs::read_to_string(w.s.state().join("config.json")).unwrap(),
    )
    .unwrap()["usage"]
        .clone();
    assert_eq!(
        (usage["stop_week"].as_i64(), usage["stop_window"].as_i64()),
        (Some(90), Some(90))
    );
    assert!(usage["week"].is_null(), "{usage}");
    assert!(usage["window"].is_null(), "{usage}");

    let tab = api(&server, "/api/usage");
    assert_eq!(tab["read"], true);
    assert_eq!(
        tab["lines"][0],
        format!(
            "PR Watch: about 12 % of your week on {}, 17 % of the window",
            prw_types::System::current().this_computer()
        )
    );
    assert_eq!(
        tab["lines"][1],
        "Your whole week: 37 % used · resets Sun 00:00 · 5 h window 52 % · read 12:00"
    );
    assert_eq!(
        tab["kinds"][0],
        json!({"label": "Reviews", "facts": "1 pass · Opus", "share": "12 %"})
    );
    assert_eq!(tab["head"], "");
    assert!(tab["limits"]["week"].is_null(), "{}", tab["limits"]);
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

    let gate = json!({
        "me": "me",
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "check_interval": 0,
        "auto_review": {"on": true, "max_lines": 1000},
        "usage": {"read": true, "mode": "calendar", "points": -5, "stop_week": 90, "stop_window": 90}
    });
    assert_eq!(
        server
            .config_save(&prw_answers::settings::ConfigSave {
                stamp: None,
                config: gate,
                check: false,
            })
            .json()["ok"],
        true
    );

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
        (Some("usage"), Some("pace gate")),
        "{card}"
    );
    let until = held["until"].as_str().unwrap().to_string();
    assert!(until.starts_with("2026-11-0"), "{until}");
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
        json!({"limit": "pace gate", "until": until, "prompt": "Use the prw-pr-review skill on orders PR 202"}),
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
    assert!(
        api(&server, "/api/usage")["waits"]
            .as_str()
            .unwrap()
            .starts_with("Waits: pace gate · goes on about "),
        "{}",
        api(&server, "/api/usage")["waits"]
    );
    assert_eq!(notified(&w), 1, "one a day");
    assert!(fs::read_to_string(w.log("notified"))
        .unwrap()
        .contains("PR Watch waits for its pace gate until about "));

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
        refused.err.contains("PR Watch waits for its pace gate"),
        "{}",
        refused.err
    );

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
        chat.err.contains("PR Watch waits for its pace gate"),
        "{}",
        chat.err
    );

    let yours = w.folder("orders-yours");
    let config = w.s.state().join("config.json");
    let mut kept: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    kept["repos"][0]["folder"] = json!(yours.to_str().unwrap());
    fs::write(&config, kept.to_string()).unwrap();
    let press = |key: &str| {
        let pr = key
            .parse::<prw_types::prkey::PrKey>()
            .unwrap_or_else(|_| prw_types::prkey::PrKey::empty(prw_types::PrNumber::default()));
        prw_backend::usagepress::UsagePress::open_mine_typed(&server.runtime, &pr)
    };
    let bad = press("orders").unwrap_err();
    assert_eq!(bad.kind, prw_answers::refusal::RefusalKind::BadInput);
    assert_eq!(bad.words, "no PR named");
    let free = press("orders#203").unwrap_err();
    assert_eq!(free.kind, prw_answers::refusal::RefusalKind::Conflict);
    assert!(free.words.contains("no limit holds it"), "{}", free.words);
    let opened = press("orders#202").unwrap();
    assert_eq!(opened, "Your session on orders #202 is open");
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
    let again = press("orders#202").unwrap_err();
    assert_eq!(again.kind, prw_answers::refusal::RefusalKind::Conflict);
    assert!(again.words.contains("runs already"), "{}", again.words);
    assert_eq!(
        api(&server, "/api/status")["repos"][0]["prs"][0]["queued"]["usageWait"]["limit"],
        "pace gate",
        "the PR stays in line"
    );
    server.stop();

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
            "Can't read your Claude plan's usage: HTTP 404"
        );
        server.stop();
    }

    let server = usage_server(&w, T_80, &address);
    let tab = api(&server, "/api/usage");
    assert_eq!(tab["failed"], Value::Null);
    assert!(
        tab["lines"][1].as_str().unwrap().ends_with("read 13:20"),
        "{tab}"
    );
    server.stop();
}
