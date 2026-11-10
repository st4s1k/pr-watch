//! A handed change the fix session finished (`done` on the card) opens on the My PRs card without the page throwing:
//! the card's `done` is `{did, pushed}` with `pushed` a flag, and the page reads it as one (ui/mineopen/mineopen.js;
//! 2026-11-10 it read a sha and a time that are never sent: "h.done.pushed.slice is not a function").
use crate::common;
use crate::common::fixworld::{at, told, B};

use common::server::Server;
use serde_json::json;

#[test]
fn a_finished_handed_change_opens_on_the_card_and_says_it_is_pushed() {
    let w = told();
    assert_eq!(
        at(&w, B, &["change", "orders", "167", "use the new name"]).code,
        0
    );
    let run = at(
        &w,
        B,
        &[
            "change-done",
            "orders",
            "167",
            "h1",
            "renamed it",
            "--no-code",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&w.s, &[("PRW_NOW", B)]);
    let pr = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
    let script = format!(
        "const PR = {pr};
        return mineGroups.BODIES.change(PR, {{item: PR.handed[0]}}, {{when: at => at}});"
    );
    let Some(got) = common::browser::run(&server, "/", &script) else {
        return;
    };
    let html = got
        .as_str()
        .unwrap_or_else(|| panic!("the page threw: {got}"));
    assert!(
        html.contains("done: renamed it") && html.contains("pushed"),
        "{html}"
    );
}
