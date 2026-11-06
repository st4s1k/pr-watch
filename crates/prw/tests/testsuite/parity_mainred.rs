//! Parity of the old app's mainred (bin/mainred/): main's own CI is read for every repo at each check and kept with the
//! repo (`repos[].mainCi`, the dot before its name), and a repo's main going red, and green again, is told once each.
//! One scenario through `prw serve` with the fake gh and the stand-in for notifications: green (a first sight tells
//! nothing), red, red again, a read that fails, green again.
use crate::common;

use common::ghworld::{answer, open_prs_with};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

use super::parity_loop::{get, lines, serve};

const CONFIG: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#;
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
