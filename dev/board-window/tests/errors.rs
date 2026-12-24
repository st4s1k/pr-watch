mod world;

use crate::common;
use common::saved;
use common::{ago, at, commit_files, drawn_from, fold, git, tag_head, texts_and_dots, Tools, WIDE};
use egui_kittest::kittest::{NodeT, Queryable};
use jiff::tz::TimeZone;
use prw_dev::reader::errors::{self, Errors, Status};
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::{json, Value};

const ID: &str = "aaaaaaaaaaaa";
const TAKEN: &str = "2026-10-31T09:00:10";
const OLD: &str = "2026-10-01T09:00:10";

fn now() -> jiff::Zoned {
    at("2026-10-31 12:00").to_zoned(TimeZone::system())
}

fn record(id: &str, kind: &str, title: &str, taken: &str) -> Value {
    json!({"id": id, "severity": "warning", "source": "reported by fix-x", "message": format!("{id} failed"),
        "link": "https://x/y/pull/1", "failingSince": "2026-10-31T08:00:00", "taken": taken, "untaken": null,
        "outcome": {"kind": kind, "text": title, "title": title, "at": "2026-10-31T09:05:00"}})
}

fn read(t: &Tools, store: &[Value], log: &[&str]) -> Result<Errors, String> {
    t.file("state/errors.json", &json!(store).to_string());
    let mut kept = Kept::default();
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let lines: Vec<String> = log.iter().map(|l| format!("2026-10-31 {l}")).collect();
    errors::read(&mut kept, t.path(), &lines, true, &now()).map_err(|why| why.to_string())
}

fn words_in(h: &common::H, key: &str) -> Vec<common::Text> {
    let frame = common::card(h, key).frame;
    texts_and_dots(h)
        .0
        .into_iter()
        .filter(|x| frame.contains(x.rect.center()))
        .collect()
}

fn status(t: &Tools, store: &[Value], log: &[&str]) -> Status {
    read(t, store, log).unwrap().rows[0].status.clone()
}

fn main_with(t: &Tools, subject: &str) -> String {
    let sha = commit_files(t, subject, &[("a.txt", subject)]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    sha
}

#[test]
fn followed_through_the_bug_runners_lines() {
    let t = Tools::new("followed");
    let store = [record(ID, "bug", "Fix the thing.", TAKEN)];
    let start = "09:05 [bugs] start: Fix the thing.";
    let ready = "09:20 [bugs]   build session: READY abc1234";
    assert_eq!(
        status(&t, &store, &[]),
        Status::Queued,
        "taken, nothing of the bug runner yet"
    );
    assert_eq!(status(&t, &store, &[start]), Status::Building);
    assert_eq!(status(&t, &store, &[start, ready]), Status::Shipping);
    let got = status(
        &t,
        &store,
        &[start, ready, "09:30 [bugs]   released v1.2.3"],
    );
    assert_eq!(got, Status::Fixed("v1.2.3".into()));
    assert_eq!(got.words(), "fixed in v1.2.3");
    assert!(got.finished());
    let pushed = [start, ready, "09:30 [bugs]   nothing to release"];
    assert_eq!(status(&t, &store, &pushed), Status::Pushed);
    let later = [pushed.as_slice(), &["09:50   released v1.2.4"]].concat();
    assert_eq!(status(&t, &store, &later), Status::Fixed("v1.2.4".into()));
    let pushed_to_main = [start, ready, "09:25 [bugs]   pushed abc1234 to main"];
    assert_eq!(status(&t, &store, &pushed_to_main), Status::Pushed);
    let released = [pushed_to_main.as_slice(), &["09:50   released v1.2.5"]].concat();
    assert_eq!(
        status(&t, &store, &released),
        Status::Fixed("v1.2.5".into())
    );
    assert_eq!(
        status(
            &t,
            &store,
            &[start, "09:10 [bugs] no progress on Fix the thing."]
        ),
        Status::Queued
    );
    assert_eq!(
        status(&t, &store, &[start, "09:10 [bugs] stopping: usage"]),
        Status::Queued
    );
    let parked = status(
        &t,
        &store,
        &[start, "09:10 [bugs]   parked \"Fix the thing.\": needs you"],
    );
    assert_eq!((parked.clone(), parked.finished()), (Status::Parked, true));
    assert_eq!(
        status(&t, &store, &["08:00 [bugs] start: Fix the thing."]),
        Status::Queued
    );
    assert_eq!(
        status(&t, &store, &["09:05 [tools] start: Fix the thing."]),
        Status::Queued
    );
    let note = record(ID, "network", "Network drop", TAKEN);
    let done = status(&t, &[note], &[]);
    assert_eq!((done.clone(), done.finished()), (Status::Done, true));
    let mut open = record(ID, "bug", "x", TAKEN);
    open["outcome"] = Value::Null;
    assert_eq!(status(&t, &[open.clone()], &[]).words(), "being looked at");
    open["untaken"] = json!("2026-10-31T09:10:00");
    assert_eq!(status(&t, &[open], &[]).words(), "again in the next batch");
}

#[test]
fn a_row_says_when_newest_first_and_the_counts() {
    let t = Tools::new("rows");
    main_with(&t, "First");
    t.item(
        "bugs",
        "fix",
        json!({"title": "Fix the thing.", "lane": "bugs"}),
    );
    let mut older = record(
        "bbbbbbbbbbbb",
        "network",
        "Network drop",
        "2026-10-30T09:00:10",
    );
    older["failingSince"] = json!("2026-10-30T08:00:00");
    older["outcome"]["at"] = json!("2026-10-30T09:05:00");
    let mut handled = record(ID, "bug", "Fix the thing.", TAKEN);
    handled["outcome"]["at"] = json!("2026-10-31T09:05:00");
    let got = read(&t, &[older, handled], &[]).unwrap();
    let ids: Vec<_> = got.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, [ID, "bbbbbbbbbbbb"], "newest first");
    assert_eq!(
        (got.rows[0].when.as_str(), got.rows[1].when.as_str()),
        ("08:00", "yesterday 08:00")
    );
    assert_eq!(
        (
            got.counts.handled_today,
            got.counts.in_progress,
            got.counts.done,
            got.counts.came_back
        ),
        (1, 1, 1, 0)
    );
    assert!(!got.none_yet && got.bad.is_empty());
}

#[test]
fn a_commit_with_its_title_is_fixed_in_the_first_tag_holding_it() {
    let t = Tools::new("landed");
    let store = [record(ID, "bug", "Fix the thing.", OLD)];
    for (id, title) in [
        ("fix", "Fix the thing."),
        ("another", "Another title entirely"),
        ("yet", "Yet another title"),
    ] {
        t.item("bugs", id, json!({"title": title, "lane": "bugs"}));
    }
    main_with(&t, "First");
    assert_eq!(status(&t, &store, &[]), Status::Queued);
    commit_files(&t, "Fix the thing", &[("b.txt", "b")]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    let got = status(&t, &store, &[]);
    assert_eq!(
        (got.clone(), got.words().as_str()),
        (Status::Unreleased, "fixed, not released yet")
    );
    assert!(got.finished());
    tag_head(&t, "v1.2.4");
    commit_files(&t, "Another", &[("c.txt", "c")]);
    tag_head(&t, "v1.2.5");
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert_eq!(status(&t, &store, &[]), Status::Fixed("v1.2.4".into()));
    let named = [record("cccccccccccc", "bug", "Another title entirely", OLD)];
    assert_eq!(
        status(&t, &named, &[]),
        Status::Queued,
        "no commit names it yet"
    );
    commit_files(&t, "Rewrite the pipe", &[("d.txt", "d")]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &[
            "commit",
            "-q",
            "--amend",
            "-m",
            "Rewrite the pipe\n\nError cccccccccccc, again",
        ],
    );
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert_eq!(status(&t, &named, &[]), Status::Unreleased);
    let longer = [record("ccccccccccc", "bug", "Yet another title", OLD)];
    assert_eq!(
        status(&t, &longer, &[]),
        Status::Queued,
        "ccccccccccc is not cccccccccccc"
    );
    let late = [record(ID, "bug", "Fix the thing.", "2999-01-01T00:00:00")];
    assert_eq!(status(&t, &late, &[]), Status::Queued);
}

#[test]
fn a_queued_item_gone_from_every_folder_is_dropped() {
    let t = Tools::new("dropped");
    main_with(&t, "First");
    let store = [record(ID, "bug", "Gone item.", OLD)];
    let got = status(&t, &store, &[]);
    assert_eq!(
        (got.clone(), got.finished()),
        (Status::Dropped, true),
        "no folder holds it"
    );
    t.item(
        "bugs",
        "gone-item",
        json!({"title": "Gone   item", "lane": "bugs"}),
    );
    assert_eq!(status(&t, &store, &[]), Status::Queued);
    std::fs::remove_file(t.path().join("queue/bugs/gone-item.json")).unwrap();
    t.item("parked/bugs", "other", json!({"title": "Another title.", "lane": "bugs", "parked": {"at": "2026-10-30 10:00", "why": "x"}}));
    assert_eq!(status(&t, &store, &[]), Status::Dropped);
    t.file("queue/items/other.md", &format!("Why: Error {ID} again.\n"));
    assert_eq!(status(&t, &store, &[]), Status::Queued);
    std::fs::remove_file(t.path().join("queue/parked/bugs/other.json")).unwrap();
    t.file("queue/bugs/broken.json", "{ not json");
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(got.rows[0].status, Status::Queued);
    assert!(
        got.bad
            .iter()
            .any(|l| l.starts_with("Errors:") && l.contains("broken.json")),
        "{:?}",
        got.bad
    );
}

#[test]
fn came_back_counts_7_days_only() {
    let t = Tools::new("cameback");
    let back = |id: &str, at: &str| {
        let mut r = record(id, "back", &format!("Back {id}"), TAKEN);
        r["outcome"]["at"] = json!(at);
        r["outcome"]["fixedIn"] = json!("v1.2.0");
        r
    };
    let store = [
        back("dddddddddddd", "2026-10-25T10:00:00"),
        back("eeeeeeeeeeee", "2026-10-23T10:00:00"),
    ];
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(
        got.counts.came_back, 1,
        "6 days ago counts, 8 days ago does not"
    );
    let outcome = got
        .rows
        .iter()
        .find(|r| r.id == "dddddddddddd")
        .unwrap()
        .outcome
        .clone()
        .unwrap();
    assert_eq!(
        (outcome.kind, outcome.fixed_in.as_str()),
        (Ok(errors::Kind::Back), "v1.2.0")
    );
}

#[test]
fn a_kind_banana_is_red_and_counted() {
    let t = Tools::new("banana");
    let store = [record(ID, "banana", "Whatever", TAKEN)];
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(got.rows[0].status, Status::Unknown);
    assert_eq!(got.rows[0].status.words(), "unknown");
    assert_eq!(
        got.rows[0].outcome.as_ref().unwrap().kind,
        Err("banana".to_string())
    );
    let why = format!("Error {ID}: kind \"banana\" is not one the triage gives");
    assert_eq!(got.bad, std::slice::from_ref(&why));
    t.file("state/errors.json", &json!(store).to_string());
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    assert!(
        made["unread"].as_array().unwrap().iter().any(|l| *l == why),
        "{:?}",
        made["unread"]
    );
    let mut r = saved();
    r["errors"] = made["errors"].clone();
    let mut h = drawn_from(Board::new(r), WIDE);
    let head = words_in(&h, "ERRORS");
    let n = head
        .iter()
        .position(|x| x.words == "not read")
        .expect("the head says not read");
    assert!(
        head[n - 1].words == "1" && head[n - 1].colour == prw_ui::theme::SPRING_NIGHT.red,
        "its count is red"
    );
    fold(&mut h, "Errors");
    let texts = words_in(&h, "ERRORS");
    let red = texts
        .iter()
        .find(|x| x.words == why)
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_ui::theme::SPRING_NIGHT.red);
}

#[test]
fn an_errors_json_that_is_no_json_is_red_not_0_counts() {
    let t = Tools::new("nojson");
    t.file("state/errors.json", "{ not json");
    let err = errors::read(&mut Kept::default(), t.path(), &[], true, &now())
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("state/errors.json is not JSON"), "{err}");
    t.file("state/errors.json", r#"{"id": "x"}"#);
    let err = errors::read(&mut Kept::default(), t.path(), &[], true, &now())
        .unwrap_err()
        .to_string();
    assert_eq!(err, "state/errors.json is not a list");
    t.file("state/errors.json", "{ not json");
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let unread = made["unread"].as_array().unwrap();
    assert!(
        unread.iter().any(|l| {
            let s = l.as_str().unwrap();
            s.starts_with("Errors: state/errors.json is not read")
                && s.contains("not JSON")
                && s.contains("Fix or remove it")
        }),
        "{unread:?}"
    );
    let mut r = saved();
    r["errors"] = made["errors"].clone();
    let mut h = drawn_from(Board::new(r), WIDE);
    let texts = words_in(&h, "ERRORS");
    assert!(
        !texts
            .iter()
            .any(|x| x.words.contains("handled today") || x.words.contains("in progress")),
        "a calm 0 is drawn"
    );
    assert!(
        texts
            .iter()
            .any(|x| x.words == "not read" && x.colour == prw_ui::theme::SPRING_NIGHT.red),
        "the head says so"
    );
    fold(&mut h, "Errors");
    let texts = words_in(&h, "ERRORS");
    let red = texts
        .iter()
        .find(|x| {
            x.words.starts_with("Errors: state/errors.json is not read")
                && x.words.contains("not JSON")
                && x.words.contains("Fix or remove it")
        })
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_ui::theme::SPRING_NIGHT.red);
}

#[test]
fn no_errors_json_is_no_errors_yet() {
    let t = Tools::new("noerrors");
    let got = errors::read(&mut Kept::default(), t.path(), &[], true, &now()).unwrap();
    assert!(got.none_yet && got.rows.is_empty() && got.bad.is_empty());
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    assert!(
        !made["unread"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().starts_with("Errors")),
        "{:?}",
        made["unread"]
    );
    let mut r = saved();
    r["errors"] = made["errors"].clone();
    let h = drawn_from(Board::new(r), WIDE);
    assert!(
        words_in(&h, "ERRORS")
            .iter()
            .any(|x| x.words == "No errors yet"),
        "said as such"
    );
}

#[test]
fn a_git_that_fails_and_a_log_that_is_gone_are_said_and_the_rows_stay() {
    let t = Tools::new("gitfails");
    let store = [record(ID, "bug", "Fix the thing.", OLD)];
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(
        got.rows[0].status,
        Status::Queued,
        "the row as the log has it"
    );
    assert!(
        got.bad.iter().any(|l| l.starts_with("Errors: ")),
        "{:?}",
        got.bad
    );
    t.file("state/errors.json", &json!(store).to_string());
    let got = errors::read(&mut Kept::default(), t.path(), &[], false, &now()).unwrap();
    assert_eq!(got.rows[0].status, Status::Unknown);
    assert!(
        got.bad
            .contains(&"Errors: queue.log is gone: where its bug stands is not known".to_string()),
        "{:?}",
        got.bad
    );
}

#[test]
fn clear_done_clears_finished_rows_even_when_same_id_is_still_open() {
    let t = Tools::new("again");
    let mut first = record(ID, "already", "Already fixed", "2026-10-30T09:00:10");
    first["failingSince"] = json!("2026-10-30T08:00:00");
    let newer = record(ID, "bug", "Fix the thing.", TAKEN);
    let other = record("bbbbbbbbbbbb", "known", "Known", "2026-10-30T10:00:10");
    let mut got = read(&t, &[first, newer, other], &[]).unwrap();
    let done = got.finished();
    assert_eq!(
        done,
        [
            "bbbbbbbbbbbb@2026-10-31T08:00:00".to_string(),
            format!("{ID}@2026-10-30T08:00:00"),
        ]
    );
    got.clear(&done, &now());
    assert_eq!(got.rows.len(), 1);
    assert_eq!(got.rows[0].id, ID);
    assert!(!got.rows[0].status.finished());
}

#[test]
fn a_tag_found_is_kept_for_the_next_read() {
    let t = Tools::new("tagkept");
    t.item(
        "bugs",
        "fix",
        json!({"title": "Fix the thing.", "lane": "bugs"}),
    );
    main_with(&t, "First");
    commit_files(&t, "Fix the thing", &[("b.txt", "b")]);
    tag_head(&t, "v1.2.4");
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    t.file(
        "state/errors.json",
        &json!([record(ID, "bug", "Fix the thing.", OLD)]).to_string(),
    );
    let mut kept = Kept::default();
    let now = now();
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let first = errors::read(&mut kept, t.path(), &[], true, &now).unwrap();
    assert_eq!(first.rows[0].status, Status::Fixed("v1.2.4".into()));
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["tag", "-d", "v1.2.4"],
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let again = errors::read(&mut kept, t.path(), &[], true, &now).unwrap();
    assert_eq!(again.rows[0].status, Status::Fixed("v1.2.4".into()));
    let mut fresh = Kept::default();
    prw_dev::reader::landed::keep(&mut fresh, t.path());
    assert_eq!(
        errors::read(&mut fresh, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Unreleased
    );
}

#[test]
fn a_read_with_unchanged_main_spawns_no_git() {
    let t = Tools::new("nogit");
    t.item(
        "bugs",
        "fix",
        json!({"title": "Fix the thing.", "lane": "bugs"}),
    );
    main_with(&t, "First");
    commit_files(&t, "Fix the thing", &[("b.txt", "b")]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    t.file(
        "state/errors.json",
        &json!([record(ID, "bug", "Fix the thing.", OLD)]).to_string(),
    );
    let mut kept = Kept::default();
    let now = now();
    let before = prw_dev::reader::git_runs();
    assert_eq!(
        errors::read(&mut kept, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Queued
    );
    assert_eq!(
        prw_dev::reader::git_runs(),
        before,
        "landed's git calls run off the reader"
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let n = prw_dev::reader::git_runs();
    assert!(n > before);
    assert_eq!(
        errors::read(&mut kept, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Unreleased
    );
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "the reader reads state/.progress-landed.json, not git"
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "main did not move: no git spawned on the slow thread either"
    );
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/heads/queue", "HEAD"],
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "the queue moved, main did not: no git spawned"
    );
    tag_head(&t, "v1.2.4");
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let after_tag = prw_dev::reader::git_runs();
    assert_eq!(
        errors::read(&mut kept, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Fixed("v1.2.4".into())
    );
    assert_eq!(
        prw_dev::reader::git_runs(),
        after_tag,
        "still no git on the reader after a ref move"
    );
}

#[test]
fn an_open_flow_signal_is_a_watching_flow_row_with_no_clear() {
    let t = Tools::new("flow-row");
    t.file(
        "state/flow.json",
        &json!({"at": 1, "failed": "", "signals": [{"id": "late pr shop#1 waits x", "kind": "late", "key": "shop#1", "table": "pr",
            "state": "waits", "since": "x", "line": "Flow: shop#1 Waits 30 min (limit 5), owner app", "first": "2026-10-31T09:00:00.000Z"}]})
        .to_string(),
    );
    let got = read(&t, &[record(ID, "network", "x", TAKEN)], &[]).unwrap();
    let flow = &got.rows[0];
    assert_eq!(
        (
            flow.severity.as_str(),
            flow.source.as_str(),
            flow.message.as_str()
        ),
        (
            "flow",
            "flow look",
            "shop#1 Waits 30 min (limit 5), owner app"
        )
    );
    assert_eq!(flow.id, "flow:late pr shop#1 waits x");
    assert_eq!(flow.status, Status::Watching);
    assert_eq!(flow.status.words(), "watching");
    assert!(!got.finished().contains(&flow.id));
    assert_eq!((got.counts.flow, got.counts.in_progress), (1, 0));
    assert!(!got.none_yet);

    t.file(
        "state/flow.json",
        &json!({"at": 2, "signals": []}).to_string(),
    );
    let none = read(&t, &[], &[]).unwrap();
    assert!(none.rows.is_empty() && none.counts.flow == 0);
}

#[test]
fn read_again_button_and_no_new_errors_state() {
    let t = Tools::new("check-now-ui");
    t.file("state/errors.json", "[]");
    t.file(
        "state/errors-checked.json",
        &json!({"at": "2026-10-31T11:59:55", "new": 0}).to_string(),
    );
    let fresh = read(&t, &[], &[]).unwrap();
    assert!(fresh.no_new && !fresh.checking);

    let mut r = saved();
    r["errors"] = json!({"Ok": fresh});
    let mut h = drawn_from(Board::new(r.clone()), WIDE);
    fold(&mut h, "Errors");
    let words: Vec<String> = words_in(&h, "ERRORS")
        .into_iter()
        .map(|x| x.words)
        .collect();
    assert!(words.iter().any(|w| w == "Read again"), "{words:?}");
    assert!(!words.iter().any(|w| w == "Check now"), "{words:?}");
    assert!(words.iter().any(|w| w == "no new errors"), "{words:?}");

    t.file(
        "state/errors-checked.json",
        &json!({"at": "2026-10-31T11:59:40", "new": 0}).to_string(),
    );
    let stale = read(&t, &[], &[]).unwrap();
    assert!(!stale.no_new);

    t.file("state/errors-check-now", "2026-10-31T11:59:00");
    let busy = read(&t, &[], &[]).unwrap();
    assert!(busy.checking && !busy.no_new);
    r["errors"] = json!({"Ok": busy});
    let mut h = drawn_from(Board::new(r.clone()), WIDE);
    fold(&mut h, "Errors");
    let btn = h
        .query_all_by_label("Read again")
        .next()
        .expect("Read again button");
    assert!(btn.accesskit_node().is_disabled());

    r["errors"] = json!({"Ok": stale});
    r["holds"]["jobs"]["triage"] = json!({"Ok": "11:00"});
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Errors");
    let btn = h
        .query_all_by_label("Read again")
        .next()
        .expect("Read again button");
    assert!(btn.accesskit_node().is_disabled());
}

#[test]
fn invalid_and_missing_topic_states_appear_in_build_errors() {
    let t = Tools::new("topic-errors");
    t.file(
        "topics/valid-ask.md",
        "# ask\n\nNeeds pick.\n\nState: asking.\n",
    );
    t.file(
        "topics/valid-open.md",
        "# open\n\nOngoing.\n\nTracks: tracked-item\nState: open.\n",
    );
    t.file("queue/app/tracked-item.json", "{}");
    t.file("topics/away.md", "# away\n\nNotes.\n");
    t.file("topics/handover-agy.md", "# handover\n\nNo state.\n");
    t.file("topics/missing.md", "# missing\n\nNo state line.\n");
    t.file(
        "topics/stray.md",
        "# stray\n\nBad state.\n\nState: waiting.\n",
    );

    let got = errors::read(&mut Kept::default(), t.path(), &[], true, &now()).unwrap();
    assert_eq!(got.bad.len(), 2, "{:?}", got.bad);
    assert!(
        got.bad
            .iter()
            .any(|l| l.contains("missing.md") && l.contains("missing State")),
        "{:?}",
        got.bad
    );
    assert!(
        got.bad
            .iter()
            .any(|l| l.contains("stray.md") && l.contains("\"waiting\"")),
        "{:?}",
        got.bad
    );
}

#[test]
fn what_happened_takes_width_and_shows_words_before_id() {
    let h = crate::common::card_alone(
        prw_dev::panes::DevCard::BuildAlerts,
        377.0,
        900.0,
        Board::new(saved()),
    );
    assert!(
        h.query_all_by_label("Check now").next().is_none(),
        "BuildAlerts pane must not show Check now"
    );
    assert!(
        h.query_all_by_label("Read again").next().is_some(),
        "BuildAlerts pane must show Read again"
    );
    let when_div = h.get_by_label("Resize When").rect().center().x;
    let what_div = h.get_by_label("Resize What happened").rect().center().x;
    let when_x = h.get_by_label("When").rect().left();
    let when_w = when_div - when_x;
    let what_w = what_div - when_div;
    assert!(
        what_w >= 100.0 && what_w > when_w,
        "What happened ({what_w}) should take remaining width over When ({when_w})"
    );
    let cell_377 = h
        .query_all_by_label_contains("failed")
        .filter_map(|n| {
            let a = n.accesskit_node();
            a.value().or_else(|| a.label())
        })
        .find(|w| w.starts_with("failed"))
        .expect("error cell starts with words at 377 px");
    assert!(cell_377.contains("failed"), "{cell_377:?}");

    let mut full = drawn_from(Board::new(saved()), 1600.0);
    fold(&mut full, "Errors");
    let frame = common::card(&full, "ERRORS").frame;
    let in_errors = |label: &str| {
        full.query_all_by_label(label)
            .find(|n| frame.contains(n.rect().center()))
            .unwrap_or_else(|| panic!("no {label} in ERRORS"))
            .rect()
    };
    let when_div = in_errors("Resize When").center().x;
    let level_div = in_errors("Resize Level").center().x;
    let what_div = in_errors("Resize What happened").center().x;
    let when_x = in_errors("When").left();
    let when_plus_level = (when_div - when_x) + (level_div - when_div);
    assert!(what_div - level_div > when_plus_level);
    let cell = full
        .query_all_by_label_contains("failed")
        .filter_map(|n| {
            let a = n.accesskit_node();
            a.value().or_else(|| a.label())
        })
        .find(|w| w.contains("a1b2c3d4e5f6"))
        .expect("error cell with words and id");
    let words_at = cell.find("failed").unwrap();
    let id_at = cell.find("a1b2c3d4e5f6").unwrap();
    assert!(words_at < id_at, "expected words before id in {cell:?}");
}

#[test]
fn unread_errors_json_names_file_and_action() {
    let line = errors::unread_line(&prw_dev::Error::Unread(
        "errors: missing field `done`".into(),
    ));
    assert!(line.contains("state/errors.json"), "{line}");
    assert!(line.contains("Fix or remove it"), "{line}");
    assert!(
        line.starts_with("Errors: state/errors.json is not read"),
        "{line}"
    );
    assert_ne!(line.trim(), "missing field `done`");
}

#[test]
fn untaken_entry_shows_its_reason_or_default_and_clears_when_taken_again() {
    let t = Tools::new("untaken-why");
    let mut with_why = record(ID, "bug", "x", TAKEN);
    with_why["outcome"] = Value::Null;
    with_why["untaken"] = json!("2026-10-31T09:10:00");
    with_why["why"] = json!("waits for room");
    let got = status(&t, &[with_why.clone()], &[]);
    assert_eq!(got.words(), "waits for room");
    assert!(!got.finished());

    let mut legacy = with_why.clone();
    legacy.as_object_mut().unwrap().remove("why");
    let got_legacy = status(&t, &[legacy], &[]);
    assert_eq!(got_legacy.words(), "again in the next batch");
    assert!(!got_legacy.finished());

    let mut taken_again = with_why;
    taken_again["untaken"] = Value::Null;
    taken_again["why"] = Value::Null;
    assert_eq!(status(&t, &[taken_again], &[]).words(), "being looked at");
}

#[test]
fn counts_missing_done_deserializes_to_zero() {
    let counts: errors::Counts =
        serde_json::from_str(r#"{"handled_today":2,"in_progress":1,"came_back":0}"#).unwrap();
    assert_eq!(counts.done, 0);
    assert_eq!(counts.handled_today, 2);
}

#[test]
fn unreadable_state_files_are_named_not_empty() {
    use prw_dev::errors::watch::{CHECKED, CHECK_NOW};
    use prw_dev::reader::landed::{self, Open, FILE as LANDED};
    use std::collections::BTreeMap;
    use std::fs;

    let t = Tools::new("errors-landed-unread");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    let now = prw_dev::reader::moment::local("2026-10-31T12:00:00").unwrap();

    let mut titles = BTreeMap::new();
    titles.insert(
        "an item".into(),
        Open {
            taken: 0,
            ids: vec![],
            queued: false,
        },
    );
    assert!(landed::landed(&mut Kept::default(), t.path(), &titles).is_ok());
    fs::write(state.join(LANDED), [0xff, 0xfe]).unwrap();
    let why = landed::landed(&mut Kept::default(), t.path(), &titles)
        .err()
        .expect("unreadable landed file must fail")
        .to_string();
    assert_eq!(why, format!("state/{LANDED} cannot be read"));

    for file in [CHECK_NOW, CHECKED] {
        let path = state.join(file);
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let got = errors::read(&mut Kept::default(), t.path(), &[], true, &now).unwrap();
        let want = format!("Errors: state/{file} cannot be read");
        assert!(got.bad.contains(&want), "{file}: {:?}", got.bad);
        fs::remove_file(&path).unwrap();
    }
}
