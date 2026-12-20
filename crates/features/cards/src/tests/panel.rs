use prw_types::clock;
use serde_json::{json, Value};

use super::Panel;

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn pr(number: u32, turn: &str) -> Value {
    let (section, tag, needs) = match turn {
        "me" => (
            "in_review",
            Some(json!({"words": "Asks you", "tone": "amber"})),
            true,
        ),
        "ready" => (
            "in_review",
            Some(json!({"words": "Ready to approve", "tone": "green"})),
            true,
        ),
        "reviewing" => (
            "in_review",
            Some(json!({"words": "Reviewing", "tone": "blue"})),
            false,
        ),
        "queued" => (
            "in_review",
            Some(json!({"words": "Queued", "tone": "muted"})),
            false,
        ),
        _ => (
            "in_review",
            Some(json!({"words": "Changes asked", "tone": "muted"})),
            false,
        ),
    };
    json!({
        "repo": "api", "number": number, "title": format!("PR {number}"),
        "url": format!("https://github.com/acme/api/pull/{number}"), "section": section,
        "tag": tag, "needsYou": needs, "move": true,
        "reason": "waits", "activeAt": "2026-11-23T10:00:00Z", "author": "lena", "authorName": "Lena Kim",
        "lines": number * 10, "ci": {"state": "green"}, "queued": null, "background": null, "lock": null,
        "liveLock": false,
    })
}

fn mine(number: u32, needs: bool) -> Value {
    json!({
        "repo": "api", "number": number, "title": format!("Mine {number}"),
        "url": format!("https://github.com/acme/api/pull/{number}"), "activeAt": "2026-11-23T10:00:00Z",
        "mineState": {"kind": "waiting", "needs": needs, "word": "waiting", "colour": "grey", "rank": 5},
    })
}

fn state(prs: &[Value], my: &[Value]) -> Value {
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
    let panel = Panel::of(&state(&prs, &[mine(9, true), mine(10, false)]), now());
    assert_eq!(panel["yourTurn"], 3, "Ready needs you too");
    assert_eq!(panel["needsYou"], 1);
    assert_eq!(panel["count"], 4);
    assert_eq!(panel["line"], "1 needs your call · 3 PRs need you");
    assert_eq!(
        panel["panelLine"], "1 needs your call",
        "the tile says needs you"
    );
}

#[test]
fn the_line_says_when_nothing_waits_or_it_is_not_set_up() {
    let panel = Panel::of(&state(&[pr(1, "author")], &[]), now());
    assert_eq!(panel["count"], 0);
    assert_eq!(panel["line"], "Nothing waits for you");

    let mut fresh = state(&[], &[]);
    fresh["configured"] = json!(false);
    assert_eq!(Panel::of(&fresh, now())["line"], "Not set up yet");

    let one = Panel::of(
        &state(&[pr(1, "me")], &[mine(2, true), mine(3, true)]),
        now(),
    );
    assert_eq!(one["line"], "2 need your call · 1 PR needs you");
}

#[test]
fn the_icon_look_is_a_badge_a_dot_and_grey() {
    let quiet = Panel::of(&state(&[], &[]), now());
    assert_eq!(
        quiet["look"],
        json!({"badge": null, "dot": false, "grey": false})
    );

    let mut off = state(&[], &[]);
    off["watcher"]["off"] = json!({"since": "2026-11-23T10:00:00Z"});
    let look = &Panel::of(&off, now())["look"];
    assert_eq!(look["badge"], "off", "shut down: the red power badge");
    assert_eq!(look["grey"], true);

    let mut manual = state(&[], &[]);
    manual["watcher"]["manual"] = json!(true);
    let look = &Panel::of(&manual, now())["look"];
    assert_eq!(look["grey"], true, "Manual only greys it");
    assert!(look["badge"].is_null());

    let mut paused = state(&[], &[]);
    paused["watcher"]["paused"] = json!({"since": "2026-11-23T10:00:00Z", "text": "no network"});
    assert_eq!(Panel::of(&paused, now())["look"]["grey"], true);

    let mut critical = state(&[], &[]);
    critical["errors"] = json!({"open": 1, "worst": "critical"});
    let look = &Panel::of(&critical, now())["look"];
    assert_eq!(look["dot"], true, "a critical error: the red mark");
    assert_eq!(look["grey"], false);

    let mut minor = state(&[], &[]);
    minor["errors"] = json!({"open": 2, "worst": "warning"});
    assert_eq!(Panel::of(&minor, now())["look"]["dot"], false);
}

#[test]
fn the_tip_names_the_state_in_full() {
    let mut off = state(&[], &[]);
    off["watcher"]["off"] = json!({"since": "2026-11-23T10:00:00Z"});
    let tip = Panel::of(&off, now())["tip"].as_str().unwrap().to_string();
    assert!(tip.starts_with("PR Watch: shut down since "), "{tip}");

    let mut manual = state(&[pr(1, "me")], &[]);
    manual["watcher"]["manual"] = json!(true);
    manual["errors"] = json!({"open": 1, "worst": "critical"});
    assert_eq!(
        Panel::of(&manual, now())["tip"],
        "PR Watch: 1 PR needs you · Manual · a critical error: see Errors"
    );
}

#[test]
fn the_state_words_are_short() {
    let words = |panel: &Value| panel["state"]["text"].as_str().unwrap().to_string();
    assert_eq!(words(&Panel::of(&state(&[], &[]), now())), "2 min ago");

    let mut never = state(&[], &[]);
    never["watcher"]["lastFinished"] = Value::Null;
    assert_eq!(words(&Panel::of(&never, now())), "no check yet");

    let mut checking = state(&[], &[]);
    checking["watcher"]["checking"] = json!(true);
    assert_eq!(words(&Panel::of(&checking, now())), "Checking");

    let mut down = state(&[], &[]);
    down["health"] = json!({"level": "amber", "kind": "down", "text": "Can't reach GitHub · VPN?"});
    let panel = Panel::of(&down, now());
    assert_eq!(words(&panel), "Can't reach GitHub · VPN?");
    assert_eq!(panel["state"]["tone"], "amber");

    let mut off = state(&[], &[]);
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
    let panel = Panel::of(&state(&prs, &[mine(9, false)]), now());
    let ids: Vec<&str> = panel["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tile| tile["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["me", "reviewing", "queued", "mine"]);
    assert_eq!(tile(&panel, "me")["count"], 2, "your turn and ready");
    assert_eq!(tile(&panel, "me")["caption"], "Needs you");
    assert_eq!(tile(&panel, "reviewing")["caption"], "Reviewing now");
    assert_eq!(tile(&panel, "queued")["count"], 2);
    assert_eq!(tile(&panel, "mine")["caption"], "My PRs · private reviews");
    assert_eq!(
        tile(&panel, "mine")["count"],
        1,
        "the count stays on the tile"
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
    let panel = Panel::of(&state(&prs, &[]), now());
    let me = tile(&panel, "me");
    assert_eq!(me["count"], 8);
    assert_eq!(me["rows"].as_array().unwrap().len(), 5);
    assert_eq!(me["more"], 3);
}

#[test]
fn the_switches_follow_the_state() {
    let mut on = state(&[], &[]);
    on["autoReview"] = json!({
        "enabled": false,
        "hours": {"on": true, "from": "09:00", "to": "18:00", "afterEvery": 3600},
    });
    let panel = Panel::of(&on, now());
    let switches = panel["switches"].as_array().unwrap();
    let word = |id: &str| switches.iter().find(|one| one["id"] == id).unwrap().clone();
    assert_eq!(word("auto-review")["on"], false);
    assert_eq!(word("auto-review")["name"], "Automatic review");
    assert_eq!(word("notify")["on"], true);
    assert_eq!(word("working-hours")["on"], true);
    assert_eq!(
        word("working-hours")["name"],
        "Working hours \u{b7} 09:00\u{2013}18:00"
    );
    assert!(switches.iter().all(|one| one["id"] != "auto-rebase"));
    assert!(switches.iter().all(|one| one["id"] != "mine-review"));
    assert_eq!(switches.len(), 3);
}

#[test]
fn the_picker_has_the_page_presets_and_the_one_in_force() {
    let panel = Panel::of(&state(&[], &[]), now());
    assert_eq!(panel["interval"], 60);
    let seconds: Vec<i64> = panel["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|preset| preset["seconds"].as_i64().unwrap())
        .collect();
    assert_eq!(seconds, [0, 60, 300, 900, 1800, 3600]);
    assert_eq!(panel["presets"][0]["text"], "Manual");
}

#[test]
fn after_hours_and_working_hours_are_forwarded_to_the_panel() {
    let base = Panel::of(&state(&[], &[]), now());
    assert!(base["afterHours"].is_null());
    assert_eq!(
        base["hours"],
        json!({"on": false, "from": "08:00", "to": "19:00", "afterEvery": 3600})
    );

    let mut night = state(&[], &[]);
    night["watcher"]["afterHours"] =
        json!({"every": 900, "next": "2026-11-23T22:15:00Z", "from": "08:00"});
    night["autoReview"]["hours"] =
        json!({"on": true, "from": "08:00", "to": "19:00", "afterEvery": 900});
    let panel = Panel::of(&night, now());
    assert_eq!(
        panel["afterHours"],
        json!({"every": 900, "next": "2026-11-23T22:15:00Z", "from": "08:00"})
    );
    assert_eq!(
        panel["hours"],
        json!({"on": true, "from": "08:00", "to": "19:00", "afterEvery": 900})
    );
}

#[test]
fn a_review_that_runs_is_named_for_quit() {
    let mut running = state(&[pr(3, "reviewing")], &[]);
    running["background"] = json!({"running": ["api#3"]});
    assert_eq!(Panel::of(&running, now())["running"], json!(["api #3"]));
    assert_eq!(Panel::of(&state(&[], &[]), now())["running"], json!([]));
}

fn theirs(repo: &str, number: u32, title: &str, turn: &str, lines: u32, reason: &str) -> Value {
    let mut one = pr(number, turn);
    one["repo"] = json!(repo);
    one["title"] = json!(title);
    one["lines"] = json!(lines);
    one["reason"] = json!(reason);
    one["url"] = json!(format!("https://github.com/acme/{repo}/pull/{number}"));
    one
}

fn yours(repo: &str, number: u32, title: &str, needs: bool, word: &str, colour: &str) -> Value {
    json!({
        "repo": repo, "number": number, "title": title,
        "url": format!("https://github.com/acme/{repo}/pull/{number}"), "activeAt": "2026-11-23T10:00:00Z",
        "mineState": {"kind": "waiting", "needs": needs, "word": word, "colour": colour, "rank": if needs { 1 } else { 5 }},
    })
}

fn working_day() -> Value {
    let mut answer = state(
        &[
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
        &[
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

fn shut_down() -> Value {
    let mut answer = working_day();
    answer["watcher"]["off"] = json!({"since": "2026-11-23T10:30:00Z"});
    answer["health"] =
        json!({"level": "grey", "kind": "off", "text": "Off", "since": "2026-11-23T10:30:00Z"});
    answer["errors"] = json!({"open": 1, "worst": "critical"});
    answer
}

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
    assert_eq!(at(&Panel::of(&state(&[], &[]), now())), json!(finished));

    let mut checking = state(&[], &[]);
    checking["watcher"]["checking"] = json!(true);
    assert_eq!(at(&Panel::of(&checking, now())), Value::Null);

    let mut never = state(&[], &[]);
    never["watcher"]["lastFinished"] = Value::Null;
    assert_eq!(at(&Panel::of(&never, now())), Value::Null);

    let mut down = state(&[], &[]);
    down["health"] = json!({"level": "amber", "kind": "down", "text": "Can't reach GitHub · VPN?"});
    assert_eq!(at(&Panel::of(&down, now())), Value::Null);
}

#[test]
fn the_panel_line_leaves_your_turn_to_its_tile() {
    let panel = Panel::of(&state(&[pr(1, "me"), pr(2, "me")], &[]), now());
    assert_eq!(panel["panelLine"], "", "the tile already says 2 needs you");
    assert_eq!(panel["line"], "2 PRs need you", "the menu has no tiles");
    assert_eq!(panel["tip"], "PR Watch: 2 PRs need you");

    let quiet = Panel::of(&state(&[pr(1, "author")], &[]), now());
    assert_eq!(quiet["panelLine"], "Nothing waits for you");
}

#[test]
fn the_counts_agree() {
    use prw_core::githost::MockGitHost;
    use prw_pr::engine::{Ctx, PR};
    use prw_pr::event::PrEvent;
    use prw_pr::picture::{Picture, Review};
    use prw_pr::pr::Pr;
    use prw_pr::request::PullRequest;
    use prw_store::registry::Registry;
    use prw_store::{keep, store};

    let dir = std::env::temp_dir().join(format!("prw-cards-counts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/api", "name": "api"}]}).to_string(),
    )
    .unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now_ts = now();
    let head = "a".repeat(40);

    let seed = |conn: &mut prw_store::store::Db, key: &str, mut pic: Picture| {
        pic.key = key.into();
        pic.mine = false;
        keep::Keep::on(conn)
            .put_picture(PR, key, now_ts, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = Ctx {
            conn,
            state_dir: &state_dir,
            reg: &reg,
            now: now_ts,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
            pictures: prw_pr::pictureshelf::PictureShelf::new(),
        };
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
        let loaded = PullRequest::load(&ctx, key).unwrap();
        loaded
            .enter(&mut ctx, Pr::InReview, prw_core::table::Who::Check, "open")
            .unwrap();
    };

    let ready_pic = Picture {
        head: Some(head.parse().unwrap()),
        reviews: vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            head: None,
            mine: true,
            by_a_person: false,
            url: String::new(),
            at: String::new(),
            lock: None,
        }],
        ..Picture::default()
    };
    seed(&mut conn, "api#1", ready_pic);
    keep::Keep::on(&conn)
        .note_put("review-offered", "api#1", &head)
        .unwrap();

    let stopped_pic = Picture {
        head: Some(head.parse().unwrap()),
        reviews: vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            head: None,
            mine: true,
            by_a_person: false,
            url: String::new(),
            at: String::new(),
            lock: None,
        }],
        ..Picture::default()
    };
    seed(&mut conn, "api#2", stopped_pic);
    keep::Keep::on(&conn)
        .note_put(
            "review-stopped",
            "api#2",
            &json!({"head": head}).to_string(),
        )
        .unwrap();

    let mut asked_pic = Picture::default();
    asked_pic.flags.review_requested = true;
    seed(&mut conn, "api#3", asked_pic);

    let mut changes_pic = Picture::default();
    changes_pic.reviews.push(Review {
        by: "me".into(),
        state: "CHANGES_REQUESTED".into(),
        head: None,
        mine: true,
        by_a_person: false,
        url: String::new(),
        at: String::new(),
        lock: None,
    });
    changes_pic.checks.failing = 1;
    seed(&mut conn, "api#4", changes_pic);

    let status = crate::status::Status::of(&state_dir, &conn, &reg);
    let summary = status.summary().unwrap();
    let answer = status
        .json(now_ts, Some(&MockGitHost::new()), &|_| Vec::new())
        .unwrap();
    let bands = crate::reviewband::ReviewBand::window(&answer, now_ts);
    let in_review = bands["bands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "in_review")
        .unwrap();
    let panel = Panel::of(&answer, now_ts);

    assert_eq!(in_review["needs"], 2);
    assert_eq!(panel["yourTurn"], 2);
    assert_eq!(summary["yourTurn"], 2);
}

#[test]
fn the_panel_is_manual_by_the_watchers_own_answer_not_its_daytime_interval() {
    let mut night = state(&[], &[]);
    night["watcher"]["interval"] = json!(60);
    night["watcher"]["manual"] = json!(true);
    let panel = Panel::of(&night, now());
    assert_eq!(panel["manual"], true);
    assert_eq!(panel["look"]["grey"], true);
    assert_eq!(panel["interval"], 60);

    let mut day = state(&[], &[]);
    day["watcher"]["interval"] = json!(0);
    day["watcher"]["manual"] = json!(false);
    let panel = Panel::of(&day, now());
    assert_eq!(panel["manual"], false);
    assert_eq!(panel["look"]["grey"], false);
}

#[test]
fn panel_reads_update_status_from_its_typed_argument_not_answer_json() {
    use prw_answers::panel::PanelUpdate;
    use prw_answers::updates::UpdateStatus;

    let mut answer = state(&[], &[]);
    answer.as_object_mut().unwrap().remove("update");

    let offered = UpdateStatus {
        version: "v1.9.0".into(),
        behind: 1,
        new_version: Some("v2.0.0".into()),
    };
    let panel = Panel::of_typed(&answer, &offered, now(), true);
    assert_eq!(panel.version, "v1.9.0");
    assert_eq!(
        panel.update,
        Some(PanelUpdate {
            version: "v2.0.0".into()
        })
    );

    let current = UpdateStatus {
        version: "v1.9.0".into(),
        behind: 0,
        new_version: Some("v2.0.0".into()),
    };
    let panel = Panel::of_typed(&answer, &current, now(), true);
    assert_eq!(panel.version, "v1.9.0");
    assert_eq!(panel.update, None);
}

#[test]
fn of_icon_matches_of_typed_for_paused_off_critical_and_update() {
    let mut paused = state(&[pr(1, "me")], &[mine(2, true)]);
    paused["watcher"]["paused"] = json!({"since": "2026-11-23T11:30:00Z"});
    paused["errors"] = json!({"open": 2, "worst": "critical"});
    let update = prw_answers::updates::UpdateStatus {
        behind: 1,
        new_version: Some("v2.0.0".into()),
        ..Default::default()
    };
    let full = Panel::of_typed(&paused, &update, now(), true);
    let icon = Panel::of_icon(&super::IconInputs {
        configured: true,
        your_turn: 1,
        needs_you: 1,
        watcher: &paused["watcher"],
        errors_open: 2,
        errors_worst: Some("critical"),
        update: &update,
        plus_migration: false,
        now: now(),
    });
    assert_eq!(icon.look, full.look);
    assert_eq!(icon.count, full.count);
    assert_eq!(icon.tip, full.tip);
    assert_eq!(icon.line, full.line);
    assert_eq!(icon.update, full.update);
    assert_eq!(icon.errors, full.errors);
}
