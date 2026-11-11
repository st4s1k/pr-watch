// The groom's list verbs in Rust (src/cmds/groom.rs): turn, begin, drop, move, words and summary, in made-up clones with a bare origin in
// temp folders, nothing of this Mac's read or written. They were runner/ts/tests/groomtool.test.mjs, whose queue was a stand-in: here the
// real queue folder moves. Dropped with their node: an untagged item in a turn (a pair always has a size).
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::cmds::groom;
use queueworld::*;
use serde_json::{json, Value};
use std::fs;

/// `groom <args>` on `w`'s queue: (exit code, stdout, stderr)
fn run(w: &World, args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    groom::run_on(&w.q, &args)
}

/// This Mac's time `hours` ago, as an item's queued field
fn ago(hours: i64) -> String {
    jiff::Zoned::now().saturating_sub(jiff::SignedDuration::from_hours(hours)).strftime("%Y-%m-%d %H:%M").to_string()
}

/// A queued item of `lane` that the 3-day rule leaves alone
fn fresh(w: &World, lane: &str, id: &str, title: &str, size: &str) {
    put(&w.q, "queued", lane, id, title, json!({"size": size, "kind": "feature", "queued": ago(1)}), false);
}

fn state(w: &World, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(w.q.tools.join("state").join(name)).unwrap()).unwrap()
}

fn turn(w: &World, lane: &str, word: &str, title: &str) -> (i32, String, String) {
    run(w, &["turn", w.q.root.join(lane).to_str().unwrap(), word, title])
}

/// The tools' queue with one item in each state, all on origin
fn states(w: &World) {
    put(&w.q, "queued", "tools", "now", "Now one.", json!({}), false);
    put(&w.q, "later", "tools", "lat", "Later one.", json!({"valuable": "an idea"}), false);
    put(&w.q, "parked", "tools", "par", "Parked one.", json!({"parked": {"at": "2026-11-08 10:00", "why": "a question"}}), true);
}

fn noted(w: &World, kind: &str) -> Vec<(String, String)> {
    state(w, "groom.json")[kind].as_array().unwrap().iter().map(|n| (n["title"].as_str().unwrap().to_string(), n["to"].as_str().unwrap_or("").to_string())).collect()
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

#[test]
fn turn_moves_past_a_started_item() {
    let w = ready("groom-turn");
    fs::write(w.q.tools.join("state/queue-turns.json"), r#"{"queue": 3}"#).unwrap();
    for (id, title, size) in [("s-one", "S one.", "S"), ("s-two", "S two.", "S"), ("m-one", "M one.", "M"), ("m-two", "M two.", "M")] {
        fresh(&w, "app", id, title, size);
    }
    put(&w.q, "queued", "app", "old-l", "Old L.", json!({"size": "L", "kind": "feature", "queued": ago(73)}), false);
    put(&w.q, "queued", "app", "pin", "Pin.", json!({"size": "M", "kind": "feature", "queued": ago(1), "pinned": true}), false);
    for title in ["Pin", "Old L", "Not there"] {
        assert_eq!(turn(&w, "app", "queue", title).0, 0, "{title}");
        assert_eq!(state(&w, "queue-turns.json")["queue"], json!(3), "{title}");
    }
    turn(&w, "app", "queue", "M one."); // the first of the turns: M, then one on
    assert_eq!(state(&w, "queue-turns.json")["queue"], json!(4));
    turn(&w, "app", "queue", "S one"); // M one, then S one: two on, round the six
    assert_eq!(state(&w, "queue-turns.json")["queue"], json!(0));
}

#[test]
fn turn_keeps_a_key_per_folder() {
    let w = ready("groom-turn-keys");
    fresh(&w, "tools", "a", "S one.", "S");
    fresh(&w, "tools", "b", "M one.", "M");
    let first = turn(&w, "tools", "queue", "M one"); // the folder says whose turn, not the word
    assert_eq!((first.0, first.2.as_str()), (0, "queue turns: no state/queue-turns.json, starting at the first S\n"));
    assert_eq!(state(&w, "queue-turns.json")["tools"], json!(2)); // S one's slot, then M one's own
    fresh(&w, "tests", "c", "S one.", "S");
    assert_eq!(turn(&w, "tests", "bugs", "S one").2, ""); // said once
    let turns = state(&w, "queue-turns.json");
    assert_eq!((&turns["testfix"], &turns["tools"], turns.get("tests")), (&json!(1), &json!(2), None));
    fs::write(w.q.tools.join("state/queue-turns.json"), r#"{"queue": 3}"#).unwrap();
    fs::write(w.q.tools.join("state/.lane-ids"), "x\n").unwrap();
    fresh(&w, "app", "d", "S one.", "S");
    turn(&w, "app", "queue", "S one"); // read under the old name, written under the id
    let turns = state(&w, "queue-turns.json");
    assert_eq!((&turns["app"], turns.get("queue")), (&json!(4), None));
}

#[test]
fn drop_notes_where_a_queued_item_went() {
    let w = ready("groom-drop");
    put(&w.q, "queued", "tools", "shipped-one", "Shipped one.", json!({}), false);
    put(&w.q, "queued", "tools", "plain-one", "Plain one.", json!({}), false);
    put(&w.q, "queued", "tools", "good-one", "Good one.", json!({"valuable": "a good idea"}), true);
    assert_eq!(run(&w, &["begin", "queues"]).0, 0);
    assert_eq!(run(&w, &["drop", "tools", "Shipped", "in abc1234"]), (0, "dropped from tools: Shipped one.\n".to_string(), String::new()));
    assert_eq!(last(&w), "dropped: Shipped one."); // on origin
    assert_eq!(state(&w, "groom.json")["dropped"], json!([{"list": "tools", "title": "Shipped one", "why": "in abc1234", "to": "left"}]));
    assert!(log(&w.q).contains("(in abc1234) by the groom"), "{}", log(&w.q));
    assert_eq!(run(&w, &["drop", "tools", "Plain", "board polish"]).0, 0);
    assert_eq!(run(&w, &["drop", "tools", "Good", "not now"]).0, 0);
    assert_eq!(noted(&w, "dropped"), vec![pair("Shipped one", "left"), pair("Plain one", "deleted"), pair("Good one", "later")]);
    assert_eq!((files(&w.q, "tools"), files(&w.q, "later/tools")), (vec![], vec!["good-one.json".to_string()]));
    let gone = run(&w, &["drop", "tools", "Shipped", "again"]); // nothing to drop
    assert_eq!((gone.0, gone.2.as_str()), (1, "groom drop: no item of tools starts with 'Shipped'\n"));
    put(&w.q, "queued", "tools", "kept-one", "Kept one.", json!({}), false); // git never saw it: kept
    let kept = run(&w, &["drop", "tools", "Kept", "board polish"]);
    assert_eq!((kept.0, kept.2.as_str()), (1, "groom drop: tools/kept-one.json: not in git yet, kept\n"));
    assert!(log(&w.q).contains("not queued: queue move: tools/kept-one.json: not in git yet, kept"), "{}", log(&w.q));
    run(&w, &["begin", "queues"]); // the tools' notes stay
    assert_eq!(noted(&w, "dropped").len(), 3);
    run(&w, &["begin", "tools"]);
    assert_eq!(state(&w, "groom.json")["dropped"], json!([]));
}

#[test]
fn drop_deletes_a_later_or_parked_item() {
    let w = ready("groom-drop-later");
    states(&w);
    assert_eq!(run(&w, &["drop", "tools", "Later", "in abc1234"]).0, 0);
    assert_eq!(run(&w, &["drop", "tools", "Parked", "folded into Now one"]).0, 0);
    assert!(files(&w.q, "later/tools").is_empty() && files(&w.q, "parked/tools").is_empty());
    assert_eq!(files(&w.q, "tools"), vec!["now.json"]);
    assert_eq!(last(&w), "dropped: Parked one.");
    assert_eq!(noted(&w, "dropped"), vec![pair("Later one", "deleted"), pair("Parked one", "deleted")]);
    assert!(log(&w.q).contains("later → gone (in abc1234; restore from "), "{}", log(&w.q)); // the proof, not "removed"
    put(&w.q, "queued", "app", "old-feature", "Old feature.", json!({}), false);
    put(&w.q, "queued", "bugs", "old-bug", "Old bug.", json!({}), true);
    for (list, lane, title) in [("queue", "app", "Old feature."), ("bugs", "bugs", "Old bug.")] {
        assert_eq!(run(&w, &["drop", list, &title[..7], "in abc1234"]).1, format!("dropped from {list}: {title}\n")); // the list's own folder
        assert!(files(&w.q, lane).is_empty(), "{list}");
        assert_eq!(state(&w, "groom.json")["dropped"].as_array().unwrap().last().unwrap()["list"], json!(list));
    }
}

#[test]
fn move_goes_to_queued_or_later() {
    let w = ready("groom-move");
    states(&w);
    run(&w, &["begin", "all"]);
    assert_eq!(run(&w, &["move", "tools", "Later", "queued", "its need is done"]), (0, "moved in tools: Later one.: later → queued\n".to_string(), String::new()));
    assert_eq!(run(&w, &["move", "tools", "Parked", "queued", "the hold ended"]).0, 0);
    assert_eq!(run(&w, &["move", "tools", "Now", "later", "a decision says no"]).0, 0);
    assert_eq!(files(&w.q, "tools"), vec!["lat.json", "par.json"]);
    assert_eq!(json_of(&w.q, "later/tools/now.json")["valuable"], json!("a decision says no"));
    assert_eq!(last(&w), "groom: Now one: queued → later");
    assert_eq!(noted(&w, "changed"), vec![pair("Later one", "queued"), pair("Parked one", "queued"), pair("Now one", "later")]);
    assert_eq!(state(&w, "groom.json")["changed"][1]["why"], json!("the hold ended"));
    assert_eq!(run(&w, &["move", "tools", "Nothing", "queued", "x"]).0, 1); // no such item: said, nothing noted
    let there = run(&w, &["move", "tools", "Later", "queued", "x"]);
    assert_eq!((there.0, there.2.as_str()), (1, "groom move: Later one. is queued already\n"));
    let wrong = run(&w, &["move", "tools", "Later", "parked", "x"]);
    assert_eq!((wrong.0, wrong.2.as_str()), (1, "groom move: to queued or later, not 'parked'\n"));
    assert_eq!(files(&w.q, "tools"), vec!["lat.json", "par.json"]);
    assert_eq!((last(&w), noted(&w, "changed").len()), ("groom: Now one: queued → later".to_string(), 3));
}

#[test]
fn words_rewrites_the_text_and_keeps_the_title() {
    let w = ready("groom-words");
    states(&w);
    let file = w.tmp.join("new.txt");
    fs::write(&file, "The path is dev/board-window now.\n").unwrap();
    assert_eq!(run(&w, &["words", "tools", "Later", file.to_str().unwrap()]), (0, "reworded in tools: Later one.\n".to_string(), String::new()));
    let json = json_of(&w.q, "later/tools/lat.json");
    assert_eq!((&json["title"], &json["valuable"]), (&json!("Later one."), &json!("an idea")));
    assert_eq!(fs::read_to_string(w.q.root.join("items/lat.md")).unwrap().trim(), "The path is dev/board-window now.");
    assert_eq!(last(&w), "groom: words of Later one");
    assert_eq!(state(&w, "groom.json")["changed"], json!([{"list": "tools", "title": "Later one", "why": "words rewritten", "to": "reworded"}]));
    let missing = run(&w, &["words", "tools", "Later", w.tmp.join("missing.txt").to_str().unwrap()]);
    assert!(missing.0 == 1 && missing.2.starts_with("groom words: "), "{missing:?}");
    assert_eq!(noted(&w, "changed").len(), 1);
}

#[test]
fn summary_counts_each_kind() {
    let w = ready("groom-summary");
    assert_eq!(run(&w, &["summary", "tools"]).1, "0 to later · 0 deleted\n"); // no record yet
    let record = json!({"at": "2026-11-10T10:00:00",
        "dropped": [{"list": "bugs", "title": "P", "why": "folded into M", "to": "deleted"}, {"list": "bugs", "title": "D", "why": "dup", "to": "deleted"},
            {"list": "bugs", "title": "B", "why": "dup"}, {"list": "tools", "title": "L", "why": "valuable", "to": "later"},
            {"list": "queue", "title": "G", "why": "in abc1234", "to": "left"}],
        "changed": [{"list": "tools", "title": "Now one", "why": "y", "to": "later"}, {"list": "tools", "title": "Later one", "why": "x", "to": "queued"},
            {"list": "tools", "title": "Parked one", "why": "words rewritten", "to": "reworded"}]});
    fs::write(w.q.tools.join("state/groom.json"), record.to_string()).unwrap();
    assert_eq!(run(&w, &["summary", "all"]).1, "2 to later: L (tools: valuable); Now one (tools: y) · 1 to queued: Later one (tools: x) · 2 deleted: D (bugs: dup); G (queue: in abc1234) · \
1 folded: P (bugs: folded into M) · 1 cut: B (bugs: dup) · 1 reworded: Parked one (tools: words rewritten)\n");
    assert_eq!(run(&w, &["summary", "queues"]).1, "0 to later · 2 deleted: D (bugs: dup); G (queue: in abc1234) · 1 folded: P (bugs: folded into M) · 1 cut: B (bugs: dup)\n"); // a scope sees only its lists
}

#[test]
fn a_whole_title_in_later_beats_a_title_start_in_the_queue() {
    let w = ready("groom-whole-title");
    put(&w.q, "queued", "tools", "long", "Groom digest line wider.", json!({}), false);
    put(&w.q, "later", "tools", "short", "Groom digest.", json!({"valuable": "an idea"}), true);
    assert_eq!(run(&w, &["drop", "tools", "Groom digest", "shipped in abc1234"]).0, 0);
    assert!(files(&w.q, "later/tools").is_empty()); // the exact one, not the queued start match
    assert_eq!(files(&w.q, "tools"), vec!["long.json"]);
}

#[test]
fn a_wrong_call_exits_2() {
    let w = ready("groom-wrong");
    for args in [vec!["begin"], vec!["begin", "nope"], vec!["drop", "testfix", "x", "y"], vec!["turn", "/tmp/x", "nope", "x"], vec!["summary"]] {
        let (code, out, err) = run(&w, &args);
        assert!(code == 2 && out.is_empty() && err.starts_with("usage: run-queue.sh groom turn "), "{args:?}: {code} {err}");
    }
    assert!(!w.q.tools.join("state/groom.json").exists());
}
