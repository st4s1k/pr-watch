//! Settings › Usage shows the limits a Save will write. Ticking "Read my plan's usage" with no limit set saves Week 20 %
//! and both stops at 90 % (`prw_settings::apply`). The page names the same numbers on its lists (`data-start`), and its
//! script fills the lists with them at the tick, so the lists never say "No limit" and "Off" over a Save that writes
//! limits. A search that draws only some of the lists names none: a fill of some would make Save skip the others. The
//! script's fill itself has no test: page tests are parked.
use crate::common;

use std::fs;

use common::server::Server;
use common::usageworld::world;
use common::World;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const LIMITS: [&str; 4] = ["week", "stop_week", "stop_window", "window"];

/// The list of the limit `limit` as the page draws it, from its tag to its end.
fn list_of<'a>(html: &'a str, limit: &str) -> Option<&'a str> {
    let from = html.find(&format!("<select id=\"f-usage_{limit}\""))?;
    Some(&html[from..from + html[from..].find("</select>")?])
}

/// What that list fills itself with at the tick, if anything. The number is one of the list's own choices.
fn start_of(html: &str, limit: &str) -> Option<i64> {
    let list = list_of(html, limit).unwrap_or_else(|| panic!("no list for {limit}: {html}"));
    let tag = &list[..list.find('>').expect("the tag's end")];
    let number = tag.split("data-start=\"").nth(1)?.split('"').next()?;
    assert!(
        list.contains(&format!("<option value=\"{number}\"")),
        "the list can show its start: {list}"
    );
    Some(number.parse().expect("a number"))
}

#[test]
fn the_lists_name_the_limits_the_read_starts_with_and_save_writes_the_same() {
    let w = World::new(CONFIG);
    world(&w); // gh answers for the login and the repo, so the save is not refused
    let server = Server::start(&w.s, &[]);
    let html = server.page("/settings/usage").body;
    let shown = LIMITS.map(|limit| start_of(&html, limit));
    assert_eq!(shown, [Some(20), Some(90), Some(90), None]);
    assert!(
        html.contains("picks Week 20 % and both stops at 90 %."),
        "the switch's help names the same numbers: {html}"
    );

    // a search draws the Week list without the stops: no list names a start, so Save still picks all three
    let found = server.page("/settings/usage?find=plan").body;
    assert!(list_of(&found, "stop_week").is_none(), "{found}");
    assert_eq!(start_of(&found, "week"), None, "{found}");

    let form = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "usage": {"read": true}});
    let saved = server
        .api("POST", "/api/config", &json!({"config": form}))
        .json();
    assert_eq!(saved["ok"], true, "{saved}");
    let config: Value =
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    let written = LIMITS.map(|limit| config["usage"][limit].as_i64());
    assert_eq!(written, shown, "the page shows what Save writes: {config}");
}
