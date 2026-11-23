use prw_core::clock;
use serde_json::{json, Value};

use super::Panel;

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0"); // the same on every Mac, and in the windows' worlds
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

/// An open PR of someone else in `turn`.
fn pr(number: u32, turn: &str) -> Value {
    json!({
        "repo": "api", "number": number, "title": format!("PR {number}"),
        "url": format!("https://github.com/acme/api/pull/{number}"), "turn": turn,
        "reason": "waits", "activeAt": "2026-11-23T10:00:00Z", "author": "lena", "authorName": "Lena Kim",
        "lines": number * 10, "ci": {"state": "green"}, "queued": null, "background": null, "lock": null,
        "liveLock": false,
    })
}

/// A PR of yours, which needs your call when `needs`.
fn mine(number: u32, needs: bool) -> Value {
    json!({
        "repo": "api", "number": number, "title": format!("Mine {number}"),
        "url": format!("https://github.com/acme/api/pull/{number}"), "activeAt": "2026-11-23T10:00:00Z",
        "mineState": {"kind": "waiting", "needs": needs, "word": "waiting", "colour": "grey", "rank": 5},
    })
}

/// The whole state of a quiet, set-up watcher with `prs` and `myPrs`.
fn state(prs: Vec<Value>, my: Vec<Value>) -> Value {
    json!({
        "configured": true, "loading": false,
        "repos": [{"name": "api", "prs": prs}], "myPrs": my,
        "watcher": {"off": null, "paused": null, "interval": 60, "checking": false, "lastFinished": "2026-11-23T11:58:00Z", "notify": true},
        "health": {"level": "green", "kind": "ok", "text": "OK", "detail": ""},
        "errors": {"open": 0, "worst": null},
        "autoReview": {"enabled": true}, "autoRebase": {"on": false, "running": []},
        "mineReview": {"on": true}, "update": null,
    })
}

fn tile<'a>(panel: &'a Value, id: &str) -> &'a Value {
    panel["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tile| tile["id"] == id)
        .unwrap()
}

#[test]
fn the_count_is_your_turn_and_what_needs_your_call() {
    let prs = vec![pr(1, "me"), pr(2, "me"), pr(3, "ready"), pr(4, "author")];
    let panel = Panel::of(&state(prs, vec![mine(9, true), mine(10, false)]), now());
    assert_eq!(panel["yourTurn"], 2, "Ready is not your turn");
    assert_eq!(panel["needsYou"], 1);
    assert_eq!(panel["count"], 3);
    assert_eq!(panel["line"], "1 needs your call · 2 PRs: your turn");
}

#[test]
fn the_line_says_when_nothing_waits_or_it_is_not_set_up() {
    let panel = Panel::of(&state(vec![pr(1, "author")], vec![]), now());
    assert_eq!(panel["count"], 0);
    assert_eq!(panel["line"], "Nothing waits for you");

    let mut fresh = state(vec![], vec![]);
    fresh["configured"] = json!(false);
    assert_eq!(Panel::of(&fresh, now())["line"], "Not set up yet");

    let one = Panel::of(
        &state(vec![pr(1, "me")], vec![mine(2, true), mine(3, true)]),
        now(),
    );
    assert_eq!(one["line"], "2 need your call · 1 PR: your turn");
}

#[test]
fn the_icon_look_is_a_badge_a_dot_and_grey() {
    let quiet = Panel::of(&state(vec![], vec![]), now());
    assert_eq!(
        quiet["look"],
        json!({"badge": null, "dot": false, "grey": false})
    );

    let mut off = state(vec![], vec![]);
    off["watcher"]["off"] = json!({"since": "2026-11-23T10:00:00Z"});
    let look = &Panel::of(&off, now())["look"];
    assert_eq!(look["badge"], "off", "shut down: the red power badge");
    assert_eq!(look["grey"], true);

    let mut manual = state(vec![], vec![]);
    manual["watcher"]["interval"] = json!(0);
    let look = &Panel::of(&manual, now())["look"];
    assert_eq!(look["grey"], true, "Manual only greys it");
    assert!(look["badge"].is_null());

    let mut paused = state(vec![], vec![]);
    paused["watcher"]["paused"] = json!({"since": "2026-11-23T10:00:00Z", "text": "no network"});
    assert_eq!(Panel::of(&paused, now())["look"]["grey"], true);

    let mut critical = state(vec![], vec![]);
    critical["errors"] = json!({"open": 1, "worst": "critical"});
    let look = &Panel::of(&critical, now())["look"];
    assert_eq!(look["dot"], true, "a critical error: the red mark");
    assert_eq!(look["grey"], false);

    let mut minor = state(vec![], vec![]);
    minor["errors"] = json!({"open": 2, "worst": "warning"});
    assert_eq!(Panel::of(&minor, now())["look"]["dot"], false);
}

#[test]
fn the_tip_names_the_state_in_full() {
    let mut off = state(vec![], vec![]);
    off["watcher"]["off"] = json!({"since": "2026-11-23T10:00:00Z"});
    let tip = Panel::of(&off, now())["tip"].as_str().unwrap().to_string();
    assert!(tip.starts_with("PR Watch: shut down since "), "{tip}");

    let mut manual = state(vec![pr(1, "me")], vec![]);
    manual["watcher"]["interval"] = json!(0);
    manual["errors"] = json!({"open": 1, "worst": "critical"});
    assert_eq!(
        Panel::of(&manual, now())["tip"],
        "PR Watch: 1 PR: your turn · Manual · a critical error: see Errors"
    );
}

#[test]
fn the_state_words_are_short() {
    let words = |panel: &Value| panel["state"]["text"].as_str().unwrap().to_string();
    assert_eq!(
        words(&Panel::of(&state(vec![], vec![]), now())),
        "2 min ago"
    );

    let mut never = state(vec![], vec![]);
    never["watcher"]["lastFinished"] = Value::Null;
    assert_eq!(words(&Panel::of(&never, now())), "no check yet");

    let mut checking = state(vec![], vec![]);
    checking["watcher"]["checking"] = json!(true);
    assert_eq!(words(&Panel::of(&checking, now())), "Checking");

    let mut down = state(vec![], vec![]);
    down["health"] = json!({"level": "amber", "kind": "down", "text": "Can't reach GitHub · VPN?"});
    let panel = Panel::of(&down, now());
    assert_eq!(words(&panel), "Can't reach GitHub · VPN?");
    assert_eq!(panel["state"]["tone"], "amber");

    let mut off = state(vec![], vec![]);
    off["watcher"]["off"] = json!({"since": "2026-11-23T10:00:00Z"});
    let panel = Panel::of(&off, now());
    assert_eq!(words(&panel), "Shut down");
    assert_eq!(panel["state"]["off"], true);
    assert!(panel["state"]["since"].is_string());
}

#[test]
fn four_tiles_count_and_list_their_rows() {
    let prs = vec![
        pr(1, "me"),
        pr(2, "ready"),
        pr(3, "reviewing"),
        pr(4, "queued"),
        pr(5, "queued"),
    ];
    let panel = Panel::of(&state(prs, vec![mine(9, false)]), now());
    let ids: Vec<&str> = panel["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tile| tile["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["me", "reviewing", "queued", "mine"]);
    assert_eq!(tile(&panel, "me")["count"], 2, "your turn and ready");
    assert_eq!(tile(&panel, "me")["caption"], "Your turn · 2");
    assert_eq!(tile(&panel, "reviewing")["caption"], "Reviewing now · 1");
    assert_eq!(tile(&panel, "queued")["count"], 2);
    assert_eq!(
        tile(&panel, "mine")["caption"],
        "My PRs · 1 · private reviews"
    );
    let rows = tile(&panel, "me")["rows"].as_array().unwrap();
    assert_eq!(rows[0]["number"], 1, "the smallest first");
    assert_eq!(rows[0]["right"]["text"], "#1");
    assert_eq!(rows[1]["right"]["text"], "ready", "ready for your approval");
    assert_eq!(rows[1]["right"]["tone"], "green");
    assert_eq!(rows[0]["url"], "https://github.com/acme/api/pull/1");
}

#[test]
fn a_list_stops_at_five_and_counts_the_rest() {
    let prs: Vec<Value> = (1..=8).map(|n| pr(n, "me")).collect();
    let panel = Panel::of(&state(prs, vec![]), now());
    let me = tile(&panel, "me");
    assert_eq!(me["count"], 8);
    assert_eq!(me["rows"].as_array().unwrap().len(), 5);
    assert_eq!(me["more"], 3);
}

#[test]
fn the_switches_follow_the_state() {
    let mut on = state(vec![], vec![]);
    on["autoReview"] = json!({"enabled": false});
    on["autoRebase"] = json!({"on": true, "running": []});
    let panel = Panel::of(&on, now());
    let switches = panel["switches"].as_array().unwrap();
    let word = |id: &str| switches.iter().find(|one| one["id"] == id).unwrap().clone();
    assert_eq!(word("auto-review")["on"], false);
    assert_eq!(word("auto-review")["name"], "Automatic review");
    assert_eq!(word("notify")["on"], true);
    assert_eq!(word("auto-rebase")["on"], true);
    assert_eq!(word("mine-review")["on"], true);
    assert_eq!(switches.len(), 4);
}

#[test]
fn the_picker_has_the_page_presets_and_the_one_in_force() {
    let panel = Panel::of(&state(vec![], vec![]), now());
    assert_eq!(panel["interval"], 60);
    let seconds: Vec<i64> = panel["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|preset| preset["seconds"].as_i64().unwrap())
        .collect();
    assert_eq!(seconds, [0, 60, 300, 900, 1800, 3600]);
    assert_eq!(panel["presets"][0]["text"], "manual");
}

#[test]
fn a_review_that_runs_is_named_for_quit() {
    let mut running = state(vec![pr(3, "reviewing")], vec![]);
    running["background"] = json!({"running": ["api#3"]});
    assert_eq!(Panel::of(&running, now())["running"], json!(["api #3"]));
    assert_eq!(
        Panel::of(&state(vec![], vec![]), now())["running"],
        json!([])
    );
}

/// A PR of someone else with a title, its repo, its size and the words of its row.
fn theirs(repo: &str, number: u32, title: &str, turn: &str, lines: u32, reason: &str) -> Value {
    let mut one = pr(number, turn);
    one["repo"] = json!(repo);
    one["title"] = json!(title);
    one["lines"] = json!(lines);
    one["reason"] = json!(reason);
    one["url"] = json!(format!("https://github.com/acme/{repo}/pull/{number}"));
    one
}

/// A PR of yours with its state's word and colour.
fn yours(repo: &str, number: u32, title: &str, needs: bool, word: &str, colour: &str) -> Value {
    json!({
        "repo": repo, "number": number, "title": title,
        "url": format!("https://github.com/acme/{repo}/pull/{number}"), "activeAt": "2026-11-23T10:00:00Z",
        "mineState": {"kind": "waiting", "needs": needs, "word": word, "colour": colour, "rank": if needs { 1 } else { 5 }},
    })
}

/// The panel on a working day: three PRs on your turn, one ready, one that runs, two that wait and three of yours.
fn working_day() -> Value {
    let mut answer = state(
        vec![
            theirs("api", 212, "Cancel an order", "me", 40, "waits for you"),
            theirs(
                "web",
                78,
                "Fix the empty cart on mobile",
                "me",
                12,
                "waits for you",
            ),
            theirs(
                "api",
                219,
                "Add the weekly report",
                "me",
                310,
                "waits for you",
            ),
            theirs(
                "orders",
                301,
                "Retry a failed capture",
                "ready",
                55,
                "approved by Lena",
            ),
            theirs(
                "web",
                80,
                "Cache the price list",
                "reviewing",
                90,
                "reviewing",
            ),
            theirs(
                "api",
                221,
                "Rename the ledger columns",
                "queued",
                480,
                "waits",
            ),
            theirs("orders", 305, "Drop the old export", "queued", 20, "waits"),
        ],
        vec![
            yours(
                "api",
                230,
                "Settle in the evening",
                true,
                "needs you",
                "amber",
            ),
            yours("web", 81, "Tidy the footer", false, "waiting", "grey"),
            yours(
                "orders",
                310,
                "Split the capture job",
                true,
                "fix it",
                "red",
            ),
        ],
    );
    answer["errors"] = json!({"open": 2, "worst": "warning"});
    answer["update"] = json!({"behind": 1, "newVersion": "v1.261.17", "version": "v1.261.16"});
    answer["watcher"]["lastEnd"] = json!("2026-11-23T11:58:40Z");
    answer["watcher"]["steps"] = json!({
        "startedAt": "2026-11-23T11:58:02Z", "endedAt": "2026-11-23T11:58:40Z",
        "steps": [
            {"key": "github", "name": "Read GitHub", "state": "done", "seconds": 11.0, "summary": "9 repos, 19 PRs",
                "atOnce": 4, "lines": [{"text": "billing: 1 PR · 9 s", "amber": false}]},
            {"key": "cards", "name": "Write the cards", "state": "done", "seconds": 5.0, "summary": "19 cards", "atOnce": null, "lines": []},
            {"key": "act", "name": "Act on each PR", "state": "done", "seconds": 12.0, "summary": "", "atOnce": null,
                "lines": [{"text": "Auto-merge: reports #110 not merged: not mergeable", "amber": true}]},
            {"key": "jira", "name": "Read Jira", "state": "done", "seconds": 6.0, "summary": "7 tickets", "atOnce": null, "lines": []},
        ],
    });
    answer
}

/// The panel while shut down, with a critical error open.
fn shut_down() -> Value {
    let mut answer = working_day();
    answer["watcher"]["off"] = json!({"since": "2026-11-23T10:30:00Z"});
    answer["health"] =
        json!({"level": "grey", "kind": "off", "text": "Off", "since": "2026-11-23T10:30:00Z"});
    answer["errors"] = json!({"open": 1, "worst": "critical"});
    answer
}

/// The answers the window's tests and pictures run over (`crates/window/tests/worlds/panel*.json`), written from the real
/// `Panel` so the window parses what `prw` says. `PRW_WORLD_WRITE=1 cargo nextest run -p prw-cards -E 'test(/windows_world/)'`
/// writes them again after a change to the answer.
#[test]
fn the_windows_worlds_are_what_the_panel_answers() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../window/tests/worlds");
    for (name, answer) in [
        ("panel.json", working_day()),
        ("panel-off.json", shut_down()),
    ] {
        let want = format!("{}\n", Panel::of(&answer, now()));
        let file = dir.join(name);
        if std::env::var_os("PRW_WORLD_WRITE").is_some() {
            std::fs::write(&file, &want).unwrap_or_else(|why| panic!("{name}: {why}"));
        }
        let have = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(
            have == want,
            "{name} is not what the panel answers: run with PRW_WORLD_WRITE=1"
        );
    }
}

#[test]
fn the_state_carries_the_time_of_the_last_check_for_the_window_to_count_from() {
    let at = |panel: &Value| panel["state"]["at"].clone();
    let finished = clock::parse("2026-11-23T11:58:00Z").unwrap();
    assert_eq!(
        at(&Panel::of(&state(vec![], vec![]), now())),
        json!(finished)
    );

    let mut checking = state(vec![], vec![]);
    checking["watcher"]["checking"] = json!(true);
    assert_eq!(at(&Panel::of(&checking, now())), Value::Null);

    let mut never = state(vec![], vec![]);
    never["watcher"]["lastFinished"] = Value::Null;
    assert_eq!(at(&Panel::of(&never, now())), Value::Null);

    let mut down = state(vec![], vec![]);
    down["health"] = json!({"level": "amber", "kind": "down", "text": "Can't reach GitHub · VPN?"});
    assert_eq!(at(&Panel::of(&down, now())), Value::Null);
}
