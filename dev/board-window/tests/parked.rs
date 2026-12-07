use crate::common;
use common::saved;
use common::{click, click_in, drawn_from, fold, hover, running, tall, Tools, WIDE};
use eframe::egui::accesskit::Role;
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
    assert_eq!(parked_in(&t, "bugs").rows, []);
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
    assert_eq!(l.rows, []);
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
        "\"id\":\"b\",\"steps\":[{\"id\":\"s\",\"title\":\"\"}]",
    );
    t.file("queue/parked/tools/c.json", "");
    std::fs::write(t.path().join("queue/parked/tools/c.json"), [0xffu8, 0xfe]).unwrap();
    let l = parked_in(&t, "tools");
    assert!(l.rows.is_empty(), "{:?}", l.rows);
    assert_eq!(l.bad.len(), 3, "{:?}", l.bad);
}

struct FakeSettler {
    calls: std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>>,
}

impl FakeSettler {
    fn new() -> Self {
        Self {
            calls: std::sync::Arc::default(),
        }
    }

    fn take(&self) -> Vec<(String, String, String)> {
        self.calls.lock().unwrap().clone()
    }
}

impl prw_dev::cmds::groomcut::CutSettler for FakeSettler {
    fn settle(&self, id: &str, pick: &str, why: &str) -> Result<(), prw_dev::Error> {
        self.calls
            .lock()
            .unwrap()
            .push((id.to_string(), pick.to_string(), why.to_string()));
        Ok(())
    }
}

fn cut_board(
    name: &str,
    settler: std::sync::Arc<FakeSettler>,
) -> egui_kittest::Harness<'static, Board> {
    let t = Tools::new(name);
    t.item(
        "parked/tools",
        "cut-one",
        parked_at(
            "2026-10-27 12:01",
            "waits for the maintainer, delete or keep? Topic delete-cut-one",
        ),
    );
    t.file(
        "topics/delete-cut-one.md",
        "**Delete tools \"Title of cut-one\"?**\n\
         State: waiting (the groom would delete it). Opened: 2026-10-27 12:01.\n\
         Lost if deleted: keeps the fallback\n",
    );
    t.item(
        "parked/tools",
        "normal-one",
        parked_at("2026-10-27 12:00", "someday"),
    );
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let mut r = saved();
    r["parked"] = made["parked"].clone();
    let mut h = drawn_from(Board::new(r).with_cut_settler(settler), WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    h
}

fn wait_calls(settler: &FakeSettler, want: usize) -> Vec<(String, String, String)> {
    for _ in 0..50 {
        let got = settler.take();
        if got.len() >= want {
            return got;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    settler.take()
}

#[test]
fn a_groom_cut_row_shows_delete_keep_and_later_and_no_unpark() {
    let settler = std::sync::Arc::new(FakeSettler::new());
    let mut h = cut_board("cut-buttons", settler);
    h.get_by_role_and_label(Role::Button, "Delete");
    h.get_by_role_and_label(Role::Button, "Keep");
    h.get_by_role_and_label(Role::Button, "Later");
    hover(&mut h, "Title of cut-one");
    assert!(h.query_by_role_and_label(Role::Button, "Unpark").is_none());
    hover(&mut h, "Title of normal-one");
    h.get_by_role_and_label(Role::Button, "Unpark");
}

#[test]
fn delete_asks_first_cancel_puts_buttons_back_and_delete_for_good_settles() {
    let settler = std::sync::Arc::new(FakeSettler::new());
    let mut h = cut_board("cut-delete", std::sync::Arc::clone(&settler));
    click(&mut h, "Delete", 0);
    assert_eq!(settler.take(), Vec::new());
    h.get_by_label("Delete this cut?");
    h.get_by_role_and_label(Role::Button, "Delete for good");
    h.get_by_role_and_label(Role::Button, "Cancel");
    click(&mut h, "Cancel", 0);
    assert_eq!(settler.take(), Vec::new());
    h.get_by_role_and_label(Role::Button, "Delete");
    h.get_by_role_and_label(Role::Button, "Keep");
    h.get_by_role_and_label(Role::Button, "Later");
    click(&mut h, "Delete", 0);
    click(&mut h, "Delete for good", 0);
    assert_eq!(
        wait_calls(&settler, 1),
        vec![("cut-one".into(), "delete".into(), String::new())]
    );
}

#[test]
fn keep_and_later_call_settle_with_pick_and_lost_line() {
    let settler = std::sync::Arc::new(FakeSettler::new());
    let mut h = cut_board("cut-keep", std::sync::Arc::clone(&settler));
    click(&mut h, "Keep", 0);
    assert_eq!(
        wait_calls(&settler, 1),
        vec![("cut-one".into(), "keep".into(), String::new())]
    );

    let settler = std::sync::Arc::new(FakeSettler::new());
    let mut h = cut_board("cut-later", std::sync::Arc::clone(&settler));
    click(&mut h, "Later", 0);
    assert_eq!(
        wait_calls(&settler, 1),
        vec![(
            "cut-one".into(),
            "later".into(),
            "keeps the fallback".into()
        )]
    );
}
