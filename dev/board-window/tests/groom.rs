use crate::queueworld;
use prw_dev::cmds::groom;
use queueworld::*;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;

fn run(w: &World, args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    let told = groom::run_on(&w.q, &args);
    (told.code, told.out, told.err)
}

fn ago(hours: i64) -> String {
    jiff::Zoned::now()
        .saturating_sub(jiff::SignedDuration::from_hours(hours))
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

fn fresh(w: &World, lane: &str, id: &str, title: &str, size: &str) {
    put(
        &w.q,
        "queued",
        lane,
        id,
        title,
        json!({"size": size, "kind": "feature", "queued": ago(1)}),
        false,
    );
}

fn state(w: &World, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(w.q.tools.join("state").join(name)).unwrap()).unwrap()
}

fn turn(w: &World, lane: &str, word: &str, title: &str) -> (i32, String, String) {
    run(
        w,
        &[
            "turn",
            w.q.pairs.root.join(lane).to_str().unwrap(),
            word,
            title,
        ],
    )
}

fn states(w: &World) {
    put(&w.q, "queued", "tools", "now", "Now one.", json!({}), false);
    put(
        &w.q,
        "later",
        "tools",
        "lat",
        "Later one.",
        json!({"valuable": "an idea"}),
        false,
    );
    put(
        &w.q,
        "parked",
        "tools",
        "par",
        "Parked one.",
        json!({"parked": {"at": "2026-11-08 10:00", "why": "a question"}}),
        true,
    );
}

fn noted(w: &World, kind: &str) -> Vec<(String, String)> {
    state(w, "groom.json")[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["title"].as_str().unwrap().to_string(),
                n["to"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

#[test]
fn turn_moves_past_a_started_item() {
    let w = ready("groom-turn");
    fs::write(w.q.tools.join("state/queue-turns.json"), r#"{"app": 3}"#).unwrap();
    for (id, title, size) in [
        ("s-one", "S one.", "S"),
        ("s-two", "S two.", "S"),
        ("m-one", "M one.", "M"),
        ("m-two", "M two.", "M"),
    ] {
        fresh(&w, "app", id, title, size);
    }
    put(
        &w.q,
        "queued",
        "app",
        "old-l",
        "Old L.",
        json!({"size": "L", "kind": "feature", "queued": ago(73)}),
        false,
    );
    for title in ["Old L", "Not there"] {
        assert_eq!(turn(&w, "app", "queue", title).0, 0, "{title}");
        assert_eq!(state(&w, "queue-turns.json")["app"], json!(3), "{title}");
    }
    turn(&w, "app", "queue", "M one.");
    assert_eq!(state(&w, "queue-turns.json")["app"], json!(4));
    turn(&w, "app", "queue", "S one");
    assert_eq!(state(&w, "queue-turns.json")["app"], json!(0));
}

#[test]
fn turn_keeps_a_key_per_folder() {
    let w = ready("groom-turn-keys");
    fresh(&w, "tools", "a", "S one.", "S");
    fresh(&w, "tools", "b", "M one.", "M");
    let first = turn(&w, "tools", "queue", "M one");
    assert_eq!(
        (first.0, first.2.as_str()),
        (
            0,
            "queue turns: no state/queue-turns.json, starting at the first S\n"
        )
    );
    assert_eq!(state(&w, "queue-turns.json")["tools"], json!(2));
    fresh(&w, "tests", "c", "S one.", "S");
    assert_eq!(turn(&w, "tests", "bugs", "S one").2, "");
    let turns = state(&w, "queue-turns.json");
    assert_eq!(
        (&turns["tests"], &turns["tools"], turns.get("testfix")),
        (&json!(1), &json!(2), None)
    );
}

#[test]
fn drop_notes_where_a_queued_item_went() {
    let w = ready("groom-drop");
    put(
        &w.q,
        "queued",
        "tools",
        "shipped-one",
        "Shipped one.",
        json!({}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "plain-one",
        "Plain one.",
        json!({}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "good-one",
        "Good one.",
        json!({"valuable": "a good idea"}),
        true,
    );
    assert_eq!(run(&w, &["begin", "queues"]).0, 0);
    assert_eq!(
        run(&w, &["drop", "tools", "Shipped", "in abc1234"]),
        (
            0,
            "dropped from tools: Shipped one.\n".to_string(),
            String::new()
        )
    );
    assert_eq!(last(&w), "dropped: Shipped one.");
    assert_eq!(
        state(&w, "groom.json")["dropped"],
        json!([{"list": "tools", "title": "Shipped one", "why": "in abc1234", "to": "left"}])
    );
    assert!(
        log(&w.q).contains("(in abc1234) by the groom"),
        "{}",
        log(&w.q)
    );
    assert_eq!(
        run(&w, &["drop", "tools", "Plain", "folded into Good one"]).0,
        0
    );
    assert_eq!(
        run(&w, &["drop", "tools", "Good", "merged into Shipped one"]).0,
        0
    );
    assert_eq!(
        noted(&w, "dropped"),
        vec![
            pair("Shipped one", "left"),
            pair("Plain one", "left"),
            pair("Good one", "left")
        ]
    );
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    let gone = run(&w, &["drop", "tools", "Shipped", "in abc1234"]);
    assert_eq!(
        (gone.0, gone.2.as_str()),
        (1, "groom drop: no item of tools starts with 'Shipped'\n")
    );
    run(&w, &["begin", "queues"]);
    assert_eq!(noted(&w, "dropped").len(), 3);
    run(&w, &["begin", "tools"]);
    assert_eq!(state(&w, "groom.json")["dropped"], json!([]));
}

#[test]
fn drop_refuses_a_cut() {
    let w = ready("groom-drop-cut");
    states(&w);
    let cut = run(&w, &["drop", "tools", "Now", "board polish"]);
    assert_eq!(
        (cut.0, cut.2.as_str()),
        (1, "groom drop: a cut, use groom cut\n")
    );
    assert_eq!(files(&w.q, "tools"), vec!["now.json"]);
    assert_eq!(run(&w, &["drop", "tools", "Now", "folded into X"]).0, 0);
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(
        run(&w, &["drop", "tools", "Later", "split into A and B"]).0,
        0
    );
    assert_eq!(files(&w.q, "later/tools"), Vec::<String>::new());
}

#[test]
fn drop_deletes_a_later_or_parked_item() {
    let w = ready("groom-drop-later");
    states(&w);
    assert_eq!(run(&w, &["drop", "tools", "Later", "in abc1234"]).0, 0);
    assert_eq!(
        run(&w, &["drop", "tools", "Parked", "folded into Now one"]).0,
        0
    );
    assert!(files(&w.q, "later/tools").is_empty() && files(&w.q, "parked/tools").is_empty());
    assert_eq!(files(&w.q, "tools"), vec!["now.json"]);
    assert_eq!(last(&w), "dropped: Parked one.");
    assert_eq!(
        noted(&w, "dropped"),
        vec![pair("Later one", "deleted"), pair("Parked one", "deleted")]
    );
    assert!(
        log(&w.q).contains("later → gone (in abc1234; restore from "),
        "{}",
        log(&w.q)
    );
    put(
        &w.q,
        "queued",
        "app",
        "old-feature",
        "Old feature.",
        json!({}),
        false,
    );
    put(
        &w.q,
        "queued",
        "bugs",
        "old-bug",
        "Old bug.",
        json!({}),
        true,
    );
    for (list, lane, title) in [
        ("queue", "app", "Old feature."),
        ("bugs", "bugs", "Old bug."),
    ] {
        assert_eq!(
            run(&w, &["drop", list, &title[..7], "in abc1234"]).1,
            format!("dropped from {list}: {title}\n")
        );
        assert!(files(&w.q, lane).is_empty(), "{list}");
        assert_eq!(
            state(&w, "groom.json")["dropped"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["list"],
            json!(list)
        );
    }
}

#[test]
fn move_goes_to_queued_or_later() {
    let w = ready("groom-move");
    states(&w);
    run(&w, &["begin", "all"]);
    assert_eq!(
        run(
            &w,
            &["move", "tools", "Later", "queued", "its need is done"]
        ),
        (
            0,
            "moved in tools: Later one.: later → queued\n".to_string(),
            String::new()
        )
    );
    assert_eq!(
        run(&w, &["move", "tools", "Parked", "queued", "the hold ended"]).0,
        0
    );
    assert_eq!(
        run(&w, &["move", "tools", "Now", "later", "a decision says no"]).0,
        0
    );
    assert_eq!(files(&w.q, "tools"), vec!["lat.json", "par.json"]);
    assert_eq!(
        json_of(&w.q, "later/tools/now.json")["valuable"],
        json!("a decision says no")
    );
    assert_eq!(last(&w), "groom: Now one: queued → later");
    assert_eq!(
        noted(&w, "changed"),
        vec![
            pair("Later one", "queued"),
            pair("Parked one", "queued"),
            pair("Now one", "later")
        ]
    );
    assert_eq!(
        state(&w, "groom.json")["changed"][1]["why"],
        json!("the hold ended")
    );
    assert_eq!(run(&w, &["move", "tools", "Nothing", "queued", "x"]).0, 1);
    let there = run(&w, &["move", "tools", "Later", "queued", "x"]);
    assert_eq!(
        (there.0, there.2.as_str()),
        (1, "groom move: Later one. is queued already\n")
    );
    let wrong = run(&w, &["move", "tools", "Later", "nowhere", "x"]);
    assert_eq!(wrong.0, 1);
    assert_eq!(files(&w.q, "tools"), vec!["lat.json", "par.json"]);
    assert_eq!(
        (last(&w), noted(&w, "changed").len()),
        ("groom: Now one: queued → later".to_string(), 3)
    );
}

#[test]
fn move_skips_a_held_item_until_the_build_ends() {
    let w = ready("groom-move-held");
    states(&w);
    run(&w, &["begin", "all"]);
    let log_path = w.q.tools.join("state/queue.log");
    fs::write(&log_path, "2026-12-09 10:00 [tools] start: Now one.\n").unwrap();
    let skipped = run(&w, &["move", "tools", "Now", "later", "maintainer later"]);
    assert_eq!(skipped.0, 1);
    assert_eq!(files(&w.q, "tools"), vec!["now.json"]);
    assert_eq!(files(&w.q, "later/tools"), vec!["lat.json"]);
    assert!(log(&w.q).contains("Now one."), "{}", log(&w.q));
    let mut text = fs::read_to_string(&log_path).unwrap();
    writeln!(text, "2026-12-09 10:20 [tools] pushed abc1234").unwrap();
    fs::write(&log_path, text).unwrap();
    let moved = run(&w, &["move", "tools", "Now", "later", "maintainer later"]);
    assert_eq!(moved.0, 0, "{}", moved.2);
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(files(&w.q, "later/tools"), vec!["lat.json", "now.json"]);
}

#[test]
fn move_reaches_every_place_with_its_why() {
    let w = ready("groom-move-all");
    states(&w);
    assert_eq!(
        run(&w, &["move", "tools", "Now", "parked", "waits on mockup"]).0,
        0
    );
    assert_eq!(
        json_of(&w.q, "parked/tools/now.json")["parked"]["why"],
        json!("waits on mockup")
    );
    assert!(
        log(&w.q).contains("tools: Now one.: queued → parked (waits on mockup) by the groom"),
        "{}",
        log(&w.q)
    );

    let bad = run(&w, &["move", "tools", "Parked", "done", "no sha here"]);
    assert_eq!(bad.0, 1);
    assert_eq!(
        run(
            &w,
            &[
                "move",
                "tools",
                "Parked",
                "done",
                &format!("{LANDED} shipped on main")
            ]
        )
        .0,
        0
    );
    assert_eq!(
        json_of(&w.q, "done/tools/par.json")["done"]["sha"],
        json!(LANDED)
    );
    assert!(
        log(&w.q).contains(&format!(
            "tools: Parked one.: parked → done (done {LANDED}) by the groom"
        )),
        "{}",
        log(&w.q)
    );

    let note = format!(
        "built and shipped as {LANDED} by the doctor; the commit's title differs from the item's"
    );
    assert_eq!(run(&w, &["move", "tools", "Later", "done", &note]).0, 0);
    assert_eq!(
        json_of(&w.q, "done/tools/lat.json")["done"]["sha"],
        json!(LANDED)
    );
    assert_eq!(
        state(&w, "groom.json")["changed"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["why"],
        json!(note)
    );
    assert!(
        log(&w.q).contains(&format!(
            "tools: Later one.: later → done (done {LANDED}) by the groom"
        )),
        "{}",
        log(&w.q)
    );

    put(
        &w.q,
        "queued",
        "tools",
        "pin-me",
        "Pin me.",
        json!({}),
        true,
    );
    let pinned = run(
        &w,
        &["move", "tools", "Pin me", "pinned", "unblocks the lane"],
    );
    assert!(
        pinned.0 == 1 && pinned.2.contains("or a list"),
        "pinned is no target any more: {pinned:?}"
    );
    assert!(json_of(&w.q, "tools/pin-me.json").get("pinned").is_none());

    assert_eq!(
        run(&w, &["move", "tools", "Pin me", "bugs", "a bug by kind"]).0,
        0
    );
    assert_eq!(json_of(&w.q, "bugs/pin-me.json")["lane"], json!("bugs"));
    assert!(
        log(&w.q).contains("tools: Pin me.: moved to the bugs lane (a bug by kind) by the groom"),
        "{}",
        log(&w.q)
    );
}

#[test]
fn move_to_another_lane_keeps_fields_and_refuses_own_or_taken() {
    let w = ready("groom-move-lane");
    put(
        &w.q,
        "queued",
        "refactor",
        "one",
        "One.",
        json!({"kind": "behaviour", "confirmed": ["yes"], "needs": ["other"], "queued": "2026-11-08 18:36"}),
        true,
    );
    run(&w, &["begin", "all"]);
    assert_eq!(
        run(&w, &["move", "refactor", "One", "refactor", "same"]).0,
        1
    );
    assert_eq!(files(&w.q, "refactor"), vec!["one.json"]);
    put(&w.q, "queued", "app", "one", "One again.", json!({}), true);
    let taken = run(&w, &["move", "refactor", "One", "queue", "taken"]);
    assert_eq!(taken.0, 1);
    assert!(taken.2.contains("already there"), "{}", taken.2);
    assert_eq!(files(&w.q, "refactor"), vec!["one.json"]);
    assert_eq!(run(&w, &["move", "refactor", "One", "bugs", "a bug"]).0, 0);
    let got = json_of(&w.q, "bugs/one.json");
    assert_eq!(got["lane"], "bugs");
    assert_eq!(got["queued"], "2026-11-08 18:36");
    assert_eq!(got["needs"], json!(["other"]));
    assert_eq!(got["confirmed"], json!(["yes"]));
    assert_eq!(files(&w.q, "refactor"), Vec::<String>::new());
}

fn write_four(w: &World, name: &str, text: &str) -> String {
    let path = w.tmp.join(name);
    fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

const FOUR: &str = "Why: start date passed\nReplaced by: nothing\nProof: Valuable line\nLost if deleted: the trial plan\n";

#[test]
fn cut_parks_the_item_and_writes_the_topic() {
    let w = ready("groom-cut");
    states(&w);
    let file = write_four(&w, "four.txt", FOUR);
    for (start, id, was) in [
        ("Now", "now", "Was: queued"),
        ("Later", "lat", "Was: later"),
        ("Parked", "par", "Was: parked, \"a question\""),
    ] {
        let sha = git(&w.q.pairs.root, &["rev-parse", "--short", "HEAD"]);
        assert_eq!(run(&w, &["cut", "tools", start, &file]).0, 0, "{start}");
        let parked = json_of(&w.q, &format!("parked/tools/{id}.json"));
        assert_eq!(
            parked["parked"]["why"],
            json!(format!(
                "waits for the maintainer, delete or keep? Topic delete-{id}"
            ))
        );
        let topic = fs::read_to_string(w.q.tools.join(format!("topics/delete-{id}.md"))).unwrap();
        for want in [
            "State: asking (the groom would delete it; it waits parked for your pick). Opened: ",
            &format!("Item: tools {id}, S, bug."),
            was,
            "Why: start date passed",
            "Replaced by: nothing",
            "Proof: Valuable line",
            "Lost if deleted: the trial plan",
            &format!("Restore after a delete: {sha}."),
            "Delete, Keep or Later",
            "Parked",
            &format!("prw-dev run groom settle {id} delete"),
        ] {
            assert!(topic.contains(want), "{id}: missing {want} in:\n{topic}");
        }
        assert!(
            !topic.to_lowercase().contains("dev chat"),
            "{id}: topic still names dev chat:\n{topic}"
        );
    }
}

#[test]
fn a_cut_whose_topic_cannot_be_written_leaves_the_item_queued() {
    let w = ready("groom-cut-no-topic");
    states(&w);
    let file = write_four(&w, "four.txt", FOUR);
    let root = &w.q.pairs.root;
    let before = git(root, &["rev-parse", "HEAD"]);
    fs::write(w.q.tools.join("topics"), "").unwrap();
    let res = run(&w, &["cut", "tools", "Now", &file]);
    assert!(res.0 == 1 && res.2.contains("groom cut:"), "{res:?}");
    assert!(root.join("tools/now.json").exists());
    assert!(!root.join("parked/tools/now.json").exists());
    assert_eq!(git(root, &["rev-parse", "HEAD"]), before);
}

#[test]
fn a_cut_run_again_after_a_failed_topic_says_the_item_was_queued() {
    let w = ready("groom-cut-again");
    states(&w);
    let file = write_four(&w, "four.txt", FOUR);
    fs::write(w.q.tools.join("topics"), "").unwrap();
    assert_eq!(run(&w, &["cut", "tools", "Now", &file]).0, 1);
    fs::remove_file(w.q.tools.join("topics")).unwrap();
    assert_eq!(run(&w, &["cut", "tools", "Now", &file]).0, 0);
    let topic = fs::read_to_string(w.q.tools.join("topics/delete-now.md")).unwrap();
    let was = topic.lines().find(|l| l.starts_with("Was: "));
    assert_eq!(was, Some("Was: queued"));
}

#[test]
fn a_cut_whose_park_fails_leaves_no_topic() {
    let w = ready("groom-cut-no-park");
    states(&w);
    put(
        &w.q,
        "parked",
        "tools",
        "now",
        "Another one.",
        json!({"parked": {"at": "2026-11-08 10:00", "why": "a question"}}),
        true,
    );
    let file = write_four(&w, "four.txt", FOUR);
    let res = run(&w, &["cut", "tools", "Now", &file]);
    assert!(res.0 == 1 && res.2.contains("already there"), "{res:?}");
    assert_eq!(files(&w.q, "tools"), vec!["now.json"]);
    assert!(!w.q.tools.join("topics/delete-now.md").exists());
}

#[test]
fn cut_refuses_a_file_missing_a_line() {
    let w = ready("groom-cut-missing");
    states(&w);
    for key in ["Why:", "Replaced by:", "Proof:", "Lost if deleted:"] {
        let body: String =
            FOUR.lines()
                .filter(|l| !l.starts_with(key))
                .fold(String::new(), |mut out, l| {
                    let _ = writeln!(out, "{l}");
                    out
                });
        let file = write_four(&w, "bad.txt", &body);
        let res = run(&w, &["cut", "tools", "Now", &file]);
        assert!(res.0 == 1 && res.2.contains(key), "{key}: {res:?}");
    }
}

#[test]
fn settle_does_each_pick() {
    let w = ready("groom-settle");
    states(&w);
    let file = write_four(&w, "four.txt", FOUR);
    for start in ["Now", "Parked", "Later"] {
        assert_eq!(run(&w, &["cut", "tools", start, &file]).0, 0);
    }
    assert_eq!(run(&w, &["settle", "now", "delete"]).0, 0);
    assert!(
        !w.q.pairs.root.join("parked/tools/now.json").exists()
            && !w.q.pairs.root.join("tools/now.json").exists()
    );
    assert!(
        log(&w.q).lines().any(
            |l| l.contains("deleted on the maintainer's pick, topic delete-now")
                && l.ends_with("by hand")
        ),
        "{}",
        log(&w.q)
    );
    assert!(!w.q.tools.join("topics/delete-now.md").exists());

    assert_eq!(run(&w, &["settle", "par", "keep"]).0, 0);
    let par = json_of(&w.q, "parked/tools/par.json");
    assert_eq!(par["parked"]["why"], json!("a question"));
    assert!(
        par["confirmed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c.as_str().unwrap().ends_with(": start date passed")),
        "{par}"
    );
    assert!(!w.q.tools.join("topics/delete-par.md").exists());

    assert_eq!(run(&w, &["settle", "lat", "later"]).0, 1);
    assert_eq!(run(&w, &["settle", "lat", "later", "save for Q1"]).0, 0);
    assert_eq!(
        json_of(&w.q, "later/tools/lat.json")["valuable"],
        json!("save for Q1")
    );
    assert!(!w.q.tools.join("topics/delete-lat.md").exists());
    assert_eq!(run(&w, &["settle", "lat", "delete"]).0, 1);
}

#[test]
fn a_kept_item_is_not_cut_again_for_that_why() {
    let w = ready("groom-kept-cut");
    states(&w);
    let file = write_four(&w, "four.txt", FOUR);
    assert_eq!(run(&w, &["cut", "tools", "Now", &file]).0, 0);
    assert!(run(&w, &["cut", "tools", "Now", &file])
        .2
        .contains("exists already"));
    assert_eq!(run(&w, &["settle", "now", "keep"]).0, 0);
    let same = write_four(
        &w,
        "same.txt",
        &FOUR.replace("start date passed", "  START DATE PASSED "),
    );
    let refused = run(&w, &["cut", "tools", "Now", &same]);
    assert!(
        refused.0 == 1 && refused.2.contains("was kept for that why already"),
        "{refused:?}"
    );
    let other = write_four(
        &w,
        "other.txt",
        &FOUR.replace("start date passed", "another reason"),
    );
    assert_eq!(run(&w, &["cut", "tools", "Now", &other]).0, 0);
}

#[test]
fn words_rewrites_the_text_and_keeps_the_title() {
    let w = ready("groom-words");
    states(&w);
    let file = w.tmp.join("new.txt");
    fs::write(&file, "The path is dev/board-window now.\n").unwrap();
    assert_eq!(
        run(&w, &["words", "tools", "Later", file.to_str().unwrap()]),
        (
            0,
            "reworded in tools: Later one.\n".to_string(),
            String::new()
        )
    );
    let json = json_of(&w.q, "later/tools/lat.json");
    assert_eq!(
        (&json["title"], &json["valuable"]),
        (&json!("Later one."), &json!("an idea"))
    );
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/lat.md"))
            .unwrap()
            .trim(),
        "The path is dev/board-window now."
    );
    assert_eq!(last(&w), "groom: words of Later one");
    assert_eq!(
        state(&w, "groom.json")["changed"],
        json!([{"list": "tools", "title": "Later one", "why": "words rewritten", "to": "reworded"}])
    );
    let missing = run(
        &w,
        &[
            "words",
            "tools",
            "Later",
            w.tmp.join("missing.txt").to_str().unwrap(),
        ],
    );
    assert!(
        missing.0 == 1 && missing.2.starts_with("groom words: "),
        "{missing:?}"
    );
    assert_eq!(noted(&w, "changed").len(), 1);
}

#[test]
fn summary_counts_each_kind() {
    let w = ready("groom-summary");
    assert_eq!(run(&w, &["summary", "tools"]).1, "0 to later · 0 deleted\n");
    let record = json!({"at": "2026-11-10T10:00:00",
        "dropped": [{"list": "bugs", "title": "P", "why": "folded into M", "to": "deleted"}, {"list": "bugs", "title": "D", "why": "dup", "to": "deleted"},
            {"list": "bugs", "title": "B", "why": "dup"}, {"list": "tools", "title": "L", "why": "valuable", "to": "later"},
            {"list": "queue", "title": "G", "why": "in abc1234", "to": "left"}],
        "changed": [{"list": "tools", "title": "Now one", "why": "y", "to": "later"}, {"list": "tools", "title": "Later one", "why": "x", "to": "queued"},
            {"list": "tools", "title": "Hold", "why": "w", "to": "parked"}, {"list": "tools", "title": "Shipped", "why": "abc1234", "to": "done"},
            {"list": "tools", "title": "Moved", "why": "bug", "to": "bugs"},
            {"list": "tools", "title": "Parked one", "why": "words rewritten", "to": "reworded"}, {"list": "tools", "title": "Cut one", "why": "gone", "to": "topic"}]});
    fs::write(w.q.tools.join("state/groom.json"), record.to_string()).unwrap();
    assert_eq!(run(&w, &["summary", "all"]).1, "2 to later: L (tools: valuable); Now one (tools: y) · 1 to queued: Later one (tools: x) · \
1 parked: Hold (tools: w) · 1 done: Shipped (tools: abc1234) · 1 to another lane: Moved (tools: bug) · \
2 deleted: D (bugs: dup); G (queue: in abc1234) · 1 folded: P (bugs: folded into M) · 1 cut: B (bugs: dup) · \
1 reworded: Parked one (tools: words rewritten) · 1 to a delete topic: Cut one (tools: gone)\n");
    assert_eq!(run(&w, &["summary", "queues"]).1, "0 to later · 2 deleted: D (bugs: dup); G (queue: in abc1234) · 1 folded: P (bugs: folded into M) · 1 cut: B (bugs: dup)\n");
}

#[test]
fn a_whole_title_in_later_beats_a_title_start_in_the_queue() {
    let w = ready("groom-whole-title");
    put(
        &w.q,
        "queued",
        "tools",
        "long",
        "Groom digest line wider.",
        json!({}),
        false,
    );
    put(
        &w.q,
        "later",
        "tools",
        "short",
        "Groom digest.",
        json!({"valuable": "an idea"}),
        true,
    );
    assert_eq!(
        run(&w, &["drop", "tools", "Groom digest", "shipped in abc1234"]).0,
        0
    );
    assert_eq!(files(&w.q, "later/tools"), Vec::<String>::new());
    assert_eq!(files(&w.q, "tools"), vec!["long.json"]);
}

#[test]
fn a_wrong_call_exits_2() {
    let w = ready("groom-wrong");
    for args in [
        vec!["begin"],
        vec!["begin", "nope"],
        vec!["drop", "testfix", "x", "y"],
        vec!["turn", "/tmp/x", "nope", "x"],
        vec!["summary"],
    ] {
        let (code, out, err) = run(&w, &args);
        assert!(
            code == 2 && out.is_empty() && err.starts_with("usage: prw-dev run groom turn "),
            "{args:?}: {code} {err}"
        );
    }
    assert!(!w.q.tools.join("state/groom.json").exists());
}

#[test]
fn moving_a_cut_item_out_of_parked_removes_its_delete_topic() {
    let w = ready("groom-cut-leave-parked");
    states(&w);
    put(&w.q, "queued", "tools", "extra", "Extra.", json!({}), true);
    let file = write_four(&w, "four.txt", FOUR);
    for start in ["Now", "Parked", "Later", "Extra"] {
        assert_eq!(run(&w, &["cut", "tools", start, &file]).0, 0);
    }

    let sha = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .current_dir(&w.q.branch.repo)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let sha = sha.trim();
    let moved = run(&w, &["move", "tools", "Now", "done", &format!("in {sha}")]);
    assert_eq!(moved.0, 0, "{moved:?}");
    assert!(!w.q.tools.join("topics/delete-now.md").exists());

    w.q.unpark("tools", "par", "back in queue").unwrap();
    assert!(!w.q.tools.join("topics/delete-par.md").exists());

    w.q.later("tools", "lat", "save for later").unwrap();
    assert!(!w.q.tools.join("topics/delete-lat.md").exists());

    w.q.remove("tools", "extra", "no longer needed").unwrap();
    assert!(!w.q.tools.join("topics/delete-extra.md").exists());
}
