use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::*;
use crate::clock;
use crate::facts::{text, Facts};
use crate::fake::{fixture, fixture_json, fixture_module, Fake, CWD, TICKETS};
use crate::jira;
use crate::locate::Probe;
use crate::moves::{moves, Known};

const AWAY: &str = "/work/acme-architecture";

fn ask() -> Value {
    json!({"key": "", "seen": {}, "now": "12:52"})
}

fn answer(fake: &Fake, cwd: &str, ask: &Value) -> Value {
    board(fake, Path::new(cwd), Path::new(TICKETS), ask)
}

fn difference(path: &str, got: &Value, want: &Value) -> Option<String> {
    if got == want {
        return None;
    }
    let short = |value: Option<&Value>| {
        value.map_or("no field".to_string(), |v| {
            v.to_string().chars().take(160).collect()
        })
    };
    if let (Some(got_fields), Some(want_fields)) = (got.as_object(), want.as_object()) {
        let mut names = got_fields.keys().chain(want_fields.keys());
        return names.find_map(|name| {
            let at = format!("{path}/{name}");
            match (got_fields.get(name), want_fields.get(name)) {
                (Some(g), Some(w)) => difference(&at, g, w),
                (g, w) => Some(format!(
                    "{at}: the program says {}, the recording {}",
                    short(g),
                    short(w)
                )),
            }
        });
    }
    Some(format!(
        "{path}: the program says {}, the recording {}",
        short(Some(got)),
        short(Some(want))
    ))
}

const GONE: &str = "<gone>";
const ITEMS: &str = "<items>";

fn apart(base: &Value, whole: &Value) -> Value {
    match (base, whole) {
        (Value::Object(base), Value::Object(whole)) => {
            let gone = base.keys().filter(|name| !whole.contains_key(*name));
            let differs = whole.iter().filter(|(name, v)| base.get(*name) != Some(*v));
            gone.map(|name| (name.clone(), json!(GONE)))
                .chain(differs.map(|(name, v)| {
                    let kept = base.get(name).map_or_else(|| v.clone(), |b| apart(b, v));
                    (name.clone(), kept)
                }))
                .collect()
        }
        (Value::Array(base), Value::Array(whole)) if base.len() == whole.len() => {
            let differs = base.iter().zip(whole).enumerate();
            let items: Map<String, Value> = differs
                .filter(|(_, (b, v))| b != v)
                .map(|(at, (b, v))| (at.to_string(), apart(b, v)))
                .collect();
            json!({ITEMS: items})
        }
        _ => whole.clone(),
    }
}

fn whole(base: &Value, apart: &Value) -> Value {
    match (base, apart) {
        (Value::Object(base), Value::Object(apart)) => {
            let mut found = base.clone();
            for (name, v) in apart {
                if v == GONE {
                    found.remove(name);
                } else {
                    let put = base.get(name).map_or_else(|| v.clone(), |b| whole(b, v));
                    found.insert(name.clone(), put);
                }
            }
            Value::Object(found)
        }
        (Value::Array(base), Value::Object(apart)) if apart.contains_key(ITEMS) => {
            let items = &apart[ITEMS];
            base.iter()
                .enumerate()
                .map(|(at, b)| {
                    items
                        .get(at.to_string())
                        .map_or_else(|| b.clone(), |v| whole(b, v))
                })
                .collect()
        }
        _ => apart.clone(),
    }
}

fn worlds_apart(worlds: &Value) -> Value {
    let base = &worlds[FIRST_WORLD];
    let apart: Map<String, Value> = worlds
        .as_object()
        .expect("the worlds by name")
        .iter()
        .map(|(name, world)| (name.clone(), apart(base, world)))
        .collect();
    json!({"base": base, "worlds": apart})
}

fn worlds_whole(recorded: &Value) -> Value {
    recorded["worlds"]
        .as_object()
        .expect("the worlds by name")
        .iter()
        .map(|(name, apart)| (name.clone(), whole(&recorded["base"], apart)))
        .collect()
}

fn updating() -> bool {
    std::env::var("UPDATE_FIXTURE").is_ok_and(|v| v == "1")
}

fn write(name: &str, head: &str, value: &Value) {
    let pretty = serde_json::to_string_pretty(value).expect("JSON");
    let lines: Vec<String> = pretty
        .lines()
        .map(|line| {
            let text = line.trim_start_matches(' ');
            format!("{}{text}", " ".repeat((line.len() - text.len()) / 2))
        })
        .collect();
    let text = format!("// {head}\nexport default {}\n", lines.join("\n"));
    fs::write(fixture().join(name), text).expect("the recording is written");
}

fn recorded(name: &str) -> Value {
    fixture_module(name).unwrap_or_else(|| {
        panic!("{name} is not there (run the test with UPDATE_FIXTURE=1 to record it)")
    })
}

fn hold(name: &str, got: &Value, recorded: &Value) {
    let said = difference(name, got, recorded);
    assert!(
        said.is_none(),
        "{} (run the test with UPDATE_FIXTURE=1 to record it)",
        said.unwrap_or_default()
    );
}

fn world(scenario: &Value) -> Fake {
    let mut fake = Fake::new().with(scenario["facts"].clone(), scenario["files"].clone());
    for edit in scenario["edits"].as_array().into_iter().flatten() {
        let [path, old, new] = [0, 1, 2].map(|at| edit[at].as_str().expect("a text"));
        fake = fake.edit(path, |text| {
            assert!(text.contains(old), "{path} has no {old:?}");
            text.replace(old, new)
        });
    }
    fake.outside_git = scenario["outside_git"] == true;
    fake
}

fn asks(scenario: &Value) -> Vec<(String, Value)> {
    let name = text(scenario, "name");
    let mut found = vec![(name.clone(), scenario["ask"].clone())];
    for key in scenario["keys"].as_array().into_iter().flatten() {
        let mut ask = scenario["ask"].clone();
        ask["key"] = key.clone();
        found.push((format!("{name}, {}", key.as_str().expect("a key")), ask));
    }
    found
}

#[test]
fn the_board_equals_the_fixtures_board_js() {
    let name = "board.js";
    let got = answer(&Fake::new(), CWD, &ask());
    if updating() {
        let head = "Written by the program's test (UPDATE_FIXTURE=1 cargo test answer): its board on the fixture.";
        write(name, head, &got);
    } else {
        hold(name, &got, &recorded(name));
    }
}

const FIRST_WORLD: &str = "jira is read apart";

fn moves_said(found: &Map<String, Value>, key: &str, card: &Value) -> Value {
    let Some(first) = found.get(&format!("{FIRST_WORLD}, {key}")) else {
        return Value::Null;
    };
    let (learned, _) = moves(&Known::default(), &first["jira"]);
    json!(moves(&learned, card).1)
}

fn answers_in_every_world() -> Value {
    let scenarios = fixture_json("scenarios.json");
    let mut found = Map::new();
    for scenario in scenarios.as_array().expect("a list of scenarios") {
        let fake = world(scenario);
        let cwd = scenario["cwd"].as_str().unwrap_or(CWD);
        for (name, ask) in asks(scenario) {
            let card = json!({"key": text(&ask, "key"), "seen": {}});
            let mut hooks = ask.clone();
            hooks["seen"] = Value::Null;
            let mut said = json!({
                "probe": Probe::of(&fake, Path::new(cwd), Path::new(TICKETS)).to_json(),
                "board": answer(&fake, cwd, &hooks),
                "jira": jira::card(&fake, cwd, Path::new(TICKETS), &card),
            });
            let key = text(&ask, "key");
            if !key.is_empty() {
                said["moves"] = moves_said(&found, &key, &said["jira"]);
            }
            assert!(found.insert(name.clone(), said).is_none(), "{name} twice");
        }
    }
    Value::Object(found)
}

#[test]
fn every_made_up_world_gives_its_recorded_answers() {
    let name = "boards.js";
    let got = answers_in_every_world();
    if updating() {
        let head = "Written by the program's test (UPDATE_FIXTURE=1 cargo test answer): its answers in the made-up worlds of scenarios.json, one whole and of each only what differs from it (worlds.ts puts them together).";
        write(name, head, &worlds_apart(&got));
    } else {
        hold(name, &got, &worlds_whole(&recorded(name)));
    }
}

#[test]
fn every_made_up_world_comes_back_whole_from_what_differs() {
    let worlds = answers_in_every_world();
    assert_eq!(
        difference("worlds", &worlds_whole(&worlds_apart(&worlds)), &worlds),
        None
    );
}

#[test]
fn a_world_holds_only_what_differs_and_comes_back_whole() {
    let base = json!({"same": 1, "card": {"a": 1, "b": null}, "list": [1, {"a": 1, "b": 2}, 3]});
    let cases = [
        (base.clone(), json!({})),
        (
            json!({"same": 1, "card": {"b": null}, "list": [1, {"a": 1, "b": 2}, 3]}),
            json!({"card": {"a": GONE}}),
        ),
        (
            json!({"same": 1, "card": {"a": null, "b": null}, "list": [1, {"a": 1, "b": 2}, 3]}),
            json!({"card": {"a": null}}),
        ),
        (
            json!({"same": 1, "card": {"a": 1, "b": null}, "list": [1, {"a": 1, "b": 5}, 3]}),
            json!({"list": {ITEMS: {"1": {"b": 5}}}}),
        ),
        (
            json!({"same": 1, "card": {"a": 1, "b": null}, "list": [1, 3]}),
            json!({"list": [1, 3]}),
        ),
        (
            json!({"same": {"now": 1}, "card": [], "list": {"1": 2}, "new": {"a": 1}}),
            json!({"same": {"now": 1}, "card": [], "list": {"1": 2}, "new": {"a": 1}}),
        ),
        (
            json!({"same": 1, "card": {}, "list": {}}),
            json!({"card": {"a": GONE, "b": GONE}, "list": {}}),
        ),
    ];
    for (world, differs) in cases {
        assert_eq!(apart(&base, &world), differs);
        assert_eq!(whole(&base, &differs), world);
    }
}

fn sig(board: &Value) -> String {
    board["sig"].as_str().expect("a sig").to_string()
}

#[test]
fn the_sig_is_the_same_when_only_the_clock_and_the_sessions_differ() {
    let fake = Fake::new();
    let at = |now: &str| answer(&fake, CWD, &json!({"key": "", "seen": null, "now": now}));
    let first = at("12:52");
    let mut other = at("23:59");
    other["sessions"] = json!([]);
    other["counts"]["busy"] = json!(9);
    assert_eq!(sig(&first), sig(&other));
    assert_eq!(sig(&first).len(), 64);
    assert!(sig(&first).chars().all(|c| c.is_ascii_hexdigit()));
    let not = |key: &str| answer(&fake, CWD, &json!({"key": key, "seen": null}));
    assert_eq!(sig(&not("ABC-999")), sig(&not("ABC-999")));
    assert_ne!(sig(&not("ABC-999")), sig(&first));
}

#[test]
fn the_sig_changes_with_the_status_and_the_bar() {
    let fake = Fake::new();
    let first = answer(
        &fake,
        CWD,
        &json!({"key": "", "seen": null, "now": "12:52"}),
    );
    let on = |edit: &dyn Fn(&mut Value)| {
        let mut changed = first.clone();
        edit(&mut changed);
        signature(&changed)
    };
    assert_ne!(sig(&first), on(&|b| b["status"] = json!("something else")));
    assert_ne!(
        sig(&first),
        on(&|b| b["bar"]["now"] = json!(b["bar"]["now"].as_i64().unwrap_or(0) + 1))
    );
    assert_eq!(sig(&first), on(&|b| b["now"] = json!("23:59")));
    assert_eq!(sig(&first), on(&|b| b["sessions"] = json!([])));
}

#[test]
fn a_field_that_is_null_on_one_side_and_absent_on_the_other_is_a_difference() {
    let with = json!({"card": {"a": 1, "b": null}});
    let without = json!({"card": {"a": 1}});
    for (got, want) in [(&with, &without), (&without, &with)] {
        let said = difference("x", got, want).expect("a difference");
        assert!(said.starts_with("x/card/b:"), "{said}");
    }
    assert_eq!(difference("x", &with, &with), None);
}

#[test]
fn the_board_says_the_sessions_names() {
    let got = answer(&Fake::new(), CWD, &ask());
    let names = &got["names"];
    assert_eq!(names["own"], "INV-7-invoices");
    assert_eq!(names["due"], "");
    assert_eq!(names["repo"], "invoices");
    assert_eq!(
        names["keys"],
        json!({"ABC-100": "INV-7-invoices", "ABC-101": "INV-7-invoices", "ABC-102": "INV-7-invoices",
            "ABC-103": "INV-7-invoices", "ABC-110": "INV-8-invoices", "ABC-130": "ABC-130-invoices",
            "ABC-140": "INV-9-invoices"})
    );
}

#[test]
fn no_seen_gives_no_jira_card() {
    for seen in [json!(null), json!(0)] {
        let got = answer(&Fake::new(), CWD, &json!({"key": "", "seen": seen}));
        assert_eq!(got["jira"], Value::Null);
        assert_eq!(got["ok"], true);
        assert_eq!(got["story"]["key"], "ABC-100");
        assert_eq!(got["subtasks"].as_array().map(Vec::len), Some(3));
    }
    let absent = answer(&Fake::new(), CWD, &json!({"key": ""}));
    assert_eq!(absent["jira"], Value::Null);
}

#[test]
fn a_key_with_no_story_gives_the_repos_stories_to_pick_from() {
    let got = answer(
        &Fake::new(),
        CWD,
        &json!({"key": "ABC-999", "seen": {}, "now": "12:52"}),
    );
    assert_eq!(got["ok"], false);
    assert_eq!(
        got["why"],
        "ABC-999 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
    );
    assert_eq!(got["service"], "acme-invoices");
    assert_eq!(got["repo"], "invoices");
    let keys: Vec<&Value> = got["stories"]
        .as_array()
        .expect("stories")
        .iter()
        .map(|s| &s["key"])
        .collect();
    assert_eq!(keys, ["ABC-100", "ABC-110", "ABC-140", "ABC-130"]);
    for story in got["stories"].as_array().expect("stories") {
        assert_eq!(story["shown"], false);
    }
    assert_eq!(got["no_story"], json!(["feature/ABC-99", "feature/ABC-98"]));
    assert_eq!(got["me"], json!({"name": "ABC-100", "sessionId": "s-own"}));
    assert_eq!(got.as_object().map(serde_json::Map::len), Some(9));
    assert_eq!(got["names"]["own"], "");
    assert_eq!(got["names"]["keys"]["ABC-110"], "INV-8-invoices");
    let on_main = Fake::new().with(
        json!({"head": "main", "local": ["main", "feature/ABC-111", "feature/ABC-98"]}),
        Value::Null,
    );
    let got = answer(
        &on_main,
        CWD,
        &json!({"key": "ABC-120", "seen": {}, "now": "12:52"}),
    );
    let keys: Vec<&Value> = got["stories"]
        .as_array()
        .expect("stories")
        .iter()
        .map(|s| &s["key"])
        .collect();
    assert_eq!(keys, ["ABC-110", "ABC-140", "ABC-100", "ABC-130"]);
    for story in got["stories"].as_array().expect("stories") {
        assert_eq!(
            (&story["shown"], &story["this"]),
            (&json!(false), &json!(false))
        );
    }
    assert_eq!(got["no_story"], json!(["feature/ABC-98"]));
    assert_eq!(got["me"], json!({"name": "ABC-100", "sessionId": "s-own"}));
}

#[test]
fn outside_git_says_only_why() {
    let mut fake = Fake::new();
    fake.outside_git = true;
    let got = answer(&fake, "/tmp", &ask());
    assert_eq!(got.as_object().map(serde_json::Map::len), Some(3));
    assert_eq!(got["ok"], false);
    assert!(got["why"]
        .as_str()
        .expect("a line")
        .contains("is not a git repository"));
}

#[test]
fn away_gives_only_who_this_session_is() {
    let got = answer(&Fake::new(), AWAY, &json!({"key": ""}));
    assert_eq!(got["ok"], false);
    assert!(got["why"].is_string());
    assert_eq!(got["me"], json!({"name": "ABC-100", "sessionId": "s-own"}));
    assert_eq!(got.as_object().map(serde_json::Map::len), Some(4));
}

#[test]
fn a_key_read_outside_a_service_repo_gives_the_board_its_own_repo_gives_marked_away_with_the_sessions_repo(
) {
    let fake = Fake::new();
    let ask = |key: &str| json!({"key": key, "seen": {}, "now": "12:52"});
    let home = answer(&fake, CWD, &ask("ABC-100"));
    let mut away = answer(&fake, AWAY, &ask("ABC-100"));
    assert_eq!(away["ok"], true);
    assert_eq!(
        (&away["away"], &away["repo"]),
        (&json!(true), &json!("architecture"))
    );
    assert_eq!(away["names"]["own"], "INV-7-architecture");
    assert_eq!(home["names"]["own"], "INV-7-invoices");
    away["repo"] = home["repo"].clone();
    let mut home = home;
    for board in [&mut away, &mut home] {
        let fields = board.as_object_mut().expect("a board");
        fields.remove("away");
        fields.remove("names");
        fields.remove("sig");
    }
    assert_eq!(away, home);
    assert_eq!(answer(&fake, AWAY, &ask("ABC-102"))["ok"], true);
}
#[test]
fn now_is_the_clock_when_the_ask_has_none() {
    let fake = Fake::new();
    let minutes = clock::local_minutes(fake.now_ms().div_euclid(1000));
    let want = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let got = answer(&fake, CWD, &json!({"key": "", "seen": {}}));
    assert_eq!(got["now"], want);
}

#[test]
fn the_board_says_its_counts() {
    let got = answer(&Fake::new(), CWD, &ask());
    assert_eq!(
        got["counts"],
        json!({"percent": 61, "subtasks": 3, "planned": 6, "open_prs": 4, "busy": 2})
    );
    assert_eq!(got["acceptance"]["summary"], "5 drafted · 1 waiting");
    assert_eq!(got["jira"]["open"], 3);
    assert_eq!(got["jira"]["blocked"], 0);
    let tickets = got["jira"]["tickets"].as_array().expect("tickets");
    let closed = tickets
        .iter()
        .find(|t| t["rel"] == "subtask" && t["closed"] == true);
    assert_eq!(closed.map(|t| &t["tone"]), Some(&json!("dim")));
}

#[test]
fn the_made_up_worlds_count_as_the_rows_did() {
    let worlds = answers_in_every_world();
    let counts = |name: &str| worlds[name]["board"]["counts"].clone();
    let key_in_two_repos = counts("a key in two repos");
    assert_eq!(
        (
            &key_in_two_repos["percent"],
            &key_in_two_repos["subtasks"],
            &key_in_two_repos["open_prs"]
        ),
        (&json!(63), &json!(3), &json!(5))
    );
    let new_ticket = counts("a new ticket, ABC-100");
    assert_eq!(
        (&new_ticket["planned"], &new_ticket["percent"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(counts("an export of ABC-500 saved, ABC-500")["subtasks"], 0);
    assert_eq!(
        worlds["an acceptance table"]["board"]["acceptance"]["summary"],
        "1 CI running · 1 drafted · 1 untested · 1 ignored"
    );
    assert_eq!(
        worlds["a linked ticket moved to Done, ABC-100"]["jira"]["open"],
        1
    );
}
