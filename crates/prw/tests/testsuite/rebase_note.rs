//! The note "Auto-rebase is on: rebased at the next check" (rebase.js `note`) shows only where Auto-rebase will really
//! do it: Behind main, or Fixing with no fix session alive. Never in Your call. The page's own code runs in Chrome.
use crate::common::browser;
use crate::common::server::Server;

use serde_json::Value;
use testkit::Sandbox;

fn page(script: &str) -> Option<Value> {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let server = Server::start(&s, &[]);
    let got = browser::run(&server, "/gallery", script);
    server.stop();
    got
}

#[test]
fn the_note_shows_only_where_auto_rebase_will_do_it() {
    let Some(got) = page(
        r#"window.state = {autoRebase: {on: true, running: []}, watcher: {interval: 300}, autoReview: {hours: {}}};
        const pr = more => Object.assign({repo: "acme-orders", number: 182, behindMain: {main: "302518f", behind: 1}, live: []}, more);
        const shows = p => rebaseUi.note(p).includes("Auto-rebase is on");
        return {behind: shows(pr({state: "behind_main"})), call: shows(pr({state: "your_call"})),
          fixing: shows(pr({state: "fixing"})), live: shows(pr({state: "fixing", live: [{fix: true}]}))};"#,
    ) else {
        return;
    };
    assert_eq!(got["behind"], true, "{got}");
    assert_eq!(got["call"], false, "{got}");
    assert_eq!(
        got["fixing"], true,
        "no fix session: Auto-rebase frees it: {got}"
    );
    assert_eq!(got["live"], false, "{got}");
}
