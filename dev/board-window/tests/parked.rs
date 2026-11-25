// Parked and Later, read by the window from real item files in a made-up tools folder: a parked item's time, why and
// text, a cut item, a wait it can or cannot check, newest first, a half-done Unpark left out, a file that fails its
// checks as a red row counted in the header, and Unpark and Queue it taking the row off at once.
mod common;
use common::saved;
use common::{click, click_in, drawn_from, fold, hover, running, tall, Tools, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::reader::items::Listed;
use prw_dev::reader::later::{self, LaterRow};
use prw_dev::reader::parked::{self, ParkedRow};
use prw_dev::reader::{Kept, Moment};
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};

fn lane<T: Clone>(all: &[(&'static str, Listed<T>)], key: &str) -> Listed<T> {
    all.iter()
        .find(|(k, _)| *k == key)
        .map(|(_, l)| Listed {
            rows: l.rows.clone(),
            bad: l.bad.clone(),
        })
        .unwrap()
}

fn parked_in(t: &Tools, key: &str) -> Listed<ParkedRow> {
    lane(&parked::read(&mut Kept::default(), t.path()), key)
}

fn later_in(t: &Tools, key: &str) -> Listed<LaterRow> {
    lane(&later::read(&mut Kept::default(), t.path()), key)
}

fn parked_at(at: &str, why: &str) -> Value {
    json!({"parked": {"at": at, "why": why}})
}

#[test]
fn a_parked_item_shows_its_time_why_and_text() {
    let t = Tools::new("parked");
    t.item(
        "parked/tools",
        "a",
        parked_at("2026-10-27 12:00", "someday"),
    );
    let l = parked_in(&t, "tools");
    assert!(l.bad.is_empty(), "{:?}", l.bad);
    let row = &l.rows[0];
    assert_eq!(
        (row.title.as_str(), row.day.as_str(), row.why.as_str()),
        ("Title of a", "10-27 12:00", "someday")
    );
    assert_eq!(row.md, "Why: a text.");
    assert!(
        row.file.ends_with("queue/parked/tools/a.json"),
        "{}",
        row.file
    );
}

#[test]
fn a_cut_item_says_cut() {
    let t = Tools::new("cut");
    t.item(
        "parked/bugs",
        "a",
        json!({"cut": {"at": "2026-10-27 12:00", "why": "not worth it"}}),
    );
    assert_eq!(parked_in(&t, "bugs").rows[0].why, "cut: not worth it");
}

#[test]
fn a_known_wait_reads_waits_and_an_unknown_cant_check() {
    let t = Tools::new("waits");
    let mut known = parked_at("2026-10-27 12:00", "someday");
    known["waits"] = json!(["state machine step 3"]);
    t.item("parked/tools", "a", known);
    let mut unknown = parked_at("2026-10-27 12:01", "someday");
    unknown["waits"] = json!(["when it rains"]);
    t.item("parked/tools", "b", unknown);
    let l = parked_in(&t, "tools");
    let why = |id: &str| {
        l.rows
            .iter()
            .find(|r| r.file.contains(&format!("/{id}.json")))
            .unwrap()
            .why
            .clone()
    };
    assert_eq!(why("a"), "someday · waits: state machine step 3");
    assert_eq!(why("b"), "someday · can't check 'when it rains'");
}

#[test]
fn rows_come_newest_first() {
    let t = Tools::new("newest");
    t.item("parked/tools", "a", parked_at("2026-10-20 09:00", "x"));
    t.item("parked/tools", "b", parked_at("2026-10-28 09:00", "x"));
    t.item("parked/tools", "c", parked_at("2026-10-24 09:00", "x"));
    let days: Vec<_> = parked_in(&t, "tools")
        .rows
        .into_iter()
        .map(|r| r.day)
        .collect();
    assert_eq!(days, ["10-28 09:00", "10-24 09:00", "10-20 09:00"]);
    t.item("later/tools", "l1", json!({"queued": "2026-10-21 10:00"}));
    t.item("later/tools", "l2", json!({"queued": "2026-10-22 10:00"}));
    let ids: Vec<_> = later_in(&t, "tools")
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, ["l2", "l1"]);
}

#[test]
fn a_parked_row_queued_again_is_left_out_in_bugs_kept_in_tools() {
    let t = Tools::new("again");
    let same =
        json!({"title": "The same title.", "parked": {"at": "2026-10-27 12:00", "why": "x"}});
    t.item("parked/bugs", "a", same.clone());
    t.item("parked/tools", "c", same);
    t.item("bugs", "b", json!({"title": "The same title"}));
    t.item("app", "d", json!({"title": "The same title."}));
    assert!(parked_in(&t, "bugs").rows.is_empty());
    assert_eq!(parked_in(&t, "tools").rows.len(), 1);
}

#[test]
fn a_later_item_shows_its_queued_time_and_valuable_line() {
    let t = Tools::new("later");
    t.item(
        "later/tools",
        "l",
        json!({"queued": "2026-10-22 23:24", "valuable": "kept for a reason"}),
    );
    let row = later_in(&t, "tools").rows.remove(0);
    assert_eq!(
        (row.title.as_str(), row.day.as_str()),
        ("Title of l", "10-22 23:24")
    );
    assert_eq!(
        (row.valuable.as_str(), row.id.as_str(), row.md.as_str()),
        ("kept for a reason", "l", "Why: l text.")
    );
}

#[test]
fn a_size_xxl_file_is_a_red_row_counted_in_the_header() {
    let t = Tools::new("xxl");
    t.item("parked/tools", "x", parked_at("2026-10-27 12:00", "x"));
    let file = t.path().join("queue/parked/tools/x.json");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\"S\"", "\"XXL\"");
    std::fs::write(&file, text).unwrap();
    let l = parked_in(&t, "tools");
    assert!(l.rows.is_empty());
    assert!(
        l.bad[0].starts_with("parked/tools/x.json") && l.bad[0].contains("XXL"),
        "{:?}",
        l.bad
    );

    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let mut r = saved();
    r["parked"] = made["parked"].clone();
    r["unread"] = json!(made["unread"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x.as_str().unwrap().contains("Parked"))
        .collect::<Vec<_>>());
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Tools");
    h.get_by_label_contains("parked/tools/x.json");
    h.get_by_label_contains("XXL");
    assert_eq!(common::read_row(&mut h), "1 read problem");
}

#[test]
fn unpark_and_queue_it_take_the_row_off_at_once() {
    let t = Tools::new("press");
    t.item("parked/tools", "a", parked_at("2026-10-27 12:00", "x"));
    t.item("later/tools", "l", json!({"valuable": "kept"}));
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let mut r = saved();
    r["parked"] = made["parked"].clone();
    r["later"] = made["later"].clone();
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    hover(&mut h, "Title of a");
    click(&mut h, "Unpark", 0);
    assert!(
        h.state().read["parked"]["tools"]["rows"]
            .as_array()
            .unwrap()
            .is_empty(),
        "the row stays"
    );
    fold(&mut h, "Later");
    tall(&mut h);
    hover(&mut h, "Title of l");
    click_in(&mut h, "TOOLS LATER", "Queue it");
    assert!(
        h.state().read["later"]["tools"]["rows"]
            .as_array()
            .unwrap()
            .is_empty(),
        "the row stays"
    );
}

#[test]
fn files_item_ts_refuses_are_red_too() {
    let t = Tools::new("refused");
    let broken = |id: &str, from: &str, to: &str| {
        t.item("parked/tools", id, parked_at("2026-10-27 12:00", "x"));
        let file = t.path().join(format!("queue/parked/tools/{id}.json"));
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace(from, to)).unwrap();
    };
    broken("a", "\"queued\":\"2026-10-20 10:00\"", "\"queued\":null");
    broken(
        "b",
        "\"id\":\"b\"",
        "\"id\":\"b\",\"steps\":[{\"id\":\"s\",\"title\":\"t\",\"content\":[]}]",
    );
    t.file("queue/parked/tools/c.json", "");
    std::fs::write(t.path().join("queue/parked/tools/c.json"), [0xffu8, 0xfe]).unwrap();
    let l = parked_in(&t, "tools");
    assert!(l.rows.is_empty(), "{:?}", l.rows);
    assert_eq!(l.bad.len(), 3, "{:?}", l.bad);
}
