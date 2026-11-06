//! Settings › Usage's chart, end to end: `prw` run as a program in the sandbox with the fake gh, the fake claude and a
//! fake usage address. Each check keeps one point of PR Watch's use of the week every 15 minutes; with a week budget and
//! two points `GET /api/usage` sends the week's and the day's lines (the budget, the go-on line, the use, the zig-zag
//! from now at the usual pace, where the week runs out and where the budget line catches up) with the words under them,
//! and Settings › Usage draws them.
use crate::common;

use common::usageworld::{add_reply, api, plant_log, usage_server, world, PATH, PLAN};
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::FakeJira;

const T0: &str = "2026-11-04T12:00:00Z";
const T_5: &str = "2026-11-04T12:05:00Z";
const T_15: &str = "2026-11-04T12:15:00Z";
const T_30: &str = "2026-11-04T12:30:00Z";
const T_45: &str = "2026-11-04T12:45:00Z";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": false}, "usage": {"read": true, "week": 20, "resume": true}}"#;

fn numbers(a: &Value) -> Vec<f64> {
    a.as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap())
        .collect()
}

fn near(a: &Value, want: f64) {
    let got = a.as_f64().unwrap();
    assert!((got - want).abs() < 0.02, "{got} is not near {want}");
}

fn texts(view: &Value) -> Vec<String> {
    view["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect()
}

fn labels(view: &Value) -> Vec<String> {
    view["xticks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["label"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_chart_draws_the_weeks_use_against_its_budget_and_where_it_goes_from_there() {
    let w = World::new(CONFIG);
    world(&w);
    let fake = FakeJira::start(&[(&format!("GET {PATH}"), PLAN)]);
    let address = format!("{}{PATH}", fake.url);

    // a pass of PR Watch's of 200 units, and yours of 11000: a % of the plan costs about 300 units
    // the start reads no plan (no address): on the fake clock, an hour before the first check, its failed read is old by then
    *w.now.borrow_mut() = "2026-11-04T11:00:00Z".into();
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
    plant_log(&w, &claude, 40);
    plant_log(&w, "yours", 2200);

    let (args, log) = (w.log("c-args"), w.log("c"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([
        ("PRW_PLAN_ADDRESS", address.as_str()),
        ("PRW_PLAN_TOKEN", "token"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
    ]);
    let check = |at: &str| {
        *w.now.borrow_mut() = at.into();
        let run = w.run(&env, "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    let chart_at = |at: &str| {
        let server = usage_server(&w, at, &address);
        let tab = api(&server, "/api/usage");
        let page = server.page("/settings/usage/numbers").body;
        server.stop();
        (tab["chart"].clone(), page)
    };

    // no point kept yet, then one: nothing to draw
    assert!(chart_at(T0).0.is_null(), "no point yet");
    check(T0);
    let (one, page) = chart_at(T_5);
    assert!(one.is_null(), "one point is not a line: {one}");
    assert!(!page.contains("uchart"), "{page}");

    // a check 5 minutes later keeps no point; every 15 minutes keeps one
    check(T_5);
    add_reply(&w, &claude, "m2", 60);
    check(T_15);
    add_reply(&w, &claude, "m3", 60);
    check(T_30);
    add_reply(&w, &claude, "m4", 60);

    let (chart, page) = chart_at(T_45);
    let week = &chart["week"];
    assert_eq!(week["name"], "Week");
    assert_eq!(
        (week["ymin"].as_i64(), week["ymax"].as_i64()),
        (Some(0), Some(20))
    );
    assert_eq!(numbers(&week["yticks"]), [0.0, 5.0, 10.0, 15.0, 20.0]);
    assert_eq!(
        labels(week),
        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
        "the week's days, from its start"
    );
    // the budget line runs from nothing to the budget, the go-on line ends the gap (1 %) under it
    let budget = week["budget"].as_array().unwrap();
    assert_eq!(numbers(&budget[0]), [0.0, 0.0]);
    assert_eq!(numbers(budget.last().unwrap()), [100.0, 20.0]);
    assert_eq!(
        numbers(week["resume"].as_array().unwrap().last().unwrap()),
        [100.0, 19.0]
    );
    // the use: the three points kept (12:00, 12:15, 12:30) and now (12:45), half-way through the week
    let used = week["used"].as_array().unwrap();
    assert_eq!(used.len(), 4, "{used:?}");
    near(&used[0][0], 50.0);
    near(&week["now"][0], 50.446);
    assert!(week["now"][1].as_f64().unwrap() > used[2][1].as_f64().unwrap());
    // from now at the usual pace: up to the budget line, a wait, up again, and out in the week's last 12 hours
    let zig = week["zig"].as_array().unwrap();
    assert_eq!(zig[0], week["now"], "it starts where the use is now");
    assert_eq!(
        numbers(zig.last().unwrap())[1],
        20.0,
        "it ends at the budget"
    );
    assert_eq!(week["rings"][0]["kind"], "pause");
    assert_eq!(week["rings"][1]["kind"], "go on");
    assert!(week["catch"].is_null(), "the use is under the line");
    let said = texts(week);
    assert!(said[0].starts_with("runs out · Sat "), "{said:?}");
    assert!(
        said[0].ends_with(
            " · at its usual pace, 4 % an hour: passes run under 1 h, then wait about 8 h"
        ),
        "{said:?}"
    );
    assert_eq!(week["out"]["time"], said[0].split(" · ").nth(1).unwrap());

    // the day: this Mac's midnight to midnight, every 3 hours; the next turn is said, no room line with the row on
    let day = &chart["day"];
    assert_eq!(day["name"], "Day");
    assert_eq!(
        labels(day),
        ["00", "03", "06", "09", "12", "15", "18", "21"]
    );
    near(&day["now"][0], 53.125);
    assert_eq!(day["texts"].as_array().unwrap().len(), 1, "{day}");
    let said = texts(day);
    assert!(
        said[0].starts_with("At its usual pace: passes pause about 15:")
            && said[0].contains(", wait about 8 h, go on about "),
        "{said:?}"
    );

    // Settings › Usage draws both views and a pick between them
    for needed in [
        "<svg class=\"uchart\"",
        "aria-label=\"Chart view\"",
        ">Week</option>",
        ">Day</option>",
        "runs out · Sat ",
        "At its usual pace: passes pause about 15:",
    ] {
        assert!(page.contains(needed), "{needed}: {page}");
    }

    // the resume row off: no go-on line, the pass stays under the budget line, and the day says whether one more fits
    let config = w.s.state().join("config.json");
    let set_usage = |key: &str, value: Value| {
        let mut kept: Value =
            serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        kept["usage"][key] = value;
        std::fs::write(&config, kept.to_string()).unwrap();
    };
    set_usage("resume", json!(false));
    let (chart, _) = chart_at(T_45);
    assert!(chart["week"]["resume"].is_null());
    let said = texts(&chart["day"]);
    assert!(
        said[0].starts_with("At its usual pace: passes keep to the budget line from about "),
        "{said:?}"
    );
    assert!(
        said[1].starts_with("next pass fits · about ")
            && said[1].ends_with(" · under the budget line"),
        "{said:?}"
    );

    // use over the line: where the line catches up with it is said and marked, after now
    add_reply(&w, &claude, "m5", 700);
    let (chart, page) = chart_at(T_45);
    let week = &chart["week"];
    let (catch, now) = (
        week["catch"].as_object().unwrap(),
        week["now"][0].as_f64().unwrap(),
    );
    assert!(catch["x"].as_f64().unwrap() > now, "{catch:?}");
    assert!(catch["y"].as_f64().unwrap() > 13.0, "{catch:?}");
    let said = texts(week);
    assert!(
        said.iter().any(|t| t.starts_with("catches up · 22:")
            && t.ends_with(" · if PR Watch uses nothing more")),
        "{said:?}"
    );
    let day = texts(&chart["day"]);
    assert!(
        day[1].starts_with("next pass does not fit · about ")
            && day[1].ends_with(" · over the budget line"),
        "{day:?}"
    );
    assert!(page.contains("catches up · 22:"), "{page}");

    // no week budget, no chart
    set_usage("week", Value::Null);
    let (chart, page) = chart_at(T_45);
    assert!(chart.is_null(), "{chart}");
    assert!(!page.contains("uchart"), "{page}");
}
