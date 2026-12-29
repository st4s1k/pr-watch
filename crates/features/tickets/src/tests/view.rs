use super::*;
use prw_core::ticketboard::signedout::SignedOut;
use prw_types::fresh_dir;
use prw_types::loads::{Load, Loads};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[test]
fn no_empty_status_fold() {
    let rows: Vec<Value> = ["API-1", "API-2"]
        .iter()
        .map(|key| {
            json!({"key": key, "status": "Pending", "category": "indeterminate", "mine": true,
                    "sprint": {"id": 42, "name": "Sprint 42", "state": "active"}})
        })
        .collect();
    let units: Vec<Unit> = rows
        .iter()
        .map(|head| Unit {
            head,
            subtasks: vec![],
        })
        .collect();
    let lines: HashMap<String, Value> = rows
        .iter()
        .map(|row| {
            (
                row["key"].as_str().unwrap().to_string(),
                json!({"key": row["key"]}),
            )
        })
        .collect();
    let read = json!({"sprints": true, "rows": rows});
    let shown = groups(&units, &lines, &read, &Folds::none());
    let ids: Vec<&str> = shown.iter().filter_map(|g| g["id"].as_str()).collect();
    assert_eq!(ids, ["active:42"]);
    assert_eq!(inner_ids(&shown[0]), ["status:42:pending"]);
    assert_eq!(shown[0]["sprints"][0]["rows"].as_array().unwrap().len(), 2);
    assert_eq!(shown[0]["sprints"][0]["open"], true);
    assert_eq!(waiting(&shown), 0);
}

fn ticket(key: &str, sprint: &Value) -> Value {
    json!({"key": key, "status": "Pending", "category": "new", "mine": true, "sprint": sprint})
}

fn active(key: &str) -> Value {
    ticket(
        key,
        &json!({"id": 42, "name": "Sprint 42", "state": "active"}),
    )
}

fn future(key: &str) -> Value {
    ticket(
        key,
        &json!({"id": 43, "name": "Sprint 43", "state": "future"}),
    )
}

fn shown_with(rows: &[Value], waits: &[&str], sprints: bool) -> Vec<Value> {
    let units: Vec<Unit> = rows
        .iter()
        .map(|head| Unit {
            head,
            subtasks: vec![],
        })
        .collect();
    let lines: HashMap<String, Value> = rows
        .iter()
        .map(|row| {
            let key = row["key"].as_str().unwrap();
            let tone = if waits.contains(&key) { "you" } else { "run" };
            (
                key.to_string(),
                json!({"key": key, "now": {"tone": tone, "label": "You:", "text": "decide"}}),
            )
        })
        .collect();
    let read = json!({"sprints": sprints, "rows": rows});
    groups(&units, &lines, &read, &Folds::none())
}

fn ids(shown: &[Value]) -> Vec<&str> {
    shown.iter().filter_map(|g| g["id"].as_str()).collect()
}

fn inner_ids(group: &Value) -> Vec<&str> {
    group["sprints"]
        .as_array()
        .map(|inner| ids(inner))
        .unwrap_or_default()
}

fn keys_of(group: &Value) -> Vec<&str> {
    group["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["key"].as_str())
        .collect()
}

#[test]
fn a_row_that_waits_for_you_leaves_its_sprint_for_the_band() {
    let rows = [active("API-1"), active("API-2")];
    let shown = shown_with(&rows, &["API-1"], true);
    assert_eq!(ids(&shown), ["waiting", "active:42"]);
    assert_eq!(keys_of(&shown[0]), ["API-1"]);
    assert_eq!(shown[0]["count"], "1");
    assert_eq!(shown[0]["title"], "Waiting for you");
    assert_eq!(shown[0]["fold"], true);
    assert_eq!(shown[1]["count"], "1");
    assert_eq!(keys_of(&shown[1]["sprints"][0]), ["API-2"]);
    assert_eq!(waiting(&shown), 1);
}

#[test]
fn the_band_keeps_sprint_order() {
    let rows = [future("API-3"), active("API-1"), active("API-2")];
    let shown = shown_with(&rows, &["API-3", "API-1"], true);
    assert_eq!(keys_of(&shown[0]), ["API-1", "API-3"]);
    assert_eq!(waiting(&shown), 2);
}

#[test]
fn a_sprint_whose_rows_all_wait_is_not_drawn() {
    let rows = [active("API-1")];
    let shown = shown_with(&rows, &["API-1"], true);
    assert_eq!(ids(&shown), ["waiting"]);
}

#[test]
fn a_project_without_sprints_has_the_band_first() {
    let rows = [ticket("API-1", &Value::Null), ticket("API-2", &Value::Null)];
    let shown = shown_with(&rows, &["API-2"], false);
    assert_eq!(ids(&shown), ["waiting", "open"]);
    assert_eq!(keys_of(&shown[0]), ["API-2"]);
    assert_eq!(keys_of(&shown[1]), ["API-1"]);
}

#[test]
fn nothing_waiting_gives_no_band() {
    let rows = [active("API-1")];
    let shown = shown_with(&rows, &[], true);
    assert_eq!(ids(&shown), ["active:42"]);
    assert_eq!(waiting(&shown), 0);
}

fn shown_with_cards(rows: &[Value], cards: &[(&str, &str)]) -> Vec<Value> {
    let units: Vec<Unit> = rows
        .iter()
        .map(|head| Unit {
            head,
            subtasks: vec![],
        })
        .collect();
    let lines: HashMap<String, Value> = rows
        .iter()
        .map(|row| {
            let key = row["key"].as_str().unwrap();
            let card = cards.iter().find(|(card_key, _)| *card_key == key).map_or(
                Value::Null,
                |(_, tone)| json!({"say": "its plan is ready.", "owner": "You:", "tone": tone}),
            );
            (
                key.to_string(),
                json!({"key": key, "now": Value::Null, "card": card}),
            )
        })
        .collect();
    let read = json!({"sprints": true, "rows": rows});
    groups(&units, &lines, &read, &Folds::none())
}

#[test]
fn a_started_ticket_whose_card_says_you_goes_to_the_band() {
    let rows = [active("API-1"), active("API-2"), active("API-3")];
    let shown = shown_with_cards(&rows, &[("API-2", "you"), ("API-3", "run")]);
    assert_eq!(ids(&shown), ["waiting", "active:42"]);
    assert_eq!(keys_of(&shown[0]), ["API-2"]);
    assert_eq!(waiting(&shown), 1);
    assert_eq!(shown[1]["count"], "2");
}

fn pr(number: &str, merged: bool) -> Pr {
    Pr {
        repo: "storage".into(),
        number: number.parse().unwrap(),
        merged,
        closed: false,
        state_since: None,
    }
}

#[test]
fn a_merged_pr_has_no_on_my_prs_line() {
    assert_eq!(on_my_prs(&[pr("300", true)]), None);
}

#[test]
fn an_open_pr_has_an_on_my_prs_line() {
    let line = on_my_prs(&[pr("299", true), pr("300", false)]).unwrap();
    assert_eq!(line["text"], "PR #300");
    assert_eq!(line["href"], "#my-prs/storage/300");
}

pub(super) fn memory() -> Db {
    prw_store::store::open(std::path::Path::new(":memory:")).expect("an in-memory db")
}

fn closed(number: &str) -> Pr {
    Pr {
        closed: true,
        state_since: None,
        ..pr(number, false)
    }
}

#[test]
fn a_ticket_lists_each_pr_open_first() {
    let row = json!({"key": "API-1", "mine": true, "category": "indeterminate"});
    let prs = [pr("197", true), closed("198"), pr("194", false)];
    let rows = PrRows {
        conn: &memory(),
        prs: &prs,
    }
    .of(&row);
    let texts: Vec<&str> = rows.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "storage #194",
            "storage #197 · merged",
            "storage #198 · closed"
        ]
    );
    assert_eq!(rows[0].tone, "run");
    assert_eq!(rows[1].tone, "");
    assert_eq!(rows[0].state, Some(prw_answers::tickets::PrState::Open));
    assert_eq!(rows[1].state, Some(prw_answers::tickets::PrState::Merged));
    assert_eq!(rows[2].state, Some(prw_answers::tickets::PrState::Closed));
}

#[test]
fn a_ticket_pr_row_names_its_repo() {
    let row = json!({"key": "API-1", "mine": true, "category": "indeterminate"});
    let prs = [Pr {
        repo: "acme/ledger".into(),
        ..pr("203", false)
    }];
    let rows = PrRows {
        conn: &memory(),
        prs: &prs,
    }
    .of(&row);
    let word = prs[0].word(&memory());
    let said = if word.is_empty() {
        "ledger #203".to_string()
    } else {
        format!("ledger #203 · {word}")
    };
    assert_eq!(rows[0].text, said);
}

#[test]
fn a_done_ticket_lists_no_pr() {
    let prs = [pr("194", false)];
    let done = json!({"key": "API-1", "mine": true, "category": "done"});
    assert_eq!(
        PrRows {
            conn: &memory(),
            prs: &prs
        }
        .of(&done),
        Vec::<prw_answers::tickets::OwnerLine>::new()
    );
    let theirs = json!({"key": "API-1", "mine": false, "category": "indeterminate"});
    assert_eq!(
        PrRows {
            conn: &memory(),
            prs: &prs
        }
        .of(&theirs),
        Vec::<prw_answers::tickets::OwnerLine>::new(),
        "nor one not yours"
    );
}

fn pr_row(state: &str) -> Value {
    json!({"now": {"kind": "pr", "text": "#184 open · your call"},
        "stage": {"state": state, "word": "PR open", "text": "PR open · PR Watch"}})
}

#[test]
fn a_ticket_with_an_open_pr_says_it_once() {
    let mut drawn = pr_row("pr");
    said_once(&mut drawn, false, true);
    assert_eq!(drawn["now"]["text"], "#184 open · your call");
    assert_eq!(drawn["stage"]["text"], "");

    let mut story = pr_row("pr");
    said_once(&mut story, false, false);
    assert_eq!(
        story["stage"]["text"], "PR open · PR Watch",
        "a story's stage line counts its subtasks' PRs"
    );
}

#[test]
fn a_done_ticket_does_not_say_done_twice() {
    let stage = json!({"state": "done", "word": "Done", "text": "Done"});
    let mut drawn = json!({"status": "Closed", "stage": stage});
    said_once(&mut drawn, true, true);
    assert_eq!(drawn["stage"]["text"], "");

    let own = json!({"state": "done", "word": "Done", "text": "Your own task · merged by hand"});
    let mut kept = json!({"stage": own});
    said_once(&mut kept, true, true);
    assert_eq!(
        kept["stage"]["text"], "Your own task · merged by hand",
        "a line that says more stays"
    );
}

#[test]
fn a_building_subtask_drops_its_line_when_the_story_already_says_it_builds() {
    let head = json!({"key": "API-180", "mine": true, "category": "indeterminate"});
    let sub = json!({"key": "API-182", "mine": true, "category": "indeterminate"});
    let units = [Unit {
        head: &head,
        subtasks: vec![&sub],
    }];
    let mut lines = HashMap::from([
        (
            "API-180".to_string(),
            json!({"key": "API-180", "now": null}),
        ),
        (
            "API-182".to_string(),
            json!({
                "key": "API-182",
                "now": null,
                "card": {"tone": "run", "owner": "PR Watch:", "say": "Its build session is working"},
                "stage": {"state": "building", "word": "Building", "text": "Building · working"}
            }),
        ),
    ]);
    lift_owner(&units, &mut lines);
    assert_eq!(
        lines["API-180"]["now"]["text"],
        "API-182: Its build session is working"
    );
    assert_eq!(lines["API-182"]["stage"]["text"], "");
    assert!(lines["API-182"]["now"].is_null());
}

#[test]
fn the_priority_most_rows_share_is_not_shown() {
    let mut lines: HashMap<String, Value> = (1..=5)
        .map(|n| (format!("API-{n}"), json!({"priority": "= Medium"})))
        .collect();
    lines.insert("API-6".into(), json!({"priority": "⇈ Highest"}));
    quiet_priority(&mut lines);
    let mut shown: Vec<&str> = lines
        .values()
        .filter(|line| line["quiet"]["priority"] != true)
        .filter_map(|line| line["priority"].as_str())
        .collect();
    shown.sort_unstable();
    assert_eq!(shown, ["⇈ Highest"]);
    assert!(
        lines.values().all(|line| line["priority"] != ""),
        "the words stay for Expand"
    );
}

#[test]
fn a_priority_no_majority_shares_stays_on_every_row() {
    let mut lines: HashMap<String, Value> = [
        ("API-1", "= Medium"),
        ("API-2", "↑ High"),
        ("API-3", "↓ Low"),
    ]
    .iter()
    .map(|(key, word)| (key.to_string(), json!({"priority": word})))
    .collect();
    let before = lines.clone();
    quiet_priority(&mut lines);
    assert_eq!(lines, before);
}

#[test]
fn a_row_in_a_status_fold_does_not_repeat_the_status() {
    let sprint = json!({"id": 42, "name": "Sprint 42", "state": "active"});
    let story = json!({"key": "API-1", "status": "Pending", "category": "indeterminate", "mine": true,
        "sprint": sprint});
    let fold = pending_fold(&story, "In Review");
    assert_eq!(fold["rows"][0]["quiet"]["status"], true);
    assert_eq!(
        fold["rows"][0]["status"], "Pending",
        "the words stay for Expand"
    );
    assert!(
        fold["rows"][0]["subtasks"][0]["quiet"].is_null(),
        "a subtask with another status keeps it"
    );
}

fn pending_fold(story: &Value, sub_status: &str) -> Value {
    let sub = json!({"key": "API-2", "status": sub_status, "category": "indeterminate", "mine": true,
        "sprint": story["sprint"], "parent": {"key": "API-1"}});
    let units = [Unit {
        head: story,
        subtasks: vec![&sub],
    }];
    let lines: HashMap<String, Value> = [story, &sub]
        .iter()
        .map(|row| {
            let key = row["key"].as_str().unwrap().to_string();
            (key.clone(), json!({"key": key, "status": row["status"]}))
        })
        .collect();
    let read = json!({"sprints": true, "rows": [story]});
    let shown = groups(&units, &lines, &read, &Folds::none());
    shown
        .iter()
        .flat_map(|group| group["sprints"].as_array().into_iter().flatten())
        .find(|group| group["id"] == "status:42:pending")
        .cloned()
        .unwrap()
}

#[test]
fn a_subtask_in_its_status_fold_keeps_its_status() {
    let sprint = json!({"id": 42, "name": "Sprint 42", "state": "active"});
    let story = json!({"key": "API-1", "status": "Pending", "category": "indeterminate", "mine": true,
        "sprint": sprint});
    let fold = pending_fold(&story, "Pending");
    let subtask = &fold["rows"][0]["subtasks"][0];
    assert!(subtask["quiet"].is_null());
    assert_eq!(subtask["status"], "Pending");
}

#[test]
fn a_story_carries_no_bar_and_keeps_its_stop_ask() {
    let work = json!({"key": "API-2", "parts": []});
    let subtasks = ["API-2".to_string()];
    let mut story = json!({});
    bar_of(
        &mut story,
        &Family::new("API-1", &subtasks),
        Some(work.clone()),
    );
    assert_eq!(story["stopAsk"]["title"], "Stop the work on API-1?");
    assert!(story["work"].is_null(), "the subtask's own row has the bar");

    let mut subtask = json!({});
    bar_of(&mut subtask, &Family::new("API-2", &[]), Some(work.clone()));
    assert_eq!(subtask["work"], work);
    assert_eq!(subtask["stopAsk"]["title"], "Stop the session on API-2?");
}

#[test]
fn signed_out_answer_hides_tickets_and_asks_for_jira_login() {
    let dir = StateDir::new(std::env::temp_dir().join(format!(
        "prw-tickets-view-signed-out-{}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conn = prw_store::store::open(&dir.db()).unwrap();
    let board = board_answering(|| Err(SignedOut::NothingSaved));
    let answer = Tab::answer(&dir, &conn, &board);
    assert_eq!(answer["login"], false);
    assert_eq!(answer["note"], "Connect Jira to see your tickets.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_login_that_could_not_be_read_says_why_and_asks_for_no_login() {
    let dir_path = fresh_dir("prw-view-unread");
    let dir = StateDir::new(&dir_path);
    let conn = prw_store::store::open(&dir.db()).unwrap();
    let board = board_answering(|| {
        Err(SignedOut::Unread(prw_core::jira::Fail::Failed {
            status: None,
            line: "the keychain did not give the Jira login: it is locked".into(),
        }))
    });

    let answer = Tab::answer(&dir, &conn, &board);
    let groups = Tab::groups_of(&dir, &conn, &board, &["ABC-1"]);

    assert_eq!(
        answer["note"],
        "the keychain did not give the Jira login: it is locked"
    );
    assert_eq!(answer["login"], true, "the window goes on reading");
    assert_eq!(groups["login"], true);
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir_path);
}

fn past_ticket(key: &str, sprint_id: usize, day: usize) -> Value {
    json!({
        "key": key,
        "status": "Closed",
        "category": "done",
        "mine": true,
        "past": {
            "id": sprint_id,
            "name": format!("Acme Sprint {sprint_id}"),
            "state": "closed",
            "end": format!("2026-10-{day:02}T12:00:00Z")
        }
    })
}

fn past_shown(rows: &[Value]) -> Vec<Value> {
    let units: Vec<Unit> = rows
        .iter()
        .map(|head| Unit {
            head,
            subtasks: vec![],
        })
        .collect();
    let lines: HashMap<String, Value> = rows
        .iter()
        .map(|row| {
            let key = row["key"].as_str().unwrap().to_string();
            (key.clone(), json!({"key": key}))
        })
        .collect();
    let read = json!({"sprints": true, "rows": rows});
    groups(&units, &lines, &read, &Folds::none())
}

#[test]
fn twelve_ended_sprints_fold_the_older_eleven_above_done_no_sprint() {
    let mut rows: Vec<Value> = (1..=12)
        .map(|n| past_ticket(&format!("API-{n}"), n, n))
        .collect();
    rows.push(past_ticket("API-99", 1, 1));
    rows.push(json!({"key": "API-100", "status": "Closed", "category": "done", "mine": true}));
    let shown = past_shown(&rows);
    assert_eq!(ids(&shown), ["past:12", "older-sprints", "done"]);
    let older = &shown[1];
    assert_eq!(older["title"], "Older sprints");
    assert_eq!(older["count"], "11");
    assert_eq!(older["note"], "");
    assert_eq!(older["fold"], true);
    assert_eq!(older["open"], false);
    assert_eq!(older["rows"], json!([]));
    let sprints = older["sprints"].as_array().unwrap();
    let sprint_ids: Vec<&str> = sprints.iter().filter_map(|s| s["id"].as_str()).collect();
    let want: Vec<String> = (1..=11).rev().map(|n| format!("past:{n}")).collect();
    assert_eq!(sprint_ids, want);
    assert!(sprints
        .iter()
        .all(|s| s["fold"] == true && s["open"] == false));
}

#[test]
fn one_ended_sprint_gives_no_older_sprints_fold() {
    let rows = [
        past_ticket("API-1", 1, 1),
        json!({"key": "API-2", "status": "Closed", "category": "done", "mine": true}),
    ];
    let shown = past_shown(&rows);
    assert_eq!(ids(&shown), ["past:1", "done"]);
}

#[test]
fn an_active_sprint_folds_open_and_holds_its_status_groups() {
    let mut row = active("PRJ-1");
    row["sprint"]["end"] = json!("2026-12-08T12:00:00Z");
    let shown = shown_with(&[row], &[], true);
    assert_eq!(ids(&shown), ["active:42"]);
    let sprint = &shown[0];
    assert_eq!(sprint["fold"], true);
    assert_eq!(sprint["open"], true);
    assert_eq!(inner_ids(sprint), ["status:42:pending"]);
    assert_eq!(sprint["count"], "1");
    assert_eq!(sprint["note"], "ends Tue 8 Dec");
}

#[test]
fn every_section_folds_and_the_started_one_starts_open() {
    let sprint = |id: usize, state: &str| {
        json!({"id": id, "name": format!("Sprint {id}"), "state": state,
            "start": format!("2026-01-{id:02}"), "end": format!("2026-02-{id:02}")})
    };
    let loose = |key: &str, category: &str| {
        let mut row = ticket(key, &Value::Null);
        row["category"] = json!(category);
        row
    };
    let mut done = loose("PRJ-6", "done");
    done["status"] = json!("Closed");
    let mut closed = ticket("PRJ-4", &Value::Null);
    closed["category"] = json!("done");
    closed["past"] = sprint(2, "closed");
    let mut older = ticket("PRJ-7", &Value::Null);
    older["category"] = json!("done");
    older["past"] = sprint(1, "closed");
    let rows = [
        active("PRJ-1"),
        loose("PRJ-2", "indeterminate"),
        future("PRJ-3"),
        closed,
        older,
        loose("PRJ-5", "new"),
        done,
        ticket("PRJ-8", &sprint(3, "future")),
    ];
    let shown = shown_with(&rows, &["PRJ-8"], true);
    let ids = ids(&shown);
    for id in [
        "waiting",
        "started",
        "backlog",
        "past:2",
        "older-sprints",
        "done",
    ] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    assert!(ids.iter().any(|id| id.starts_with("future:")), "{ids:?}");
    for group in &shown {
        let id = group["id"].as_str().unwrap();
        assert_eq!(group["fold"], true, "{id} folds");
        let open = ["waiting", "started", "active:42"].contains(&id);
        assert_eq!(group["open"], open, "{id} starts open");
    }
}

#[test]
fn groups_of_reads_only_requested_pr_tickets_and_carded_stories() {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-tickets-view-groups-of-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    let site = "https://jira.example";

    let mut rows = vec![
        json!({
            "key": "API-10",
            "title": "Parent story",
            "url": format!("{site}/browse/API-10"),
            "status": "In Progress",
            "category": "indeterminate",
            "mine": true,
            "subtask": false
        }),
        json!({
            "key": "API-11",
            "title": "Requested subtask",
            "url": format!("{site}/browse/API-11"),
            "status": "In Progress",
            "category": "indeterminate",
            "mine": true,
            "subtask": true,
            "parent": {"key": "API-10", "title": "Parent story"}
        }),
        json!({
            "key": "API-20",
            "title": "Carded story",
            "url": format!("{site}/browse/API-20"),
            "status": "In Progress",
            "category": "indeterminate",
            "mine": true,
            "subtask": false
        }),
    ];
    for n in 100..150 {
        rows.push(json!({
            "key": format!("API-{n}"),
            "title": format!("Unrelated {n}"),
            "url": format!("{site}/browse/API-{n}"),
            "status": "To Do",
            "category": "new",
            "mine": true,
            "subtask": false
        }));
    }
    let kept = json!({
        "site": site,
        "at": "2026-12-10T10:00:00Z",
        "me": "Dev",
        "rows": rows,
        "family": [],
        "sprints": false,
        "points": false
    });
    Read::keep(&mut conn, Arc::new(kept.clone()));

    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);
    prw_store::door::Call {
        tbl: crate::flow::TABLE,
        key: "API-20",
        event: crate::event::StepEvent::Read.as_str(),
        by: "app",
        version: None,
        why: None,
        job_kind: None,
    }
    .send(&mut conn, &reg, 1_800_000_000)
    .unwrap();

    let mut board = prw_core::ticketboard::MockTicketBoard::new();
    board.expect_site().returning(move || site.into());
    board.expect_sign_in().returning(|| Ok(()));

    let groups = Tab::groups_of(&dir, &conn, &board, &["API-11", "API-999"]);
    assert_eq!(groups["ok"], true);
    assert_eq!(groups["login"], true);
    let tickets = groups["tickets"].as_object().unwrap();
    let mut keys: Vec<&str> = tickets.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["API-10", "API-11", "API-20", "API-999"]);
    assert_eq!(tickets["API-11"]["story"], "API-10");
    assert_eq!(tickets["API-11"]["listed"], true);
    assert_eq!(tickets["API-11"]["title"], "Requested subtask");
    assert_eq!(tickets["API-10"]["story"], "API-10");
    assert_eq!(tickets["API-10"]["listed"], true);
    assert_eq!(tickets["API-20"]["running"], true);
    assert_eq!(tickets["API-20"]["listed"], true);
    assert_eq!(tickets["API-20"]["version"], "1");
    assert_eq!(tickets["API-999"]["listed"], false);
    assert_eq!(tickets["API-999"]["version"], "0");
    assert_eq!(tickets["API-999"]["url"], format!("{site}/browse/API-999"));
    assert!(!tickets.contains_key("API-100"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_story_lists_its_subtasks_in_the_order_of_the_list() {
    let rows: Vec<Value> = [
        ("API-1", None),
        ("API-2", None),
        ("API-9", Some("API-1")),
        ("API-3", Some("API-2")),
        ("API-5", Some("API-1")),
        ("API-4", Some("API-1")),
    ]
    .iter()
    .map(|(key, story)| json!({"key": key, "parent": story.map(|key| json!({"key": key}))}))
    .collect();
    let all: Vec<&Value> = rows.iter().collect();
    let keys: HashSet<&str> = all.iter().filter_map(|row| row["key"].as_str()).collect();
    let units = Tab::units(&rows, &Children::of(&all), &keys);
    let subs: Vec<(&str, Vec<&str>)> = units
        .iter()
        .map(|unit| {
            (
                unit.head["key"].as_str().unwrap(),
                unit.subtasks
                    .iter()
                    .filter_map(|row| row["key"].as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        subs,
        [
            ("API-1", vec!["API-9", "API-5", "API-4"]),
            ("API-2", vec!["API-3"])
        ]
    );
}

fn menu_world(name: &str, rows: &[Value]) -> (std::path::PathBuf, StateDir, Db) {
    let path = std::env::temp_dir().join(format!("prw-tickets-menu-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let claude = path.join(".claude");
    std::fs::create_dir_all(claude.join("skills/my-skill")).unwrap();
    std::fs::write(
        claude.join("skills/my-skill/SKILL.md"),
        "---\nname: my-skill\n---\n",
    )
    .unwrap();
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
    let dir = StateDir::new(&path);
    std::fs::create_dir_all(dir.join("instructions")).unwrap();
    std::fs::write(
        dir.join("instructions/mine.json"),
        json!({"skill": "my-skill"}).to_string(),
    )
    .unwrap();
    std::fs::write(dir.config(), json!({"repos": []}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"site": "https://jira.example", "me": "Me", "rows": rows, "sprints": true}),
        ),
    );
    (path, dir, conn)
}

fn open_row(key: &str, parent: Option<&str>) -> Value {
    json!({"key": key, "title": "Orders task", "status": "Open", "category": "new", "mine": true,
        "subtask": false, "parent": parent.map(|key| json!({"key": key, "title": "Main story"})),
        "sprint": {"id": 1, "name": "Sprint 1", "state": "active"}, "components": []})
}

pub(super) fn signed_in() -> prw_core::ticketboard::MockTicketBoard {
    board_answering(|| Ok(()))
}

fn board_answering(
    sign_in: fn() -> Result<(), SignedOut>,
) -> prw_core::ticketboard::MockTicketBoard {
    let mut board = prw_core::ticketboard::MockTicketBoard::new();
    board
        .expect_site()
        .returning(|| "https://jira.example".into());
    board.expect_sign_in().returning(sign_in);
    board
}

fn menus(answer: &Value) -> HashMap<String, Value> {
    fn walk(at: &Value, found: &mut HashMap<String, Value>) {
        match at {
            Value::Object(map) => {
                if let (Some(key), Some(menu)) =
                    (map.get("key").and_then(Value::as_str), map.get("menu"))
                {
                    found.insert(key.to_string(), menu.clone());
                }
                map.values().for_each(|one| walk(one, found));
            }
            Value::Array(list) => list.iter().for_each(|one| walk(one, found)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    let mut found = HashMap::new();
    walk(answer, &mut found);
    found
}

#[derive(Debug, PartialEq, Eq)]
struct AnswerReads {
    live: usize,
    config: usize,
}

fn reads_of_an_answer(rows: usize) -> AnswerReads {
    let list: Vec<Value> = (1..=rows)
        .map(|n| open_row(&format!("PRJ-{n}"), None))
        .collect();
    let (path, dir, conn) = menu_world(&format!("count-{rows}"), &list);
    std::fs::File::options()
        .write(true)
        .open(dir.config())
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(4_000_000_000))
        .unwrap();
    prw_core::cli::providers::Providers::clear_cache();
    Loads::reset();
    let answer = Tab::answer(&dir, &conn, &signed_in());
    let reads = AnswerReads {
        live: Loads::count(Load::Live),
        config: Loads::count(Load::Config),
    };
    assert_eq!(menus(&answer).len(), rows);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    reads
}

#[test]
fn an_answer_reads_sessions_and_settings_once_however_many_rows() {
    let few = reads_of_an_answer(3);
    let many = reads_of_an_answer(30);
    assert_eq!(few.live, 1, "3 rows live");
    assert_eq!(many, few, "30 rows against 3");
}

#[test]
fn each_row_menu_follows_its_own_session_and_its_storys() {
    let rows = [
        open_row("PRJ-1", None),
        open_row("PRJ-2", None),
        open_row("PRJ-3", Some("PRJ-9")),
    ];
    let (path, dir, mut conn) = menu_world("menus", &rows);
    let yours = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Mine,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        state: "working".into(),
        ..prw_sessions::record::Record::new("PRJ-1-mine".parse().unwrap())
    };
    prw_sessions::record::Record::claim(&mut conn, &yours, false).unwrap();
    let story = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-9"),
        job: "build".into(),
        state: "working".into(),
        ..prw_sessions::record::Record::new("PRJ-9-build".parse().unwrap())
    };
    prw_sessions::record::Record::claim(&mut conn, &story, false).unwrap();
    let answer = Tab::answer(&dir, &conn, &signed_in());
    let shown = menus(&answer);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert_eq!(shown["PRJ-1"][0]["label"], "Open terminal");
    assert_eq!(shown["PRJ-1"][0]["session"]["id"], "PRJ-1-mine");
    assert_eq!(shown["PRJ-2"][0]["label"], "Start in my session");
    assert_eq!(shown["PRJ-3"], json!([]));
}

fn refused_row(name: &str, with_step: bool) -> Value {
    let (path, dir, mut conn) = menu_world(name, &[open_row("PRJ-40", None)]);
    std::fs::write(
        dir.config(),
        json!({"repos": [], "tickets": {"auto_plan": true}}).to_string(),
    )
    .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-refused", "PRJ-40", "no repo of PRJ-40 is cloned")
        .unwrap();
    if with_step {
        let mut reg = prw_store::registry::Registry::default();
        crate::register(&mut reg);
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-40",
            event: "read",
            by: "you",
            version: None,
            why: Some("read"),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    let answer = Tab::answer(&dir, &conn, &signed_in());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    lines_of(&answer)["PRJ-40"]["now"].clone()
}

fn lines_of(answer: &Value) -> HashMap<String, Value> {
    fn walk(at: &Value, found: &mut HashMap<String, Value>) {
        match at {
            Value::Object(map) => {
                if let (Some(key), true) = (
                    map.get("key").and_then(Value::as_str),
                    map.contains_key("now"),
                ) {
                    found.insert(key.to_string(), at.clone());
                }
                map.values().for_each(|one| walk(one, found));
            }
            Value::Array(list) => list.iter().for_each(|one| walk(one, found)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    let mut found = HashMap::new();
    walk(answer, &mut found);
    found
}

#[test]
fn a_ticket_plan_by_itself_could_not_start_says_why_instead_of_queued() {
    let now = refused_row("refused-shown", false);
    assert_eq!(now["kind"], "waits");
    assert_eq!(
        now["text"],
        "Plan by itself could not start it: no repo of PRJ-40 is cloned"
    );
    assert_eq!(now["title"], "PR Watch tries again at the next check");
}

#[test]
fn a_ticket_with_a_step_shows_no_refused_line() {
    let now = refused_row("refused-step", true);
    assert!(
        now["text"]
            .as_str()
            .is_none_or(|text| !text.starts_with("Plan by itself could not start it")),
        "{now}"
    );
}

#[test]
fn a_refused_note_shows_nothing_while_plan_by_itself_is_off() {
    let (path, dir, conn) = menu_world("refused-off", &[open_row("PRJ-40", None)]);
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-refused", "PRJ-40", "no repo of PRJ-40 is cloned")
        .unwrap();
    let answer = Tab::answer(&dir, &conn, &signed_in());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    let now = &lines_of(&answer)["PRJ-40"]["now"];
    assert!(now.is_null(), "{now}");
}

#[test]
fn words_owed_shows_on_row_now_and_enters_waiting_for_story_and_lone_tickets() {
    let dir_path = fresh_dir("prw-view-words");
    let dir = StateDir::new(&dir_path);
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}]}).to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);
    let sprint = json!({"id": 1, "name": "Sprint 1", "state": "active"});
    let rows = [
        json!({"key": "ABC-12", "title": "The story", "url": "https://jira.example/browse/ABC-12",
            "status": "In Progress", "category": "indeterminate", "mine": true, "subtask": false,
            "sprint": sprint}),
        json!({"key": "ABC-13", "title": "Subtask", "url": "https://jira.example/browse/ABC-13",
            "status": "Closed", "category": "done", "mine": true, "subtask": true,
            "parent": {"key": "ABC-12", "title": "The story"}, "sprint": sprint}),
        json!({"key": "ABC-20", "title": "Lone no work", "url": "https://jira.example/browse/ABC-20",
            "status": "In Progress", "category": "indeterminate", "mine": true, "subtask": false,
            "sprint": sprint}),
        json!({"key": "ABC-30", "title": "Lone with work", "url": "https://jira.example/browse/ABC-30",
            "status": "In Progress", "category": "indeterminate", "mine": true, "subtask": false,
            "sprint": sprint}),
    ];
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"site": "https://jira.example", "at": "2026-12-10T10:00:00Z", "me": "Me",
            "rows": rows, "sprints": true}),
        ),
    );

    crate::work::Work {
        repo: "shop".into(),
        folder: "/work/shop".into(),
        branch: String::new(),
    }
    .keep(&mut conn, "ABC-30")
    .unwrap();
    let pic = prw_pr::picture::Picture {
        key: "shop#7".into(),
        mine: true,
        ticket: "ABC-30".parse().ok(),
        merged: true,
        closed: true,
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "shop#7",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    for (event, by) in [
        ("plan", "session:t"),
        ("written", "session:t"),
        ("build_it", "you"),
        ("test", "session:t"),
        ("pr_opened", "session:t"),
        ("merged", "check"),
        ("delivered", "check"),
        ("in_jira", "check"),
    ] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "ABC-30",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }

    let put_owed = |story: &str, ticket: &str, resumed: bool| {
        prw_store::keep::Keep::on(&conn)
            .note_put(
                prw_jira::STORY_LINES,
                &format!("{story} owed"),
                &json!({"what": "For QA", "ticket": ticket, "since": 1, "resumed": resumed, "late": false})
                    .to_string(),
            )
            .unwrap();
    };

    put_owed("ABC-12", "ABC-13", false);
    let answer = Tab::answer(&dir, &conn, &signed_in());
    assert_eq!(answer["waiting"], 0);
    let lines = lines_of(&answer);
    assert_eq!(lines["ABC-12"]["now"]["tone"], "run");
    assert_eq!(lines["ABC-12"]["now"]["label"], "Nothing for you now:");
    assert_eq!(
        lines["ABC-12"]["now"]["text"],
        "For QA is not written: its session writes it."
    );
    assert!(lines["ABC-13"]["now"].is_null(), "{}", lines["ABC-13"]);

    put_owed("ABC-12", "ABC-13", true);
    put_owed("ABC-20", "ABC-20", true);
    put_owed("ABC-30", "ABC-30", true);
    let answer = Tab::answer(&dir, &conn, &signed_in());
    assert_eq!(answer["waiting"], 3);
    assert_eq!(answer["groups"][0]["id"], "waiting");
    let mut waiting_keys = keys_of(&answer["groups"][0]);
    waiting_keys.sort_unstable();
    assert_eq!(waiting_keys, ["ABC-12", "ABC-20", "ABC-30"]);
    let lines = lines_of(&answer);
    for key in ["ABC-12", "ABC-20", "ABC-30"] {
        assert_eq!(lines[key]["now"]["tone"], "you", "{key}");
        assert_eq!(lines[key]["now"]["label"], "You:", "{key}");
        assert_eq!(
            lines[key]["now"]["text"], "For QA is not written: write it in the ticket's chat.",
            "{key}"
        );
    }
    assert!(lines["ABC-20"]["card"].is_null());

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir_path);
}

#[test]
fn answering_twenty_tickets_takes_at_most_two_read_locks() {
    let dir_path = fresh_dir("prw-view-locks");
    let dir = StateDir::new(&dir_path);
    std::fs::write(dir.config(), "{}").unwrap();
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    let sprint = json!({"id": 1, "name": "Sprint 1", "state": "active"});
    let rows: Vec<Value> = (1..=20)
        .map(|n| {
            json!({
                "key": format!("ABC-{n}"),
                "title": format!("Ticket {n}"),
                "url": format!("https://jira.example/browse/ABC-{n}"),
                "status": "In Progress",
                "category": "indeterminate",
                "mine": true,
                "subtask": false,
                "sprint": sprint
            })
        })
        .collect();
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"site": "https://jira.example", "at": "2026-12-10T10:00:00Z", "me": "Me",
            "rows": rows, "sprints": true}),
        ),
    );

    let before = conn.read_locks();
    let answer = Tab::answer(&dir, &conn, &signed_in());
    let locks = conn.read_locks() - before;

    assert_eq!(answer["count"], 20);
    assert!(locks <= 2, "{locks} read locks");
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir_path);
}

fn row_of<'a>(at: &'a Value, key: &str) -> Option<&'a Value> {
    match at {
        Value::Object(map) if map.get("key") == Some(&json!(key)) && map.contains_key("menu") => {
            Some(at)
        }
        Value::Object(map) => map.values().find_map(|one| row_of(one, key)),
        Value::Array(list) => list.iter().find_map(|one| row_of(one, key)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

#[test]
fn the_answer_has_no_points_flag_and_a_row_keeps_its_points() {
    let dir_path = fresh_dir("prw-view-points");
    let dir = StateDir::new(&dir_path);
    std::fs::write(dir.config(), "{}").unwrap();
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    let sprint = json!({"id": 1, "name": "Sprint 1", "state": "active"});
    let row = |key: &str, points: Value| {
        json!({"key": key, "title": "Orders task", "url": format!("https://jira.example/browse/{key}"),
            "status": "Open", "category": "new", "mine": true, "subtask": false,
            "sprint": sprint, "points": points})
    };
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"site": "https://jira.example", "at": "2026-12-10T10:00:00Z", "me": "Me",
            "rows": [row("ABC-1", json!(3)), row("ABC-2", Value::Null)],
            "family": [], "sprints": true, "points": true}),
        ),
    );

    let answer = Tab::answer(&dir, &conn, &signed_in());

    assert!(answer.get("points").is_none(), "{answer}");
    assert_eq!(answer["count"], 2);
    assert_eq!(row_of(&answer, "ABC-1").unwrap()["points"], "3 pts");
    assert_eq!(row_of(&answer, "ABC-2").unwrap()["points"], "");
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir_path);
}

#[test]
fn the_last_read_line_tells_the_clock_time_of_each_read() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let read = json!({"at": "2026-11-02T08:05:00Z", "failedAt": "2026-11-02T09:07:00Z"});
    assert_eq!(last_read(&read), "Jira did not answer 09:07 · as of 08:05");
    let mut empty = read;
    empty["emptyReads"] = json!(1);
    assert_eq!(
        last_read(&empty),
        "Jira answered with no tickets 09:07 · as of 08:05"
    );
    empty["at"] = Value::Null;
    assert_eq!(last_read(&empty), "Jira answered with no tickets 09:07");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

fn tickets_of_a_kept_read(name: &str, read: Value) -> Tickets {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let (path, dir, mut conn) = menu_world(name, &[]);
    Read::keep(&mut conn, Arc::new(read));
    let shown = Tab::tickets(&dir, &conn, &signed_in()).unwrap();
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    shown
}

#[test]
fn a_first_read_that_fails_says_that_jira_did_not_answer() {
    let shown = tickets_of_a_kept_read(
        "first-failed",
        json!({"failedAt": "2026-11-02T09:07:00Z", "refused": false, "failedSite": "https://jira.example"}),
    );

    assert_eq!(shown.last_read, "Jira did not answer 09:07");
    assert_eq!(shown.note, "");
    assert_eq!(shown.groups, [] as [TicketGroup; 0]);
}

#[test]
fn a_first_read_that_jira_refuses_says_so() {
    let shown = tickets_of_a_kept_read(
        "first-refused",
        json!({"failedAt": "2026-11-02T09:07:00Z", "refused": true, "failedSite": "https://jira.example"}),
    );

    assert_eq!(shown.note, "Jira refused your login");
    assert!(shown.read.refused);
    assert_eq!(shown.last_read, "");
}

#[test]
fn a_failed_read_counts_only_for_its_own_site_and_shows_no_ticket_of_another() {
    for (failed_site, last_read) in [
        ("https://jira.example", "Jira did not answer 09:07"),
        ("https://old.example", "Reading Jira…"),
    ] {
        let shown = tickets_of_a_kept_read(
            "site-changed",
            json!({
                "site": "https://old.example",
                "at": "2026-11-02T08:05:00Z",
                "rows": [open_row("PRJ-1", None)],
                "failedAt": "2026-11-02T09:07:00Z",
                "refused": false,
                "failedSite": failed_site
            }),
        );

        assert_eq!(shown.last_read, last_read, "{failed_site}");
        assert_eq!(shown.groups, [] as [TicketGroup; 0], "{failed_site}");
        assert_eq!(shown.count, 0, "{failed_site}");
    }
}

fn subtask_row(key: &str, parent: &str, status: &str, category: &str) -> Value {
    json!({
        "key": key,
        "title": format!("Task {key}"),
        "url": format!("https://jira.example/browse/{key}"),
        "status": status,
        "category": category,
        "type": "Sub-task",
        "mine": true,
        "subtask": true,
        "parent": {"key": parent, "title": "Main story"},
        "sprint": {"id": 1, "name": "Sprint 1", "state": "active"},
        "components": []
    })
}

fn set_step(conn: &mut Db, key: &str, state: &str) {
    conn.write(|tx| {
        tx.exec(
            "INSERT OR REPLACE INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, 1, 'app', '')",
            prw_store::store::params![crate::flow::TABLE, key, state],
        )
    })
    .unwrap();
}

#[test]
fn independent_subtasks_both_show_start_and_parent_story_keeps_its_start() {
    let rows = vec![
        open_row("PRJ-1", None),
        subtask_row("PRJ-2", "PRJ-1", "To Do", "new"),
        subtask_row("PRJ-3", "PRJ-1", "To Do", "new"),
    ];
    let (path, dir, conn) = menu_world("independent-subs", &rows);
    let shown = Tab::tickets(&dir, &conn, &signed_in()).unwrap();

    let story = shown.row("PRJ-1").expect("story");
    let story_btn = story.button.as_ref().expect("story keeps Start");
    assert_eq!(story_btn.label, "Start");
    assert_eq!(story_btn.primary, Some(true));
    assert_eq!(story_btn.title, "Starts PRJ-2 and queues 1 more");

    for (key, hover) in [
        ("PRJ-2", "Starts PRJ-2 alone"),
        ("PRJ-3", "Starts PRJ-3 alone"),
    ] {
        let sub = shown.row(key).expect(key);
        let btn = sub.button.as_ref().expect("independent subtask gets Start");
        assert_eq!(btn.label, "Start");
        assert_eq!(btn.act, "start");
        assert_eq!(btn.primary, Some(false));
        assert_eq!(btn.title, hover);
        assert_eq!(sub.start_held, None);
    }

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn subtask_hold_tracks_real_dependencies_and_active_sibling_until_pr() {
    let mut blocked_ext = subtask_row("PRJ-3", "PRJ-1", "To Do", "new");
    blocked_ext["blockedBy"] = json!([{
        "key": "EXT-99",
        "word": "is blocked by",
        "status": "To Do",
        "url": "https://jira.example/browse/EXT-99"
    }]);
    let mut blocked_done_sib = subtask_row("PRJ-6", "PRJ-1", "To Do", "new");
    blocked_done_sib["blockedBy"] = json!([{
        "key": "PRJ-7",
        "word": "is blocked by",
        "status": "Done",
        "url": "https://jira.example/browse/PRJ-7"
    }]);
    let rows = vec![
        open_row("PRJ-1", None),
        subtask_row("PRJ-2", "PRJ-1", "Blocked", "indeterminate"),
        blocked_ext,
        subtask_row("PRJ-4", "PRJ-1", "To Do", "new"),
        subtask_row("PRJ-5", "PRJ-1", "To Do", "new"),
        blocked_done_sib,
        subtask_row("PRJ-7", "PRJ-1", "Done", "done"),
    ];
    let (path, dir, mut conn) = menu_world("subtask-holds", &rows);
    Triage::add_after(&mut conn, "PRJ-4", &["PRJ-2"], 100);

    let initial = Tab::tickets(&dir, &conn, &signed_in()).unwrap();
    let stale = initial.row("PRJ-2").unwrap();
    let stale_btn = stale.button.as_ref().expect("stale Blocked can start");
    assert_eq!(stale_btn.label, "Start");
    assert_eq!(stale_btn.primary, Some(false));
    assert_eq!(stale_btn.title, crate::button::BLOCKED_START_HOVER);
    assert_eq!(stale.start_held, None);

    let ext = initial.row("PRJ-3").unwrap();
    assert_eq!(ext.button, None);
    assert_eq!(ext.start_held.as_deref(), Some("Blocked by EXT-99"));

    let after = initial.row("PRJ-4").unwrap();
    assert_eq!(after.button, None);
    assert_eq!(after.start_held.as_deref(), Some("Blocked by PRJ-2"));

    let free = initial.row("PRJ-5").unwrap();
    assert_eq!(free.button.as_ref().unwrap().title, "Starts PRJ-5 alone");
    assert_eq!(free.start_held, None);

    let done_dep = initial.row("PRJ-6").unwrap();
    assert_eq!(
        done_dep.button.as_ref().unwrap().title,
        "Starts PRJ-6 alone"
    );
    assert_eq!(done_dep.start_held, None);

    for active in crate::order::ACTIVE {
        set_step(&mut conn, "PRJ-2", active);
        let while_active = Tab::tickets(&dir, &conn, &signed_in()).unwrap();
        let sub5 = while_active.row("PRJ-5").unwrap();
        assert_eq!(sub5.button, None, "held during {active}");
        assert_eq!(
            sub5.start_held.as_deref(),
            Some("PRJ-2 is building"),
            "held during {active}"
        );
        let sub4 = while_active.row("PRJ-4").unwrap();
        assert_eq!(
            sub4.start_held.as_deref(),
            Some("Blocked by PRJ-2"),
            "dependency reason wins during {active}"
        );
    }

    set_step(&mut conn, "PRJ-2", "pr");
    let after_pr = Tab::tickets(&dir, &conn, &signed_in()).unwrap();
    for key in ["PRJ-4", "PRJ-5"] {
        let sub = after_pr.row(key).unwrap();
        let btn = sub
            .button
            .as_ref()
            .expect("released once sibling reaches pr");
        assert_eq!(btn.label, "Start");
        assert_eq!(btn.primary, Some(false));
        assert_eq!(btn.title, format!("Starts {key} alone"));
        assert_eq!(sub.start_held, None);
    }
    let ext_still = after_pr.row("PRJ-3").unwrap();
    assert_eq!(ext_still.button, None);
    assert_eq!(ext_still.start_held.as_deref(), Some("Blocked by EXT-99"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
