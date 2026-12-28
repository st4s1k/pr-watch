use prw_store::registry::Registry;
use prw_types::clock;
use serde_json::{json, Value};

use crate::{Part, Stages};

fn registry() -> Registry {
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    reg
}

fn at() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse("2026-11-23T12:00:00Z").unwrap_or(0)
}

fn answer(map: &Value, part: &Part) -> Value {
    let found_any = map["foundAny"] == true;
    let scene = part.scene(&registry(), found_any).unwrap_or(Value::Null);
    Stages {
        map,
        scene,
        at: at(),
    }
    .answer()
}

fn marks(value: &Value, list: &str) -> Vec<String> {
    value["picture"][list]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| one["mark"].as_str().unwrap_or("").to_string())
        .collect()
}

fn story() -> Value {
    json!({"ok": true, "story": "API-212", "title": "Refunds for lost parcels", "subtasks": [
        {"key": "API-213", "title": "Find the lost parcels", "state": "Planning", "label": "Planning", "since": "2026-11-23T09:00:00Z", "running": true},
        {"key": "API-214", "title": "Send the money back", "state": "Building", "label": "Building", "since": "2026-11-23T10:00:00Z", "running": false},
        {"key": "API-215", "title": "Tell the customer", "state": "Building", "label": "Building", "since": "2026-11-23T10:30:00Z", "running": false},
        {"key": "API-216", "title": "Answer the bank", "state": null, "label": "Not started", "since": null, "running": false},
        {"key": "API-217", "title": "Log the refund", "state": "Done", "label": "Done", "since": "2026-11-22T08:00:00Z", "running": false},
    ]})
}

fn ticket() -> Value {
    json!({"ok": true, "pr": "API-214", "ticket": "API-214", "story": null, "title": "", "partial": false, "keptFrom": "2026-11-23T07:00:00Z",
        "prs": [{"pr": "api#195", "state": "Waits for approval", "label": "Waits for approval"}],
        "done": [
            {"table": "step", "state": "Reading", "label": "Reading", "kind": "session", "last": "2026-11-23T07:00:00Z", "count": 1, "by": "session", "why": ""},
            {"table": "step", "state": "Planning", "label": "Planning", "kind": "session", "last": "2026-11-23T07:10:00Z", "count": 1, "by": "session", "why": ""},
        ],
        "taken": ["step:>Reading", "step:Reading>Planning"],
        "now": {"part": "step", "state": "Building", "label": "Building", "since": "2026-11-23T08:00:00Z", "words": "Build it", "running": true},
        "toGo": [{"part": "step", "state": "Testing", "label": "Testing", "who": "build session"},
                 {"part": "step", "state": "PR open", "label": "PR open", "who": "its PR's sessions"}]})
}

fn pr_open_ticket() -> Value {
    let step = |word: &str, at: &str| json!({"table": "step", "state": word, "label": word, "kind": "session", "last": at, "count": 1, "by": "session", "why": ""});
    let mut map = ticket();
    map["done"] = json!([
        step("Reading", "2026-11-23T07:00:00Z"),
        step("Planning", "2026-11-23T07:10:00Z"),
        step("Building", "2026-11-23T08:00:00Z"),
        step("Testing", "2026-11-23T10:00:00Z"),
    ]);
    map["taken"] = json!([
        "step:>Reading",
        "step:Reading>Planning",
        "step:Planning>Building",
        "step:Building>Testing",
        "step:Testing>PR open"
    ]);
    map["now"] = json!({"part": "step", "state": "PR open", "label": "PR open", "since": "2026-11-23T11:00:00Z", "words": "its PR is open", "running": true});
    map["toGo"] = json!([{"part": "step", "state": "Finishing", "label": "Finishing", "who": "build session \u{b7} delivery"},
        {"part": "step", "state": "Done", "label": "Done", "who": "session ends after 30 min"}]);
    map
}

fn pr() -> Value {
    json!({"ok": true, "pr": "api#195", "ticket": "API-12", "story": null, "partial": false, "keptFrom": "2026-11-23T09:00:00Z",
        "prs": [{"pr": "api#195", "state": "Waits for approval", "label": "Waits for approval"}, {"pr": "api#196", "state": "Merged", "label": "Merged"}],
        "done": [
            {"table": "pr", "state": "In review", "label": "In review", "kind": "session", "last": "2026-11-23T09:00:00Z", "count": 3, "by": "check", "why": "1 finding"},
            {"table": "pr", "state": "Staged", "label": "Staged", "kind": "app", "last": "2026-11-23T09:20:00Z", "count": 1, "by": "app", "why": ""},
            {"table": "pr", "state": "Pushing", "label": "Pushing", "kind": "app", "last": "2026-11-23T09:21:00Z", "count": 1, "by": "app", "why": "pushed a03f047"},
        ],
        "taken": ["pr:>In review", "pr:In review>Staged", "pr:Staged>Pushing", "pr:Pushing>Checks running", "pr:Checks running>Waits for approval"],
        "now": {"part": "pr", "state": "Waits for approval", "label": "Waits for approval", "since": "2026-11-23T09:30:00Z", "words": "5 asked since Nov 23 09:30", "running": false},
        "toGo": [{"part": "pr", "state": "Merging", "label": "Merging", "who": "you"}, {"part": "pr", "state": "Merged", "label": "Merged", "who": "GitHub"}]})
}

fn review() -> Value {
    json!({"ok": true, "pr": "web#78", "title": "", "ticket": null, "story": null, "prs": [], "partial": false,
        "keptFrom": "2026-11-23T09:00:00Z", "review": "web#78", "repo": "web", "number": 78, "author": "Ines Ramos",
        "done": [
            {"table": "review", "state": "Queued", "label": "Queued", "kind": "app", "first": "2026-11-23T09:00:00Z", "last": "2026-11-23T09:00:00Z", "count": 2, "by": "app", "why": "", "rounds": []},
            {"table": "review", "state": "Reviewing now", "label": "Reviewing now", "kind": "session", "first": "2026-11-23T09:05:00Z", "last": "2026-11-23T10:30:00Z", "count": 2, "by": "session", "why": "",
             "rounds": [{"at": "2026-11-23T09:05:00Z", "kind": "review", "outcome": "reviewed"}, {"at": "2026-11-23T10:00:00Z", "kind": "recheck", "outcome": "stopped"}]},
        ],
        "taken": ["review:>Queued", "review:Queued>Reviewing now", "review:Reviewing now>Author's turn"],
        "now": {"part": "review", "state": "Author's turn", "label": "Author's turn", "since": "2026-11-23T11:00:00Z", "words": "the author answers", "running": false},
        "toGo": [{"part": "review", "state": "Queued", "label": "Queued", "who": "the app, on a new push"}, {"part": "review", "state": "Approved", "label": "Approved", "who": "you"}]})
}

fn lit(map: &Value, part: &Part, id: &str) -> String {
    let said = answer(map, part);
    said["picture"]["boxes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|one| one["id"] == id)
        .and_then(|one| one["mark"].as_str())
        .unwrap_or("none")
        .to_string()
}

#[test]
fn a_storys_map_has_no_faint_part() {
    let said = answer(&story(), &Part::Step);
    let faint = |list: &str| {
        marks(&said, list)
            .into_iter()
            .filter(|mark| mark == "off")
            .count()
    };
    assert_eq!((faint("boxes"), faint("arrows")), (0, 0));
    assert!(marks(&said, "boxes")
        .iter()
        .all(|mark| mark == "holds" || mark == "plain"));
    assert!(marks(&said, "arrows").iter().all(|mark| mark == "plain"));
}

#[test]
fn a_box_that_holds_a_subtask_is_lit_with_its_keys_under_it_one_to_a_line() {
    let said = answer(&story(), &Part::Step);
    let boxes = said["picture"]["boxes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let keys = |name: &str| {
        boxes
            .iter()
            .find(|one| one["id"] == name)
            .map(|one| (one["mark"].clone(), one["keys"].clone()))
    };
    assert_eq!(
        keys("step:Building"),
        Some((json!("holds"), json!(["API-214", "API-215"])))
    );
    assert_eq!(
        keys("step:Planning"),
        Some((json!("holds"), json!(["API-213"])))
    );
    assert_eq!(keys("step:Reading"), Some((json!("plain"), json!([]))));
    assert_eq!(said["picture"]["tone"], "");
}

#[test]
fn a_storys_picture_grows_tall_enough_for_every_key() {
    let mut map = story();
    let more: Vec<Value> = (0..12)
        .map(|n| json!({"key": format!("API-3{n}"), "title": "x", "state": "Done", "label": "Done", "since": null, "running": false}))
        .collect();
    map["subtasks"] = json!(more);
    let said = answer(&map, &Part::Step);
    let done = said["picture"]["boxes"]
        .as_array()
        .and_then(|boxes| boxes.iter().find(|one| one["id"] == "step:Done"))
        .cloned();
    let bottom = done.map_or(0.0, |one| {
        one["y"].as_f64().unwrap_or(0.0) + one["h"].as_f64().unwrap_or(0.0)
    });
    let view = said["picture"]["view"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let (top, height) = (
        view[1].as_f64().unwrap_or(0.0),
        view[3].as_f64().unwrap_or(0.0),
    );
    assert!(top + height >= bottom + 14.0 + 13.0 * 11.0, "{view:?}");
}

#[test]
fn a_storys_legend_has_no_done_and_no_faint_and_says_what_a_key_means() {
    let said = answer(&story(), &Part::Step);
    assert_eq!(
        said["legend"],
        json!([{"mark": "holds", "text": "a key under a box: that subtask is there now"}])
    );
}

#[test]
fn a_storys_subtasks_are_rows_with_their_step_since_when_and_a_mark() {
    let said = answer(&story(), &Part::Step);
    let rows: Vec<(String, String, String)> = said["subtasks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| {
            (
                one["key"].to_string(),
                one["mark"].to_string(),
                one["words"].to_string(),
            )
        })
        .collect();
    assert_eq!(
        rows[0],
        (
            "\"API-213\"".into(),
            "\"run\"".into(),
            "\"Planning since 09:00\"".into()
        )
    );
    assert_eq!(rows[1].1, "\"waits\"");
    assert_eq!(
        rows[3],
        (
            "\"API-216\"".into(),
            "\"ring\"".into(),
            "\"Not started\"".into()
        )
    );
    assert_eq!(rows[4].1, "\"done\"");
    assert_eq!(said["line"][0]["t"], "5");
    assert_eq!(said["line"][2]["t"], "4");
}

#[test]
fn a_tickets_map_lights_what_it_went_through_where_it_is_and_the_way_to_go() {
    let (map, name) = (ticket(), Part::Step);
    let go = |id: &str| lit(&map, &Part::Step, id);
    assert_eq!(go("step:Reading"), "done");
    assert_eq!(go("step:Building"), "now");
    assert_eq!(go("step:Testing"), "go");
    assert_eq!(go("step:Stopped"), "off");
    let said = answer(&map, &name);
    assert_eq!(said["picture"]["tone"], "run");
    assert_eq!(said["legend"].as_array().map(Vec::len), Some(5));
    let arrow = said["picture"]["arrows"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|one| one["moves"] == json!(["step:Reading>Planning"]))
        .map(|one| one["mark"].clone());
    assert_eq!(arrow, Some(json!("done")));
}

#[test]
fn a_hovered_box_says_when_by_whom_and_why_what_is_next_or_who_owns_it() {
    let said = answer(&ticket(), &Part::Step);
    let says = |name: &str| {
        said["picture"]["boxes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| one["id"] == name)
            .map(|one| one["say"].as_str().unwrap_or("").to_string())
    };
    assert_eq!(says("step:Reading"), Some("07:00 · session".to_string()));
    assert_eq!(
        says("step:Building"),
        Some("now · since 08:00 · Build it".to_string())
    );
    assert_eq!(
        says("step:Testing"),
        Some("next, after Building".to_string())
    );
}

#[test]
fn a_tickets_list_shows_the_ticket_s_prs_on_its_pr_open_row() {
    let said = answer(&pr_open_ticket(), &Part::Step);
    assert_eq!(
        said["now"]["links"],
        json!([{"pr": "api#195", "label": "Waits for approval"}])
    );
    assert!(said["done"][0]["links"].is_null());
}

#[test]
fn a_prs_list_joins_the_states_the_app_moved_itself_and_counts_rounds() {
    let said = answer(&pr(), &Part::Pr);
    let labels: Vec<&str> = said["done"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["label"].as_str())
        .collect();
    assert_eq!(labels, ["In review", "Staged, Pushing"]);
    assert_eq!(said["done"][0]["words"], "3 rounds · 1 finding");
    assert_eq!(said["done"][1]["ids"], json!(["pr:Staged", "pr:Pushing"]));
    assert_eq!(said["done"][1]["detail"], "09:21 · app · pushed a03f047");
    assert_eq!(
        said["now"]["detail"],
        "since 09:30 · 5 asked since Nov 23 09:30"
    );
    assert_eq!(said["toGo"][1], json!({"label": "Merged", "who": "GitHub"}));
}

#[test]
fn a_prs_line_says_what_is_done_where_it_is_and_what_is_left_and_its_map_keeps_its_faint_marks() {
    let said = answer(&pr(), &Part::Pr);
    let words: String = said["line"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["t"].as_str())
        .collect();
    assert_eq!(
        words,
        "2 done · now Waits for approval: 5 asked since Nov 23 09:30 · 2 to go"
    );
    assert_eq!(
        said["line"][2],
        json!({"t": "Waits for approval", "b": true, "tone": "waits"})
    );
    assert!(marks(&said, "boxes").contains(&"off".to_string()));
    assert_eq!(
        said["legend"][4],
        json!({"mark": "off", "text": "faint: not on its way"})
    );
    assert_eq!(said["sub"], "API-12 · api");
}

#[test]
fn a_pr_with_no_ticket_says_its_steps_are_not_kept_and_a_late_history_says_where_it_starts() {
    let mut map = pr();
    map["ticket"] = Value::Null;
    map["partial"] = json!(true);
    let said = answer(&map, &Part::Pr);
    assert_eq!(said["note"], "No PR Watch session: its steps are not kept");
    assert_eq!(said["kept"], "Kept from 09:00");
}

#[test]
fn a_merged_pr_and_a_done_ticket_say_so_in_green() {
    let mut map = pr();
    map["now"] = json!({"part": "pr", "state": "Merged", "label": "Merged", "since": "2026-11-23T11:00:00Z", "words": "", "running": false});
    map["toGo"] = json!([]);
    let said = answer(&map, &Part::Pr);
    assert_eq!(said["tone"], "merged");
    assert_eq!(said["line"][1]["t"], " done · merged");
}

#[test]
fn the_windows_worlds_are_what_stages_answers() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../window/tests/worlds");
    for (name, map, part) in [
        ("stages-story.json", story(), Part::Step),
        ("stages-ticket.json", pr_open_ticket(), Part::Step),
        ("stages-pr.json", pr(), Part::Pr),
        ("stages-review.json", review(), Part::Review),
    ] {
        let want = format!("{}\n", answer(&map, &part));
        let file = dir.join(name);
        if std::env::var_os("PRW_WORLD_WRITE").is_some() {
            std::fs::write(&file, &want).unwrap_or_else(|why| panic!("{name}: {why}"));
        }
        let have = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(
            have == want,
            "{name} is not what Stages answers: run with PRW_WORLD_WRITE=1"
        );
    }
}

#[test]
fn a_reviewed_prs_quiet_box_says_the_prs_own_word() {
    for (found_any, word) in [
        (true, "Reviewed, all handled"),
        (false, "Reviewed, nothing found"),
    ] {
        let mut map = review();
        map["foundAny"] = json!(found_any);
        let said = answer(&map, &Part::Review);
        let boxes = said["picture"]["boxes"].as_array().unwrap();
        assert!(
            boxes.iter().any(|one| one["title"] == word),
            "no box says {word}"
        );
    }
}

#[test]
fn a_reviewed_prs_map_says_whose_it_is_and_what_kind_it_is() {
    let said = answer(&review(), &Part::Review);
    assert_eq!(said["kind"], "review");
    assert_eq!(said["sub"], "web #78 \u{b7} by Ines Ramos");
    assert_eq!(said["key"], "web#78");
    assert_eq!(
        said["note"], "",
        "it keeps no PR Watch session to say so of"
    );
}

#[test]
fn a_reviewed_prs_reviewing_now_row_lists_its_rounds_one_line_each() {
    let said = answer(&review(), &Part::Review);
    let done = said["done"].as_array().unwrap();
    let reviewing = done
        .iter()
        .find(|row| row["label"] == "Reviewing now")
        .unwrap();
    assert_eq!(reviewing["words"], "2 rounds");
    assert_eq!(
        reviewing["rounds"],
        json!([
            "09:05 \u{b7} review \u{b7} reviewed",
            "10:00 \u{b7} recheck \u{b7} stopped"
        ])
    );
    let queued = done.iter().find(|row| row["label"] == "Queued").unwrap();
    assert_eq!(
        queued["rounds"],
        json!([]),
        "only a review's rounds are listed"
    );
}

#[test]
fn a_reviewed_prs_line_says_since_when_it_is_in_its_state() {
    let said = answer(&review(), &Part::Review);
    let line: Vec<String> = said["line"]
        .as_array()
        .unwrap()
        .iter()
        .map(|piece| piece["t"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        line.join(""),
        "2 done \u{b7} now Author's turn since 11:00: the author answers \u{b7} 2 to go"
    );
}

#[test]
fn a_reviewed_prs_picture_is_the_review_part_lit_as_a_prs_is() {
    assert_eq!(lit(&review(), &Part::Review, "review:Author's turn"), "now");
    assert_eq!(lit(&review(), &Part::Review, "review:Queued"), "done");
    assert_eq!(lit(&review(), &Part::Review, "review:Approved"), "go");
}

#[test]
fn waiting_for_gate_lights_with_reopen_time_in_now_and_box() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    for (part, base, box_id, state_part) in [
        (
            Part::Step,
            pr_open_ticket(),
            "step:Waiting for gate",
            "step",
        ),
        (Part::Pr, pr(), "pr:Waiting for gate", "pr"),
        (Part::Review, review(), "review:Waiting for gate", "review"),
    ] {
        let mut map = base;
        map["now"] = json!({
            "part": state_part,
            "state": "Waiting for gate",
            "label": "Waiting for gate",
            "since": "2026-11-23T11:30:00Z",
            "until": "2026-11-23T14:30:00Z",
            "words": "5 h stop",
            "running": false,
        });
        let said = answer(&map, &part);
        assert_eq!(said["tone"], "waits", "{box_id}");
        assert_eq!(said["now"]["label"], "Waiting for gate", "{box_id}");
        assert!(
            said["now"]["words"]
                .as_str()
                .unwrap_or("")
                .contains("until 14:30"),
            "{box_id}: {}",
            said["now"]["words"]
        );
        let one = said["picture"]["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == box_id)
            .expect("waiting_for_gate box exists");
        assert_eq!(one["mark"], "now", "{box_id}");
        assert_eq!(one["notes"], json!(["until 14:30"]), "{box_id}");
    }
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
