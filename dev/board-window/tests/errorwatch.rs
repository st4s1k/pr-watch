// The error records (src/errors/: watch.rs, store.rs, cameback.rs) on a made-up world: what the errors loop takes for its
// triage and when, what it keeps of each (state/errors.json), what each verb of `errorwatch` does, one that came back after
// its fix shipped (from a made-up PR Watch record's "version"), and the runners' own errors beside PR Watch's. Then the real
// world's two files in a temp tools folder. They were runner/ts/tests/errorwatch.test.mjs. PR Watch's command and queue-add
// are made up: nothing real is read or written. The devboard's rows: tests/errors.rs.
#[path = "common/queueworld.rs"]
mod queueworld;
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{ToSpan, Zoned};
use prw_dev::errors::cameback::CameBack;
use prw_dev::errors::store::Entry;
use prw_dev::errors::watch::{ErrorWatch, Told, WatchWorld, USAGE};
use prw_dev::errors::world::Real;
use prw_dev::Error;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const TITLE: &str = "Background reviews may run git log.";
const FIX: &str = "Background reviews may run git log";
const AGAIN: &str = "Background reviews still run git log.";
const QUEUED: &str = "bugs place 3 of 9: after 'x', before 'y'";
const ITEM_PATH: &str = "/t/sessions/error-a.item";
const RUNNER: &str = "runner-aaaaaaaaaaaa";

fn item() -> String {
    format!("**{AGAIN}** *(S · bug)* The record says a step was refused: git log.\n")
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

/// A record of PR Watch's, failing since 17:00 UTC, with `more` over it
fn record(id: &str, more: Value) -> Value {
    let failing = "2026-10-06T17:00:00Z";
    let mut r = json!({"id": id, "version": "v1.156.3", "severity": "warning", "source": "background reviews", "message": format!("record {id}"), "detail": "d",
        "failingSince": failing, "firstSeen": failing, "recoveredAt": null, "acknowledged": false});
    r.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    r
}

/// A runner's own error, as runner.rs makes one
fn runner(more: Value) -> Value {
    let mut r = json!({"id": RUNNER, "severity": "error", "source": "Tests runner", "message": "not queued: x", "detail": null, "link": null,
        "failingSince": "2026-10-06T20:00:00", "firstSeen": "k", "count": 1, "lane": "tools"});
    r.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    r
}

/// A made-up world: PR Watch's records (`records`, or what its command gives: `read`), the runners' own errors (`runner`,
/// none: the board cannot be read), the two state files in memory; what was asked of PR Watch (`calls`), what queue-add was
/// given (`queued`), each word on the read (`unread`) and what a call printed (`out`, a refusal as "FAILED ...")
struct Made {
    minutes: i64,
    records: Vec<Value>,
    read: Option<(i32, String)>,
    runner: Option<Vec<Value>>,
    added: (i32, String),
    told: Option<Told>,
    store: Vec<Entry>,
    health: Option<Value>,
    files: BTreeMap<String, String>,
    calls: Vec<Vec<String>>,
    queued: Vec<(String, String)>,
    unread: Vec<Option<String>>,
    out: Vec<String>,
}

impl Made {
    fn new() -> Made {
        Made {
            minutes: 0,
            records: vec![],
            read: None,
            runner: Some(vec![]),
            added: (0, QUEUED.into()),
            told: None,
            store: vec![],
            health: None,
            files: BTreeMap::new(),
            calls: vec![],
            queued: vec![],
            unread: vec![],
            out: vec![],
        }
    }

    /// The ids a take gives, that many minutes after 21:00
    fn take(&mut self, minutes: i64) -> Vec<String> {
        self.minutes = minutes;
        let taken = ErrorWatch::take(self);
        self.minutes = 0;
        taken
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect()
    }

    /// `errorwatch <argv>` at 21:00: what it printed
    fn cli(&mut self, argv: &[&str]) -> String {
        self.out.clear();
        ErrorWatch::run(self, &words(argv));
        self.out.join("\n")
    }

    /// Those records taken by a batch at 21:00 (the first run noted nothing)
    fn taken(&mut self, ids: &[&str]) {
        self.records = vec![];
        self.take(-30);
        self.records = ids.iter().map(|i| record(i, json!({}))).collect();
        assert_eq!(self.take(0), ids);
    }

    fn outcome(&self, n: usize) -> &Value {
        &self.store[n]["outcome"]
    }
}

impl WatchWorld for Made {
    fn now(&mut self) -> Zoned {
        date(2026, 10, 6)
            .at(21, 0, 0, 0)
            .to_zoned(TimeZone::system())
            .unwrap()
            .checked_add(self.minutes.minutes())
            .unwrap()
    }
    fn ctl(&mut self, args: &[String]) -> (i32, String) {
        self.calls.push(args.to_vec());
        match args[0].as_str() {
            "errors" if args[1] == "--json" => self.read.clone().unwrap_or_else(|| {
                (
                    0,
                    json!({"errors": self.records, "summary": {}, "version": "v1"}).to_string(),
                )
            }),
            "errors-ack" => (0, (args.len() - 1).to_string()),
            _ => (2, String::new()),
        }
    }
    fn told(&mut self) -> Option<Told> {
        self.told.clone()
    }
    fn save_told(&mut self, told: &Told) {
        self.told = Some(told.clone());
    }
    fn store(&mut self) -> Vec<Entry> {
        self.store.clone()
    }
    fn save_store(&mut self, entries: &[Entry]) {
        self.store = entries.to_vec();
    }
    fn health(&mut self) -> Option<Value> {
        self.health.clone()
    }
    fn read_failed(&mut self, why: Option<&str>) {
        self.unread.push(why.map(String::from));
    }
    fn read(&mut self, path: &str) -> Result<String, Error> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| Error::Failed(format!("{path}: no such file")))
    }
    fn write(&mut self, path: &str, text: &str) -> Result<(), Error> {
        self.files.insert(path.into(), text.into());
        Ok(())
    }
    fn queue_add(&mut self, name: &str, item: &str) -> (i32, String) {
        self.queued.push((name.into(), self.files[item].clone()));
        self.added.clone()
    }
    fn runner_errors(&mut self) -> Option<Vec<Value>> {
        self.runner.clone()
    }
    fn print(&mut self, line: &str) {
        self.out.push(line.into());
    }
    fn fail(&mut self, line: &str) {
        self.out.push(format!("FAILED {line}"));
    }
}

#[test]
fn the_first_run_notes_what_is_there_and_tells_only_what_comes_after_once() {
    let mut k = Made::new();
    k.records = vec![record("a", json!({})), record("b", json!({}))];
    assert!(k.take(0).is_empty());
    k.records.push(record("c", json!({})));
    assert_eq!(k.take(0), ["c"]);
    assert!(k.take(20).is_empty());
}

#[test]
fn new_records_within_ten_minutes_of_a_batch_wait_for_the_next() {
    let mut k = Made::new();
    k.records = vec![record("a", json!({}))];
    k.take(0);
    k.records.push(record("b", json!({})));
    assert_eq!(k.take(0), ["b"]);
    k.records.push(record("c", json!({})));
    assert!(k.take(5).is_empty());
    assert_eq!(k.take(11), ["c"]);
}

#[test]
fn recovered_acknowledged_and_info_records_are_not_told_one_failing_again_is() {
    let mut k = Made::new();
    k.records = vec![record("a", json!({}))];
    k.take(0);
    k.records = vec![
        record("a", json!({"recoveredAt": "2026-10-06T18:00:00Z"})),
        record("b", json!({"acknowledged": true})),
        record("c", json!({"severity": "info"})),
    ];
    assert!(k.take(0).is_empty());
    k.records = vec![record(
        "a",
        json!({"failingSince": "2026-10-06T19:00:00Z", "firstSeen": "2026-10-06T19:00:00Z", "recoveredAt": "2026-10-06T18:00:00Z"}),
    )];
    assert_eq!(k.take(0), ["a"]);
}

#[test]
fn nothing_is_told_while_the_health_check_is_red_and_what_recovered_meanwhile_never() {
    let mut k = Made::new();
    k.records = vec![record("a", json!({}))];
    k.take(0);
    k.health = Some(json!({"green": false, "at": "2026-10-06T21:00:00"}));
    k.records = vec![
        record("a", json!({})),
        record("b", json!({})),
        record("c", json!({})),
    ];
    assert!(k.take(0).is_empty());
    assert!(k.take(4).is_empty()); // still fresh
    k.health = Some(json!({"green": true, "at": "2026-10-06T21:00:00"}));
    k.records = vec![
        record("a", json!({})),
        record("b", json!({"recoveredAt": "2026-10-06T18:00:00Z"})),
        record("c", json!({})),
    ];
    assert_eq!(k.take(0), ["c"]);
    k.health = Some(json!({"green": false, "at": "2026-10-06T21:00:00"}));
    k.records.push(record("d", json!({})));
    assert_eq!(k.take(16), ["d"]); // a red older than 5 min holds nothing: no health loop runs
}

#[test]
fn a_batch_given_back_is_new_again_and_records_are_acknowledged_through_pr_watchs_command() {
    let mut k = Made::new();
    k.taken(&["b"]);
    ErrorWatch::untake(&mut k, &words(&["b"]));
    assert_eq!(k.take(1), ["b"]);
    k.calls.clear();
    assert_eq!(ErrorWatch::ack(&mut k, &words(&["z", "y"])), 2);
    assert_eq!(k.calls, [words(&["errors-ack", "z", "y"])]);
    assert_eq!(ErrorWatch::ack(&mut k, &words(&["p", "q", "r"])), 3); // many ids, one call
    assert_eq!(
        k.calls.last().unwrap(),
        &words(&["errors-ack", "p", "q", "r"])
    );
    k.read = Some((2, String::new())); // no prw
    assert_eq!(
        ErrorWatch::look(&mut k).map_err(|e| e.to_string()),
        Err("prw did not run".to_string())
    );
}

#[test]
fn each_record_taken_is_kept_as_taken_with_no_outcome_yet() {
    let mut k = Made::new();
    k.taken(&["a", "b"]);
    let kept: Vec<Value> = k
        .store
        .iter()
        .map(|e| {
            json!([
                e["id"],
                e["message"],
                e["failingSince"],
                e["taken"],
                e["outcome"],
                e["untaken"],
                e["toldDev"]
            ])
        })
        .collect();
    assert_eq!(
        kept,
        [
            json!([
                "a",
                "record a",
                "2026-10-06T17:00:00Z",
                "2026-10-06T21:00:00",
                null,
                null,
                null
            ]),
            json!([
                "b",
                "record b",
                "2026-10-06T17:00:00Z",
                "2026-10-06T21:00:00",
                null,
                null,
                null
            ])
        ]
    );
    assert_eq!(k.told.as_ref().unwrap().sent, json!("2026-10-06T21:00:00"));
}

#[test]
fn outcome_records_the_triages_word_and_refuses_a_kind_or_a_record_it_does_not_know() {
    let mut k = Made::new();
    k.taken(&["a"]);
    assert_eq!(k.cli(&["--outcome", "a", "bug", TITLE]), "");
    assert_eq!(
        k.outcome(0),
        &json!({"kind": "bug", "text": TITLE, "title": TITLE, "at": "2026-10-06T21:00:00"})
    );
    assert_eq!(k.cli(&["--outcome", "a", "maybe", "x"]), "FAILED errorwatch --outcome: the kind is one of bug, already, network, known, other, not 'maybe' (one that came back: --back)");
    assert_eq!(
        k.cli(&["--outcome", "zz", "network", "x"]),
        "FAILED errorwatch --outcome: no record zz was taken"
    );
    assert!(k
        .cli(&["--outcome", "a", "back", AGAIN])
        .ends_with("(one that came back: --back)"));
    assert_eq!(
        k.cli(&["--outcome", "a", "network", "GitHub", "did", " not answer"]),
        ""
    ); // the words after the kind are its text
    assert_eq!(k.outcome(0)["text"], "GitHub did not answer");
    assert_eq!(k.outcome(0)["title"], Value::Null);
}

#[test]
fn settle_acknowledges_what_has_an_outcome_and_gives_back_what_has_none() {
    let mut k = Made::new();
    k.taken(&["a", "b", "c"]);
    k.cli(&["--outcome", "a", "bug", TITLE]);
    k.cli(&["--outcome", "b", "network", "GitHub did not answer"]);
    assert_eq!(
        k.cli(&["--settle", "a", "b", "c"]),
        "1 bug queued, 1 network, 1 with no outcome: again in the next batch"
    );
    assert_eq!(k.calls.last().unwrap(), &words(&["errors-ack", "a", "b"]));
    assert_eq!(k.take(11), ["c"]);
    assert_eq!(k.cli(&["--settle"]), "nothing to settle");
}

#[test]
fn untake_with_no_ids_gives_back_what_a_stopped_loop_was_triaging() {
    let mut k = Made::new();
    k.taken(&["a", "b"]);
    k.cli(&["--outcome", "a", "known", "the nightly restart"]);
    k.cli(&["--untake"]);
    assert_eq!(
        (&k.store[0]["untaken"], &k.store[1]["untaken"]),
        (&Value::Null, &json!("2026-10-06T21:00:00"))
    ); // the decided one stays done
    assert_eq!(k.take(1), ["b"]);
}

#[test]
fn one_given_back_and_closed_in_pr_watch_meanwhile_is_settled_as_gone() {
    let mut k = Made::new();
    k.taken(&["a"]);
    ErrorWatch::untake(&mut k, &words(&["a"]));
    k.records = vec![record("a", json!({"acknowledged": true}))];
    assert!(k.take(1).is_empty());
    assert_eq!(
        k.outcome(0),
        &json!({"kind": "gone", "text": "closed in PR Watch before the triage", "title": null, "at": "2026-10-06T21:01:00"})
    );
    k.take(5);
    assert_eq!(k.outcome(0)["at"], "2026-10-06T21:01:00"); // settled once: a later look leaves it
}

#[test]
fn a_record_failing_again_is_a_new_entry_the_old_one_kept() {
    let mut k = Made::new();
    k.taken(&["a"]);
    k.cli(&["--outcome", "a", "network", "x"]);
    k.records = vec![record("a", json!({"failingSince": "2026-10-06T21:05:00Z"}))];
    assert_eq!(k.take(11), ["a"]);
    let kept: Vec<(&Value, bool)> = k
        .store
        .iter()
        .map(|e| (&e["failingSince"], e["outcome"].is_null()))
        .collect();
    assert_eq!(
        kept,
        [
            (&json!("2026-10-06T17:00:00Z"), false),
            (&json!("2026-10-06T21:05:00Z"), true)
        ]
    );
}

#[test]
fn clear_shown_takes_out_what_the_board_saw_finished() {
    let mut k = Made::new();
    k.taken(&["a", "b", "c", "d"]);
    k.cli(&["--outcome", "a", "network", "x"]);
    k.cli(&["--outcome", "c", "bug", TITLE]);
    assert_eq!(k.cli(&["--clear-shown", "c", "d"]), "1"); // landed from the cloud: the board says fixed; d is still looked at
    let ids: Vec<&Value> = k.store.iter().map(|e| &e["id"]).collect();
    assert_eq!(ids, ["a", "b", "d"]);
    assert_eq!(k.cli(&["--clear-shown"]), "0");
}

#[test]
fn each_record_taken_keeps_the_version_pr_watch_wrote_on_it_else_none() {
    let mut k = Made::new();
    k.take(-30);
    let mut bare = record("b", json!({}));
    bare.as_object_mut().unwrap().remove("version");
    k.records = vec![
        record("a", json!({})),
        bare,
        record("d", json!({"version": "v1.150.0"})),
    ];
    let taken = ErrorWatch::take(&mut k);
    let versions = [json!("v1.156.3"), Value::Null, json!("v1.150.0")];
    assert_eq!(
        taken
            .iter()
            .map(|r| r["version"].clone())
            .collect::<Vec<_>>(),
        versions
    );
    assert_eq!(
        k.store
            .iter()
            .map(|e| e["version"].clone())
            .collect::<Vec<_>>(),
        versions
    );
    assert_eq!(
        taken[0],
        json!({"id": "a", "severity": "warning", "source": "background reviews", "message": "record a", "detail": "d", "fixHint": null, "link": null,
        "firstSeen": "2026-10-06T17:00:00Z", "failingSince": "2026-10-06T17:00:00Z", "count": null, "version": "v1.156.3"})
    ); // what the triage reads
}

#[test]
fn a_failed_read_starts_no_triage_and_says_why_a_good_read_clears_it() {
    let mut k = Made::new();
    k.records = vec![record("a", json!({}))];
    k.take(-30);
    k.records = vec![record("b", json!({}))];
    for (read, why) in [
        ((2, ""), "prw did not run"),
        ((1, ""), "prw errors exited 1"),
        ((0, "x"), "prw errors printed no JSON"),
        ((0, "[]"), "prw errors gave no \"errors\" list"),
    ] {
        k.read = Some((read.0, read.1.to_string()));
        assert!(k.take(0).is_empty());
        assert_eq!(k.unread.last().unwrap().as_deref(), Some(why));
    }
    k.read = None;
    assert_eq!(k.take(0), ["b"]);
    assert_eq!(k.unread.last().unwrap(), &None);
}

#[test]
fn versions_compare_by_their_numbers() {
    assert!(CameBack::holds("v1.156.10", "v1.156.9"));
    assert!(CameBack::holds("v1.156.3", "v1.156.3"));
    assert!(CameBack::holds("v1.156", "v1.156.0"));
    assert!(!CameBack::holds("v1.99.0", "v1.100.0"));
    assert!(!CameBack::holds("", "v1.100.0"));
    assert!(!CameBack::holds("v1.x.0", "v1.0.0"));
}

#[test]
fn one_on_the_fixs_version_or_later_came_back_its_item_opens_with_that_fix_and_is_queued() {
    let mut k = Made::new();
    k.taken(&["a"]); // on v1.156.3
    k.files.insert(ITEM_PATH.into(), item());
    assert_eq!(
        k.cli(&["--back", "a", ITEM_PATH, "v1.156.0", "abcdef1234567", FIX]),
        QUEUED
    );
    let opened = format!("**{AGAIN}** *(S · bug)* Came back after {FIX} (v1.156.0), commit abcdef1: start from why that fix did not hold. The record says a step was refused: git log.\n");
    assert_eq!(k.queued, [("error-a".to_string(), opened)]);
    assert_eq!(
        k.outcome(0),
        &json!({"kind": "back", "text": AGAIN, "title": AGAIN, "at": "2026-10-06T21:00:00", "fix": FIX, "fixedIn": "v1.156.0", "commit": "abcdef1234567"})
    );
    assert_eq!(k.cli(&["--settle", "a"]), "1 came back");
}

#[test]
fn one_from_before_the_fix_is_not_back_nothing_queued_nothing_recorded_nor_one_on_no_known_version()
{
    let mut k = Made::new();
    k.taken(&["a"]);
    k.files.insert(ITEM_PATH.into(), item());
    assert_eq!(k.cli(&["--back", "a", ITEM_PATH, "v1.157.0", "abcdef1", FIX]), "FAILED not back: record a happened on v1.156.3, not on v1.157.0 or later; record it already or known");
    assert_eq!(k.files[ITEM_PATH], item());
    assert!(k.queued.is_empty() && k.outcome(0).is_null());
    k.store[0].insert("version".into(), Value::Null);
    assert!(k
        .cli(&["--back", "a", ITEM_PATH, "v1.150.0", "abcdef1", FIX])
        .contains("happened on a version nothing tells"));
    assert_eq!(
        k.cli(&["--back", "zz", ITEM_PATH, "v1.150.0", "abcdef1", FIX]),
        "FAILED errorwatch --back: no record zz was taken"
    );
}

#[test]
fn a_queue_add_that_fails_records_nothing_and_the_item_opens_once_when_tried_again() {
    let mut k = Made::new();
    k.taken(&["a"]);
    k.added = (
        1,
        "not queued: its first line does not begin with its bold title".into(),
    );
    k.files.insert(ITEM_PATH.into(), item());
    assert!(k
        .cli(&["--back", "a", ITEM_PATH, "v1.156.0", "abcdef1", FIX])
        .starts_with("FAILED errorwatch --back: not queued: not queued: its first"));
    assert!(k.outcome(0).is_null());
    let once = k.files[ITEM_PATH].clone();
    assert_eq!(
        CameBack::opened(&once, &CameBack::opening(FIX, "v1.156.0", "abcdef1")),
        once
    );
    assert_eq!(
        CameBack::opened("**A title.** Its words.", "L."),
        "**A title.** L. Its words."
    ); // no tag: after the title alone
}

#[test]
fn a_runner_error_is_taken_once_not_again_on_a_second_read() {
    let mut k = Made::new();
    k.take(-30); // the first run notes nothing
    k.runner = Some(vec![runner(json!({}))]);
    assert_eq!(k.take(0), [RUNNER]);
    assert!(k.take(11).is_empty()); // read again 11 min later: told already
    let e = &k.store[0];
    assert_eq!(
        json!([e["id"], e["source"], e["lane"], e["failingSince"]]),
        json!([RUNNER, "Tests runner", "tools", "2026-10-06T20:00:00"])
    );
    k.runner = Some(vec![]);
    assert!(k.take(22).is_empty());
}

#[test]
fn a_runner_error_given_back_and_gone_from_the_board_is_settled_as_gone_not_left_open() {
    let mut k = Made::new();
    k.take(-30);
    k.runner = Some(vec![runner(json!({}))]);
    k.take(0);
    ErrorWatch::untake(&mut k, &words(&[RUNNER]));
    k.runner = Some(vec![]);
    k.take(11);
    assert_eq!(k.outcome(0)["kind"], "gone");
}

#[test]
fn settle_acknowledges_no_runner_id_in_pr_watch() {
    let mut k = Made::new();
    k.take(-30);
    k.records = vec![record("r1", json!({}))];
    k.runner = Some(vec![runner(json!({}))]);
    assert_eq!(k.take(0), ["r1", RUNNER]);
    k.cli(&["--outcome", "r1", "network", "x"]);
    k.cli(&["--outcome", RUNNER, "bug", "A title."]);
    k.calls.clear();
    assert_eq!(
        k.cli(&["--settle", "r1", RUNNER]),
        "1 network, 1 bug queued"
    );
    assert_eq!(k.calls, [words(&["errors-ack", "r1"])]);
    k.calls.clear();
    k.cli(&["--settle", RUNNER]);
    assert!(k.calls.is_empty()); // only runner ids: PR Watch is not asked
}

#[test]
fn lines_prints_a_records_dev_line_once() {
    let mut k = Made::new();
    k.take(-30);
    k.runner = Some(vec![runner(json!({}))]);
    k.take(0);
    assert_eq!(k.cli(&["--lines", RUNNER]), ""); // no outcome yet: no line
    k.cli(&["--outcome", RUNNER, "bug", "The queue takes a tree."]);
    assert_eq!(
        k.cli(&["--lines", RUNNER]),
        "Error: Tests runner: not queued: x. Queued: tools bug \"The queue takes a tree.\"."
    );
    assert_eq!(k.cli(&["--lines", RUNNER]), ""); // told: not again
    assert_eq!(k.store[0]["toldDev"], "2026-10-06T21:00:00");
}

#[test]
fn network_drops_come_as_one_message_and_a_later_drop_as_another() {
    let mut k = Made::new();
    k.taken(&["a", "b", "c"]);
    for (i, src) in [("a", "arch"), ("b", "orders"), ("c", "arch")] {
        k.store.iter_mut().find(|e| e["id"] == i).unwrap()["source"] = json!(src);
        k.cli(&["--outcome", i, "network", "x"]);
    }
    assert_eq!(
        k.cli(&["--lines", "a", "b", "c"]),
        "Network drop: 2 reads failed (arch, orders), nothing queued."
    );
    k.records = vec![record("d", json!({}))];
    k.take(3);
    k.minutes = 3; // the drop goes on: no new message
    k.cli(&["--outcome", "d", "network", "x"]);
    assert_eq!(k.cli(&["--lines", "d"]), "");
    k.records = vec![record("e", json!({}))];
    k.take(30);
    k.minutes = 30; // a drop long after: a second message
    k.cli(&["--outcome", "e", "network", "x"]);
    assert_eq!(
        k.cli(&["--lines", "e"]),
        "Network drop: 1 read failed (background reviews), nothing queued."
    );
}

#[test]
fn a_board_that_cannot_be_read_closes_nothing_and_a_stop_into_the_next_day_is_not_taken_again() {
    let mut k = Made::new();
    k.take(-30);
    k.runner = Some(vec![runner(json!({}))]);
    k.take(0);
    ErrorWatch::untake(&mut k, &words(&[RUNNER]));
    k.runner = None; // the board's read failed
    k.take(11);
    assert!(k.outcome(0).is_null());
    k.runner = Some(vec![runner(json!({"failingSince": "2026-10-07T09:15:00"}))]); // the same stop, a day later
    assert_eq!(k.take(22), [RUNNER]); // it was given back: it comes again, once
    assert!(k.take(33).is_empty());
    k.runner = Some(vec![runner(json!({"failingSince": "2026-10-08T09:15:00"}))]);
    assert!(k.take(44).is_empty()); // the same key, a day later: no new failure
    k.runner = Some(vec![]);
    k.take(55);
    k.runner = Some(vec![runner(json!({}))]); // gone, then back
    assert_eq!(k.take(66), [RUNNER]);
}

#[test]
fn a_wrong_call_says_the_usage_and_fails() {
    let mut k = Made::new();
    let wrong: [&[&str]; 5] = [
        &[],
        &["--list"],
        &["--clear-done"],
        &["--outcome", "a", "bug"],
        &["--back", "a", "b", "c", "d"],
    ];
    for argv in wrong {
        assert_eq!(k.cli(argv), format!("FAILED {USAGE}"), "{argv:?}");
    }
    assert_eq!(k.cli(&["--ack"]), "0"); // no id: PR Watch is not asked
    assert!(k.calls.is_empty());
}

/// The real world of a temp tools folder, saying nothing on the screen
fn real(name: &str) -> (Real, std::path::PathBuf) {
    let tools = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("errorwatch-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(&tools).unwrap();
    let mut w = Real::at(&tools);
    w.ship.loud = false;
    (w, tools)
}

#[test]
fn the_real_world_keeps_both_files_as_node_wrote_them_and_the_newest_200() {
    let (mut w, tools) = real("files");
    assert_eq!((w.told(), w.store().len(), w.health()), (None, 0, None));
    let told = Told {
        told: [
            ("a".to_string(), json!("2026-10-06T17:00:00Z")),
            ("é".to_string(), Value::Null),
        ]
        .into_iter()
        .collect(),
        sent: json!("2026-10-06T21:00:00"),
    };
    w.save_told(&told);
    assert_eq!(
        fs::read_to_string(tools.join("state/.errors-told.json")).unwrap(),
        r#"{"sent": "2026-10-06T21:00:00", "told": {"a": "2026-10-06T17:00:00Z", "\u00e9": null}}"#
    );
    assert_eq!(w.told(), Some(told));
    fs::write(tools.join("state/.errors-told.json"), "{}").unwrap();
    assert_eq!(w.told(), None); // an empty record is the first run
    let many: Vec<Entry> = (0..205)
        .map(|n| json!({"id": format!("e{n}")}).as_object().unwrap().clone())
        .collect();
    w.save_store(&many);
    let kept = w.store();
    assert_eq!(
        (kept.len(), &kept[0]["id"], &kept[199]["id"]),
        (200, &json!("e5"), &json!("e204"))
    );
    assert!(fs::read_to_string(tools.join("state/errors.json"))
        .unwrap()
        .starts_with("[\n {\n  \"id\": \"e5\"\n },\n")); // indent 1
    let left: Vec<String> = fs::read_dir(tools.join("state"))
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    fs::write(tools.join("state/errors.json"), "not json").unwrap();
    assert!(w.store().is_empty());
}

#[test]
fn the_real_world_says_a_failed_read_once_while_the_reason_is_the_same() {
    let (mut w, tools) = real("unread");
    fs::create_dir_all(tools.join("state")).unwrap();
    for why in [
        Some("prw did not run"),
        Some("prw did not run"),
        None,
        Some("prw did not run"),
        Some("prw errors exited 1"),
    ] {
        w.read_failed(why);
    }
    let log = fs::read_to_string(tools.join("state/queue.log")).unwrap();
    let said: Vec<&str> = log.lines().map(|l| &l[17..]).collect();
    assert_eq!(
        said,
        [
            "errors: PR Watch's errors cannot be read: prw did not run",
            "errors: PR Watch's errors cannot be read: prw did not run",
            "errors: PR Watch's errors cannot be read: prw errors exited 1"
        ]
    );
    assert!(!tools.join("state/errors-read.json").exists());
}

// The real queue-add, in this process: one that came back is in the Bugs queue folder with its fix named, and kept as back
#[test]
fn the_real_world_queues_one_that_came_back_in_this_process() {
    let made = queueworld::ready("errorwatch-back");
    let mut w = Real::at(&made.q.tools);
    w.ship.q = queueworld::queue_of(&made.clone);
    w.ship.loud = false;
    w.save_store(&[json!({"id": "a", "version": "v1.156.3", "outcome": null})
        .as_object()
        .unwrap()
        .clone()]);
    let path = made.q.tools.join("sessions/error-a.item");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, item()).unwrap();
    ErrorWatch::run(
        &mut w,
        &words(&[
            "--back",
            "a",
            path.to_str().unwrap(),
            "v1.156.0",
            "abcdef1234567",
            FIX,
        ]),
    );
    assert_eq!((w.errs.clone(), w.out.len()), (vec![], 1));
    assert!(
        w.out[0].starts_with("bugs place 1 of 1")
            && w.out[0].ends_with("wrote ~/.pr-watch-dev/queue/bugs/error-a.json"),
        "{}",
        w.out[0]
    );
    let words_kept = fs::read_to_string(made.q.pairs.root.join("items/error-a.md")).unwrap();
    assert!(words_kept.contains(&format!("Came back after {FIX} (v1.156.0), commit abcdef1: start from why that fix did not hold.")), "{words_kept}");
    assert_eq!(
        queueworld::json_of(&made.q, "bugs/error-a.json")["title"],
        AGAIN
    );
    let outcome = &w.store()[0]["outcome"];
    assert_eq!(
        (&outcome["kind"], &outcome["title"], &outcome["fixedIn"]),
        (&json!("back"), &json!(AGAIN), &json!("v1.156.0"))
    );
    assert!(!made.q.tools.join("state/.errors-told.json.lock.d").exists());
}

#[test]
fn lines_fold_records_of_one_queued_item_into_one_message() {
    let mut k = Made::new();
    k.taken(&["a", "b", "c", "d"]);
    for i in ["a", "b", "c", "d"] {
        k.cli(&["--outcome", i, "already", "Item one."]);
    }
    assert_eq!(
        k.cli(&["--lines", "a", "b", "c", "d"]),
        "4 records fold into the queued item \"Item one.\"."
    );
}

#[test]
fn lines_give_each_queued_item_its_own_count_and_a_record_with_no_item_its_own_line() {
    let mut k = Made::new();
    k.taken(&["a", "b", "c", "d", "e"]);
    for (i, kind, text) in [
        ("a", "already", "One."),
        ("b", "already", "Two."),
        ("c", "already", "One."),
        ("d", "already", "Two."),
        ("e", "network", "drop"),
    ] {
        k.cli(&["--outcome", i, kind, text]);
    }
    let out = k.cli(&["--lines", "a", "b", "c", "d", "e"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[..2],
        [
            "2 records fold into the queued item \"One.\".",
            "2 records fold into the queued item \"Two.\"."
        ]
    );
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[2],
        "Network drop: 1 read failed (background reviews), nothing queued."
    );
}
