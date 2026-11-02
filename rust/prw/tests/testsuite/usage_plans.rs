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
const WEEK: &str = r#""seven_day": {"utilization": 37, "resets_at": "2026-11-08T00:00:00+00:00"}"#;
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
