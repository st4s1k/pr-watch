use crate::queueworld;
use prw_dev::cmds::files::with_lock;
use prw_dev::cmds::{groom, queuedir};
use prw_dev::loops::handholds::HandHolds;
use prw_dev::queue::joined::Joined;
use prw_dev::queue::pairs::Pairs;
use prw_dev::queue::text::{from_text, text_of};
use prw_dev::queue::Queue;
use prw_dev::reader::items::check;
use queueworld::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

fn call(q: &Queue, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    queuedir::run_on(q, &args).map_err(|e| e.to_string())
}

fn add(q: &Queue, id: &str, title: &str) {
    put(q, "queued", "tools", id, title, json!({}), true);
}

fn at_done(w: &World, rel: &str) -> String {
    let sha = git(
        &w.origin,
        &["log", "-1", "--format=%H", "--grep=^done: ", "queue"],
    );
    git(&w.origin, &["show", &format!("{sha}:{rel}")])
}

#[test]
fn to_json_writes_what_node_wrote() {
    let text = r#"{
  "id": "x",
  "title": "X.",
  "size": "M",
  "kind": "feature",
  "lane": "tools",
  "queued": "2026-11-08 10:00",
  "retry": "no commit",
  "confirmed": [
    "yes"
  ],
  "waits": [
    "a wait"
  ],
  "needs": [
    "a",
    "b#2"
  ],
  "group": "g",
  "steps": [
    {
      "id": "s1",
      "title": "One",
      "done": "abc1234"
    }
  ],
  "valuable": "worth it",
  "parked": {
    "at": "2026-11-08 11:00",
    "why": "a question"
  },
  "cut": {
    "at": "2026-11-08 12:00",
    "why": "old"
  },
  "done": {
    "sha": "abc1234",
    "version": "v1.2.3"
  },
  "priority": "high",
  "priority_by": "maintainer"
}
"#;
    let item = check(text, "tools/x.json", "tools").unwrap();
    assert_eq!(Pairs::to_json(&item), text);
    let bare = check(
        r#"{"id":"y","title":"Y.","size":"S","kind":"bug","lane":"tools","needs":[]}"#,
        "tools/y.json",
        "tools",
    )
    .unwrap();
    assert!(
        !Pairs::to_json(&bare).contains("needs"),
        "an empty list is left out"
    );
    let old = check(
        r#"{"id":"y","title":"Y.","size":"S","kind":"bug","lane":"tools","content":["items/y.md"],"steps":[{"id":"s1","title":"One","content":["items/y-2.md"]}],"pinned":true}"#,
        "tools/y.json",
        "tools",
    )
    .unwrap();
    let written = Pairs::to_json(&old);
    assert!(
        !written.contains("pinned") && !written.contains("content"),
        "an old pin or content is read and not written back: {written}"
    );
}

#[test]
fn ensure_makes_and_pushes_an_empty_branch() {
    let w = world("ensure-makes");
    let before = git(&w.clone, &["rev-parse", "main"]);
    assert_eq!(
        call(&w.q, &["ensure"]),
        Ok("ensure: queue branch ready".to_string())
    );
    assert_eq!(
        git(&w.q.pairs.root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "queue"
    );
    assert_eq!(
        git(&w.origin, &["rev-parse", "--verify", "queue"]),
        git(&w.clone, &["rev-parse", "queue"])
    );
    assert_eq!(on_origin(&w), Vec::<String>::new());
    assert_eq!(git(&w.clone, &["rev-parse", "main"]), before);
    assert_eq!(git(&w.origin, &["rev-parse", "main"]), before);
    assert!(!git(&w.clone, &["status", "--porcelain", "dev"]).contains("queue"));
    assert_eq!(
        call(&w.q, &["ensure"]),
        Ok("ensure: queue branch ready".to_string())
    );
}

#[test]
fn ensure_takes_origins_branch() {
    let w = ready("ensure-takes");
    add(&w.q, "first", "First one.");
    let other = second(&w);
    assert_eq!(
        call(&other, &["ensure"]),
        Ok("ensure: queue branch ready".to_string())
    );
    assert_eq!(files(&other, "tools"), vec!["first.json"]);
}

#[test]
fn done_moves_the_pair_in_one_commit() {
    let w = ready("done-moves");
    add(&w.q, "one", "One thing.");
    assert_eq!(
        call(&w.q, &["done", "tools", "One thing.", LANDED]),
        Ok(format!("done: One thing. ({LANDED})"))
    );
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    let done: Value = serde_json::from_str(&at_done(&w, "done/tools/one.json")).unwrap();
    assert_eq!(done["done"], json!({"sha": LANDED}));
    assert_eq!(at_done(&w, "items/one.md"), "Words of One thing.");
    assert_eq!(
        git(&w.origin, &["log", "-2", "--format=%s", "queue"]),
        format!("shipped: One thing.\ndone: One thing. ({LANDED})")
    );
    assert!(on_origin(&w).is_empty(), "its files left the branch");
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["done", "tools", "Two things.", "v1.2.3"]).is_ok());
    let done: Value = serde_json::from_str(&at_done(&w, "done/tools/two.json")).unwrap();
    assert_eq!(done["done"], json!({"version": "v1.2.3"}));
}

#[test]
fn an_item_shipped_twice_names_both_shas() {
    let w = ready("shipped-twice");
    for sha in [LANDED, LANDED_FULL] {
        add(&w.q, "docs-sweep", "Docs sweep.");
        assert_eq!(
            call(&w.q, &["done", "tools", "docs-sweep", sha]),
            Ok(format!("done: Docs sweep. ({sha})"))
        );
    }
    let mut shas = w.q.shipped_shas("tools", "Docs sweep.");
    shas.sort();
    assert_eq!(shas, [LANDED, LANDED_FULL]);
}

#[test]
fn done_with_no_sha_is_refused() {
    let w = ready("done-no-sha");
    add(&w.q, "one", "One thing.");
    let before = git(&w.origin, &["rev-parse", "queue"]);
    let why = call(&w.q, &["done", "tools", "One thing.", "none"]).unwrap_err();
    assert_eq!(why.lines().count(), 1, "{why}");
    assert!(why.contains("\"none\""), "{why}");
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert!(!w.q.pairs.root.join("done").exists());
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
}

fn waiting_world(name: &str) -> World {
    let w = ready(name);
    put(&w.q, "queued", "tools", "a", "A.", json!({}), false);
    put(
        &w.q,
        "queued",
        "tools",
        "b",
        "B.",
        json!({"needs": ["a", "a#2"]}),
        false,
    );
    put(
        &w.q,
        "parked",
        "tools",
        "c",
        "C.",
        json!({"needs": ["a"], "parked": {"at": "2026-11-08 11:00", "why": "waits"}}),
        false,
    );
    put(
        &w.q,
        "later",
        "tools",
        "d",
        "D.",
        json!({"needs": ["a"], "valuable": "later"}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "e",
        "E.",
        json!({"needs": ["a", "x"]}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "f",
        "F.",
        json!({"needs": ["typo"]}),
        false,
    );
    assert!(w.q.branch.save("added by hand"));
    w
}

fn needs(q: &Queue, rel: &str) -> Vec<String> {
    json_of(q, rel)["needs"]
        .as_array()
        .map(|a| a.iter().map(|n| n.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

#[test]
fn shipped_frees_the_waiting_items() {
    let w = waiting_world("shipped-frees");
    assert!(call(&w.q, &["done", "tools", "a", LANDED]).is_ok());
    assert_eq!(needs(&w.q, "tools/b.json"), Vec::<String>::new());
    assert_eq!(needs(&w.q, "tools/e.json"), vec!["x"]);
    assert_eq!(needs(&w.q, "tools/f.json"), vec!["typo"]);
    assert!(
        w.q.pairs.root.join("tools/c.json").exists(),
        "the parked item is queued"
    );
    assert!(!w.q.pairs.root.join("parked/tools/c.json").exists());
    assert!(
        w.q.pairs.root.join("tools/d.json").exists(),
        "the later item is queued"
    );
    assert_eq!(needs(&w.q, "tools/c.json"), Vec::<String>::new());
    assert!(log(&w.q).contains("waits for A. done"));
    assert!(!w.q.pairs.root.join("done/tools/a.json").exists());
    assert!(!w.q.pairs.root.join("items/a.md").exists());
    assert_eq!(
        git(&w.q.pairs.root, &["log", "-1", "--format=%s"]),
        "shipped: A. · 2 back in the queue"
    );
    let kept: Value = serde_json::from_str(&at_done(&w, "done/tools/a.json")).unwrap();
    assert_eq!(kept["done"], json!({"sha": LANDED}));
    assert!(kept.get("priority").is_none());
}

#[test]
fn shipped_keeps_a_maintainer_later_item_in_later() {
    let w = ready("shipped-keeps-later");
    put(&w.q, "queued", "tools", "a", "A.", json!({}), false);
    put(
        &w.q,
        "queued",
        "tools",
        "b",
        "B.",
        json!({"needs": ["a"]}),
        false,
    );
    w.q.later("tools", "b", "app name and split later").unwrap();
    assert!(w.q.branch.save("added by hand"));
    assert!(call(&w.q, &["done", "tools", "a", LANDED]).is_ok());
    assert!(w.q.pairs.root.join("later/tools/b.json").exists());
    assert!(!w.q.pairs.root.join("tools/b.json").exists());
    assert_eq!(needs(&w.q, "later/tools/b.json"), Vec::<String>::new());
}

#[test]
fn shipped_queues_a_needs_only_later_item() {
    let w = ready("shipped-queues-later");
    put(&w.q, "queued", "tools", "a", "A.", json!({}), false);
    put(
        &w.q,
        "later",
        "tools",
        "b",
        "B.",
        json!({"needs": ["a"], "valuable": "waits for A"}),
        false,
    );
    assert!(w.q.branch.save("added by hand"));
    assert!(call(&w.q, &["done", "tools", "a", LANDED]).is_ok());
    assert!(w.q.pairs.root.join("tools/b.json").exists());
    assert!(!w.q.pairs.root.join("later/tools/b.json").exists());
    assert_eq!(needs(&w.q, "tools/b.json"), Vec::<String>::new());
}

#[test]
fn a_done_file_keeps_its_priority() {
    let w = waiting_world("priority-done");
    put(
        &w.q,
        "queued",
        "tools",
        "a",
        "A.",
        json!({"priority": "high", "priority_by": "groom"}),
        true,
    );
    assert!(call(&w.q, &["done", "tools", "a", LANDED]).is_ok());
    let kept: Value = serde_json::from_str(&at_done(&w, "done/tools/a.json")).unwrap();
    assert_eq!(
        (&kept["priority"], &kept["priority_by"]),
        (&json!("high"), &json!("groom"))
    );
}

#[test]
fn a_listed_text_file_stays() {
    let w = waiting_world("listed-stays");
    put(&w.q, "queued", "app", "a", "A in app.", json!({}), false);
    assert!(w.q.branch.save("added by hand"));
    assert!(call(&w.q, &["done", "tools", "a", LANDED]).is_ok());
    assert!(w.q.pairs.root.join("items/a.md").exists());
}

#[test]
fn park_and_unpark() {
    let w = ready("park-unpark");
    put(
        &w.q,
        "queued",
        "tools",
        "one",
        "One thing.",
        json!({"queued": "2026-10-23 08:00"}),
        true,
    );
    assert!(call(&w.q, &["park", "tools", "One thing.", "a question"]).is_ok());
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    let parked = json_of(&w.q, "parked/tools/one.json");
    assert_eq!(parked["parked"]["why"], "a question");
    assert_eq!(parked["parked"]["at"].as_str().unwrap().len(), 16);
    assert_eq!(last(&w), "parked: One thing.");
    assert!(call(&w.q, &["unpark", "tools", "One thing."]).is_ok());
    let back = json_of(&w.q, "tools/one.json");
    assert!(back.get("parked").is_none());
    assert_eq!(back["title"], "One thing.");
    assert!(
        back["queued"].as_str().unwrap() > "2026-10-23 08:00",
        "the age starts again"
    );
    assert!(log(&w.q).contains("tools: One thing.: parked → queued (unparked) by hand"));
    assert_eq!(on_origin(&w), vec!["items/one.md", "tools/one.json"]);
    assert_eq!(last(&w), "unparked: One thing.");
    assert!(call(&w.q, &["unpark", "tools", "Not there"]).is_err());
}

#[test]
fn retry_keeps_the_maintainers_priority() {
    let w = ready("retry-kept");
    let own = json!({"priority": "low", "priority_by": "maintainer"});
    put(&w.q, "queued", "tools", "one", "One thing.", own, true);
    assert!(call(&w.q, &["retry", "tools", "One thing.", "no commit"]).is_ok());
    let item = json_of(&w.q, "tools/one.json");
    assert_eq!(
        (item["priority"].clone(), item["priority_by"].clone()),
        (json!("low"), json!("maintainer"))
    );
    assert!(!log(&w.q).contains("priority high"), "{}", log(&w.q));
}

#[test]
fn retry_makes_the_item_high() {
    let w = ready("retry-high");
    add(&w.q, "one", "One thing.");
    assert!(call(&w.q, &["retry", "tools", "One thing.", "no commit"]).is_ok());
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    let item = json_of(&w.q, "tools/one.json");
    assert_eq!(
        (item.get("pinned"), item["retry"].clone()),
        (None, json!("no commit"))
    );
    assert_eq!(last(&w), "retry alone: One thing.");
    assert_eq!(item["priority"], json!("high"));
    assert!(
        log(&w.q).contains("priority high: One thing."),
        "{}",
        log(&w.q)
    );
    assert!(
        call(&w.q, &["retry", "tools", "One thing.", "again"]).is_ok(),
        "a second retry sets nothing twice"
    );
    assert_eq!(
        log(&w.q).matches("priority high: One thing.").count(),
        1,
        "{}",
        log(&w.q)
    );
    assert!(
        call(&w.q, &["pin", "tools", "One thing.", "gone"]).is_err(),
        "queuedir pin is gone"
    );
    assert!(call(&w.q, &["park", "tools", "One thing.", "again"]).is_ok());
    assert!(call(&w.q, &["unpark", "tools", "One thing."]).is_ok());
    assert!(json_of(&w.q, "tools/one.json").get("retry").is_none());
}

#[test]
fn later_and_queue_it() {
    let w = ready("later-queue-it");
    put(
        &w.q,
        "queued",
        "tools",
        "one",
        "One thing.",
        json!({"queued": "2026-10-23 08:00"}),
        true,
    );
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["later", "tools", "One thing.", "a good idea"]).is_ok());
    assert_eq!(files(&w.q, "tools"), vec!["two.json"]);
    assert_eq!(
        json_of(&w.q, "later/tools/one.json")["valuable"],
        "a good idea"
    );
    assert_eq!(last(&w), "later: One thing.");
    assert!(log(&w.q).contains("tools: One thing.: queued → later (a good idea) by hand"));
    assert!(call(&w.q, &["park", "tools", "Two things.", "a question"]).is_ok());
    assert!(call(&w.q, &["later", "tools", "Two things.", "a thought"]).is_ok());
    assert_eq!(files(&w.q, "parked/tools"), Vec::<String>::new());
    assert!(json_of(&w.q, "later/tools/two.json")
        .get("parked")
        .is_none());
    assert!(log(&w.q).contains("tools: Two things.: parked → later (a thought) by hand"));
    assert!(call(&w.q, &["queue-it", "tools", "One thing."]).is_ok());
    assert_eq!(files(&w.q, "later/tools"), vec!["two.json"]);
    let back = json_of(&w.q, "tools/one.json");
    assert!(
        back["queued"].as_str().unwrap() > "2026-10-23 08:00",
        "a new queued time"
    );
    assert_eq!(back["valuable"], "a good idea");
    assert_eq!(last(&w), "queued again: One thing.");
    assert!(log(&w.q).contains("tools: One thing.: later → queued (queued again) by hand"));
    assert!(call(&w.q, &["later", "tools", "Not there", "x"]).is_err());
    assert!(call(&w.q, &["queue-it", "tools", "Not there"]).is_err());
}

#[test]
fn drop_deletes_or_goes_to_later_or_leaves() {
    let w = ready("drop-three");
    add(&w.q, "one", "One thing.");
    assert!(call(&w.q, &["drop", "tools", "One thing.", "board polish"]).is_ok());
    assert_eq!(on_origin(&w), Vec::<String>::new());
    let said = log(&w.q);
    let sha = said
        .split("restore from ")
        .nth(1)
        .unwrap()
        .split(')')
        .next()
        .unwrap();
    assert!(
        git(&w.q.pairs.root, &["show", &format!("{sha}:tools/one.json")])
            .contains("\"id\": \"one\"")
    );
    assert_eq!(last(&w), "cut: One thing.");
    put(
        &w.q,
        "queued",
        "tools",
        "good",
        "Good idea.",
        json!({"valuable": "worth a look"}),
        true,
    );
    assert!(call(&w.q, &["drop", "tools", "Good idea.", "not now"]).is_ok());
    assert_eq!(
        on_origin(&w),
        vec!["items/good.md", "later/tools/good.json"]
    );
    assert!(json_of(&w.q, "later/tools/good.json").get("cut").is_none());
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["drop", "tools", "Two things.", "folded into \"X\""]).is_ok());
    assert_eq!(
        on_origin(&w),
        vec!["items/good.md", "later/tools/good.json"]
    );
    let line = log(&w.q)
        .lines()
        .filter(|l| l.contains("Two things."))
        .map(String::from)
        .collect::<Vec<_>>();
    assert_eq!(line.len(), 1);
    assert!(
        line[0].ends_with(
            "queue folder: tools: Two things.: queued → gone (folded into \"X\") by hand"
        ),
        "{}",
        line[0]
    );
}

#[test]
fn drop_not_in_git_is_refused() {
    let w = ready("drop-not-in-git");
    put(
        &w.q,
        "queued",
        "tools",
        "one",
        "One thing.",
        json!({}),
        false,
    );
    let why = call(&w.q, &["drop", "tools", "One thing.", "board polish"]).unwrap_err();
    assert!(
        why.contains("tools/one.json: not in git yet, kept"),
        "{why}"
    );
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert!(w.q.pairs.root.join("items/one.md").exists());
    assert!(log(&w.q).contains("   not queued: queue move: tools/one.json: not in git yet, kept"));
}

#[test]
fn drop_changed_since_commit_is_refused() {
    let w = ready("drop-changed");
    put(
        &w.q,
        "queued",
        "tools",
        "one",
        "One thing.",
        json!({"valuable": "worth a look"}),
        true,
    );
    fs::write(w.q.pairs.root.join("items/one.md"), "Edited by hand.\n").unwrap();
    let why = call(&w.q, &["remove", "tools", "One thing.", "parked"]).unwrap_err();
    assert!(
        why.contains("tools/one.json: changed since the last commit, kept"),
        "{why}"
    );
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert!(w.q.branch.save("edited"));
    assert!(call(&w.q, &["later", "tools", "One thing.", "idea"]).is_ok());
    assert!(call(&w.q, &["queue-it", "tools", "One thing."]).is_ok());
    assert!(call(&w.q, &["drop", "tools", "One thing.", "not now"]).is_ok());
    assert_eq!(files(&w.q, "later/tools"), vec!["one.json"]);
}

#[test]
fn remove_finds_queued_later_and_parked() {
    let w = ready("remove-finds");
    for (id, title) in [
        ("one", "One thing."),
        ("two", "Two things."),
        ("three", "Three things."),
    ] {
        add(&w.q, id, title);
    }
    assert!(call(&w.q, &["later", "tools", "Two things.", "idea"]).is_ok());
    assert!(call(&w.q, &["park", "tools", "Three things.", "a question"]).is_ok());
    for title in ["One thing.", "Two things.", "Three things."] {
        assert!(
            call(&w.q, &["remove", "tools", title, "parked"]).is_ok(),
            "{title}"
        );
    }
    assert_eq!(on_origin(&w), Vec::<String>::new());
    assert_eq!(
        log(&w.q).lines().filter(|l| l.contains("→ gone")).count(),
        3
    );
    assert_eq!(last(&w), "parked: Three things.");
}

#[test]
fn a_whole_name_beats_a_start() {
    let w = ready("whole-name");
    add(&w.q, "long", "Board polish two.");
    add(&w.q, "short", "Board polish.");
    assert!(call(&w.q, &["park", "tools", "Board polish.", "a question"]).is_ok());
    assert!(call(&w.q, &["later", "tools", "Board polish.", "idea"]).is_ok());
    assert_eq!(files(&w.q, "tools"), vec!["long.json"]);
    assert_eq!(files(&w.q, "later/tools"), vec!["short.json"]);
    assert!(call(
        &w.q,
        &["remove", "tools", "Board polish.", "shipped in abc1234"]
    )
    .is_ok());
    assert_eq!(files(&w.q, "later/tools"), Vec::<String>::new());
    assert_eq!(files(&w.q, "tools"), vec!["long.json"]);
}

fn refactor_item(w: &World) {
    put(
        &w.q,
        "queued",
        "refactor",
        "one",
        "One.",
        json!({"kind": "behaviour", "confirmed": ["yes"], "needs": ["other"], "queued": "2026-11-08 18:36"}),
        true,
    );
}

#[test]
fn move_keeps_the_fields() {
    let w = ready("move-keeps");
    refactor_item(&w);
    assert!(call(&w.q, &["move", "refactor", "one", "app"]).is_ok());
    assert_eq!(on_origin(&w), vec!["app/one.json", "items/one.md"]);
    let got = json_of(&w.q, "app/one.json");
    assert_eq!(got["lane"], "app");
    assert_eq!(got["queued"], "2026-11-08 18:36");
    assert_eq!(got["needs"], json!(["other"]));
    assert_eq!(got["confirmed"], json!(["yes"]));
    assert_eq!(last(&w), "moved: One. (refactor to app)");
    assert!(log(&w.q).contains("refactor: One.: moved to the app lane by hand"));
}

#[test]
fn move_refuses_its_own_lane_and_a_taken_one() {
    let w = ready("move-refuses");
    refactor_item(&w);
    assert!(call(&w.q, &["move", "refactor", "one", "refactor"]).is_err());
    put(&w.q, "queued", "app", "one", "One again.", json!({}), true);
    let why = call(&w.q, &["move", "refactor", "one", "app"]).unwrap_err();
    assert!(why.contains("already there"), "{why}");
    assert_eq!(files(&w.q, "refactor"), vec!["one.json"]);
    assert!(call(&w.q, &["move", "app", "one", "nonsense"]).is_err());
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs a user that is not root")]
fn a_failed_move_rolls_back() {
    use std::os::unix::fs::PermissionsExt;
    let w = ready("failed-move");
    add(&w.q, "one", "One thing.");
    assert!(call(&w.q, &["park", "tools", "One thing.", "a question"]).is_ok());
    let parked = w.q.pairs.root.join("parked/tools");
    fs::set_permissions(&parked, fs::Permissions::from_mode(0o555)).unwrap();
    let why = call(&w.q, &["later", "tools", "One thing.", "idea"]);
    fs::set_permissions(&parked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(why.is_err());
    assert!(parked.join("one.json").exists());
    assert!(!w.q.pairs.root.join("later/tools/one.json").exists());
    assert_eq!(
        log(&w.q)
            .lines()
            .filter(|l| l.contains("not queued: queue move:"))
            .count(),
        1,
        "{}",
        log(&w.q)
    );
}

#[test]
fn an_old_item_file_is_refused() {
    let w = ready("old-item");
    fs::create_dir_all(w.q.pairs.root.join("tools")).unwrap();
    fs::write(
        w.q.pairs.root.join("tools/old.item"),
        "**Old one.** *(S · bug)* Words.\n",
    )
    .unwrap();
    for how in [
        ["done", "tools", "Old one.", LANDED],
        ["park", "tools", "Old one.", "why"],
        ["drop", "tools", "Old one.", "why"],
    ] {
        assert_eq!(
            call(&w.q, &how),
            Err("tools/old: not a pair yet (waits for the conversion)".to_string()),
            "{}",
            how[0]
        );
    }
    assert_eq!(files(&w.q, "tools"), vec!["old.item"]);
}

#[test]
fn two_clones_both_land_by_a_rebase() {
    let w = ready("two-clones");
    add(&w.q, "x", "X thing.");
    add(&w.q, "y", "Y thing.");
    let other = second(&w);
    assert!(other.branch.ensure());
    let before = git(&w.origin, &["rev-parse", "main"]);
    assert!(call(&w.q, &["park", "tools", "X thing.", "why"]).is_ok());
    assert!(call(&other, &["park", "tools", "Y thing.", "why"]).is_ok());
    assert_eq!(
        on_origin(&w),
        vec![
            "items/x.md",
            "items/y.md",
            "parked/tools/x.json",
            "parked/tools/y.json"
        ]
    );
    assert_eq!(git(&w.origin, &["rev-parse", "main"]), before);
}

#[test]
fn a_push_that_cannot_go_is_said_three_times() {
    let w = ready("push-fails");
    let nowhere = w.tmp.join("nowhere.git");
    git(
        &w.clone,
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    put(
        &w.q,
        "queued",
        "tools",
        "lonely",
        "Lonely.",
        json!({}),
        false,
    );
    assert!(!w.q.branch.save("added: lonely"));
    assert_eq!(log(&w.q).matches("queue folder: pull failed").count(), 3);
    assert_eq!(
        git(&w.q.pairs.root, &["log", "-1", "--format=%s"]),
        "added: lonely"
    );
}

#[test]
fn no_worktree_no_git_in_the_clone() {
    let w = world("no-worktree");
    fs::create_dir_all(w.q.pairs.root.join("tools")).unwrap();
    fs::write(w.clone.join("dirty.txt"), "not for the queue").unwrap();
    git(&w.clone, &["add", "dirty.txt"]);
    let before = git(&w.clone, &["rev-parse", "main"]);
    assert!(!w.q.branch.save("x"));
    assert_eq!(git(&w.clone, &["rev-parse", "main"]), before);
}

#[test]
fn a_hung_git_ends_and_the_lock_is_free() {
    let mut w = ready("hung-git");
    let bin = w.q.tools.join("fakebin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("git"), "#!/bin/bash\ncase \" $* \" in *\" push \"*) exec sleep 30;; esac\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(
        bin.join("git"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    w.q.branch.bin = bin.join("git");
    w.q.branch.timeout = Duration::from_millis(500);
    let began = Instant::now();
    let ran = w.q.branch.git(&["push", "origin", "queue"]);
    assert!(!ran.ok());
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(with_lock(&w.q.tools.join("state/queue-folder.lock.d"), || ()).is_ok());
    assert_eq!(
        log(&w.q)
            .lines()
            .filter(|l| l.contains("queue git timed out: push origin queue"))
            .count(),
        1
    );
}

#[test]
fn an_unknown_item_lets_the_lock_go() {
    let w = ready("unknown-item");
    add(&w.q, "same", "Same.");
    let why = call(&w.q, &["done", "tools", "Not there", LANDED]).unwrap_err();
    assert!(why.contains("no tools item 'Not there'"), "{why}");
    assert!(!w.q.tools.join("state/queue-folder.lock.d").exists());
}

#[test]
fn the_plan_file_goes_when_parked_or_done() {
    let w = ready("plan-goes");
    for (id, title) in [
        ("one", "One thing."),
        ("two", "Two things."),
        ("three", "Three things."),
    ] {
        add(&w.q, id, title);
    }
    let plans = w.q.tools.join("state/plans");
    fs::create_dir_all(&plans).unwrap();
    for name in [
        "tools-one-thing",
        "tools-two-things",
        "tools-three-things",
        "tools-no-such-item",
    ] {
        fs::write(plans.join(format!("{name}.md")), "plan").unwrap();
    }
    assert!(call(&w.q, &["done", "tools", "One thing.", LANDED]).is_ok());
    assert!(call(&w.q, &["park", "tools", "Two things.", "why"]).is_ok());
    let mut left: Vec<String> = fs::read_dir(&plans)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, vec!["tools-no-such-item.md", "tools-three-things.md"]);
}

#[test]
fn a_move_onto_a_record_or_with_a_broken_why_is_refused() {
    let w = ready("move-refused");
    add(&w.q, "one", "One thing.");
    let before = git(&w.origin, &["rev-parse", "queue"]);
    assert!(call(&w.q, &["park", "tools", "One thing.", "two\nlines"]).is_err());
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
    put(
        &w.q,
        "done",
        "tools",
        "one",
        "One thing.",
        json!({"done": {"sha": LANDED}}),
        true,
    );
    let why = call(&w.q, &["done", "tools", "One thing.", LANDED_FULL]).unwrap_err();
    assert!(why.contains("already there"), "{why}");
    assert_eq!(
        json_of(&w.q, "done/tools/one.json")["done"],
        json!({"sha": LANDED})
    );
}

#[test]
fn a_why_that_says_replaced_is_told_as_node_told_it() {
    for why in [
        "not fixed",
        "never shipped",
        "cut: not shipped, not fixed",
        "board polish, not delivery",
        "dropped",
        "moot: no release check",
        "duplicate of \"Other\"",
    ] {
        assert!(!Queue::is_replaced(why), "{why}");
    }
    for why in [
        "fixed in abc1234",
        "unparked by you",
        "passes on main abcdef0: done, no session",
        "shipped in abc1234",
        "fixed by 45a7ff42f",
        "built as fold-indent",
        "in abc1234",
        "folded into \"X\"",
        "merged into \"Y\"",
    ] {
        assert!(Queue::is_replaced(why), "{why}");
    }
}

fn whys(section: &str) -> Vec<String> {
    let note = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/cut-items-2026-10-24.md"
    ))
    .unwrap();
    let mut now = "";
    let mut out = vec![];
    for line in note.lines() {
        if let Some(head) = line.strip_prefix("### ") {
            now = head;
        } else if now.starts_with(section)
            && line
                .strip_prefix("  ")
                .is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
        {
            out.push(line.trim().to_string());
        }
    }
    out
}

#[test]
fn the_2026_10_24_list_sorts_as_counted() {
    let (cut, replaced) = (whys("Cut"), whys("Replaced"));
    assert_eq!((cut.len(), replaced.len()), (54, 74));
    assert_eq!(
        cut.iter()
            .filter(|w| Queue::is_replaced(w))
            .collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
    assert_eq!(
        replaced
            .iter()
            .filter(|w| !Queue::is_replaced(w))
            .collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
}

#[test]
fn a_title_with_backticks_is_found_by_the_subject_without_them() {
    let w = ready("exact-subject");
    add(
        &w.q,
        "four",
        "Four dead tests go: the 122 s wait and `door_entry`.",
    );
    assert_eq!(
        w.q.exact("tools", "Four dead tests go: the 122 s wait and door_entry"),
        ["four"]
    );
    assert_eq!(
        w.q.exact("tools", "Four dead tests go"),
        Vec::<String>::new()
    );
}

fn text_file(w: &World, name: &str, text: &str) -> String {
    let path = w.tmp.join(name);
    fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn say_in_log(q: &Queue, line: &str) {
    let log = q.tools.join("state/queue.log");
    fs::write(
        &log,
        format!("{}{line}\n", fs::read_to_string(&log).unwrap()),
    )
    .unwrap();
}

fn fold_of_three(w: &World) {
    put(
        &w.q,
        "queued",
        "tools",
        "fold",
        "Fold title.",
        json!({"kind": "behaviour", "size": "M", "group": "g"}),
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/fold.md"),
        "First words.\nBuilt in 3 parts: (1) First; (2) Second; (3) Third.\n\nPart 2\n\nSecond words.\n\nPart 3\n\nThird words.\n",
    )
    .unwrap();
    assert!(call(&w.q, &["sync"]).is_ok());
}

fn md(q: &Queue, name: &str) -> String {
    fs::read_to_string(q.pairs.root.join("items").join(name)).unwrap()
}

#[test]
fn sync_commits_good_files_and_leaves_a_refused_one_out() {
    let w = ready("sync-hand");
    put(
        &w.q,
        "queued",
        "tools",
        "good",
        "Good one.",
        json!({}),
        false,
    );
    fs::write(w.q.pairs.root.join("tools/bad.json"), "{not json").unwrap();
    assert!(call(&w.q, &["sync"]).is_ok());
    assert_eq!(on_origin(&w), vec!["items/good.md", "tools/good.json"]);
    assert!(last(&w).starts_with("queue: added by hand: "));
    assert!(
        log(&w.q).contains("not queued: queue check: tools/bad.json"),
        "{}",
        log(&w.q)
    );
    assert!(
        w.q.pairs.root.join("tools/bad.json").exists(),
        "the refused file is left as it is"
    );
    fs::write(
        w.q.pairs.root.join("tools/old.item"),
        "**Old.** *(S · bug)*\n",
    )
    .unwrap();
    assert!(call(&w.q, &["sync"]).is_ok());
    assert!(
        log(&w.q).contains("tools/old.item: an old .item file is no item; add it with queue-add")
    );
    assert!(!on_origin(&w).contains(&"tools/old.item".to_string()));
}

#[test]
fn sync_takes_the_lane_from_the_folder_only_when_alone() {
    let w = ready("sync-lane");
    put(&w.q, "queued", "tools", "alone", "Alone.", json!({}), false);
    put(&w.q, "queued", "tools", "two", "Two.", json!({}), false);
    let wrong = |id: &str, extra: Value| {
        let mut json = json_of(&w.q, &format!("tools/{id}.json"));
        json["lane"] = json!("bugs");
        for (k, v) in extra.as_object().unwrap() {
            json[k] = v.clone();
        }
        fs::write(
            w.q.pairs.root.join(format!("tools/{id}.json")),
            serde_json::to_string_pretty(&json).unwrap(),
        )
        .unwrap();
    };
    wrong("alone", json!({}));
    wrong("two", json!({"kind": "two words"}));
    assert!(call(&w.q, &["sync"]).is_ok());
    assert_eq!(on_origin(&w), vec!["items/alone.md", "tools/alone.json"]);
    assert_eq!(json_of(&w.q, "tools/alone.json")["lane"], "tools");
    assert_eq!(
        json_of(&w.q, "tools/two.json")["lane"],
        "bugs",
        "a second wrong field: the file stays as it was"
    );
}

#[test]
fn sync_removes_a_stray_md_but_never_a_refused_items() {
    let w = ready("sync-strays");
    fs::create_dir_all(w.q.pairs.root.join("items")).unwrap();
    fs::write(w.q.pairs.root.join("items/stray.md"), "No item.\n").unwrap();
    add(&w.q, "keep", "Keep.");
    assert!(on_origin(&w).contains(&"items/stray.md".to_string()));
    assert!(call(&w.q, &["sync"]).is_ok());
    assert!(!on_origin(&w).contains(&"items/stray.md".to_string()));
    assert_eq!(last(&w), "queue: 1 items/ file(s) no item names removed");
    let mut keep = json_of(&w.q, "tools/keep.json");
    keep["size"] = json!("Q");
    fs::write(w.q.pairs.root.join("tools/keep.json"), keep.to_string()).unwrap();
    assert!(w.q.branch.save("a refused item"));
    assert!(call(&w.q, &["sync"]).is_ok());
    assert!(
        w.q.pairs.root.join("items/keep.md").exists()
            && on_origin(&w).contains(&"items/keep.md".to_string())
    );
    let many = ready("sync-many");
    for n in 0..6 {
        fs::create_dir_all(many.q.pairs.root.join("items")).unwrap();
        fs::write(many.q.pairs.root.join(format!("items/s{n}.md")), "x\n").unwrap();
    }
    assert!(many.q.branch.save("six"));
    assert!(call(&many.q, &["sync"]).is_ok());
    assert_eq!(on_origin(&many).len(), 6);
    let odd = ready("sync-odd");
    fs::create_dir_all(odd.q.pairs.root.join("items")).unwrap();
    fs::write(odd.q.pairs.root.join("items/stray.md"), "x\n").unwrap();
    fs::create_dir_all(odd.q.pairs.root.join("parked/nolane")).unwrap();
    assert!(odd.q.branch.save("one"));
    assert!(call(&odd.q, &["sync"]).is_ok());
    assert!(odd.q.pairs.root.join("items/stray.md").exists());
}

#[test]
fn sync_keeps_legacy_content_files_of_valid_items() {
    let w = ready("sync-legacy-content");
    fs::create_dir_all(w.q.pairs.root.join("tools")).unwrap();
    fs::create_dir_all(w.q.pairs.root.join("items")).unwrap();
    fs::write(
        w.q.pairs.root.join("tools/drift.json"),
        serde_json::to_string_pretty(&json!({
            "id": "drift",
            "title": "Drifted.",
            "size": "S",
            "kind": "bug",
            "lane": "tools",
            "content": ["items/old-drift.md"],
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(w.q.pairs.root.join("items/old-drift.md"), "Drifted body.\n").unwrap();
    fs::write(
        w.q.pairs.root.join("tools/two.json"),
        serde_json::to_string_pretty(&json!({
            "id": "two",
            "title": "Two files.",
            "size": "M",
            "kind": "feature",
            "lane": "tools",
            "content": ["items/two.md", "items/two-2.md"],
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(w.q.pairs.root.join("items/two.md"), "First part.\n").unwrap();
    fs::write(w.q.pairs.root.join("items/two-2.md"), "Second part.\n").unwrap();
    fs::write(w.q.pairs.root.join("items/stray.md"), "Real stray.\n").unwrap();
    assert!(w.q.branch.save("seed legacy"));

    assert!(call(&w.q, &["sync"]).is_ok());
    let origin = on_origin(&w);
    assert!(!origin.contains(&"items/stray.md".to_string()));
    for kept in ["items/old-drift.md", "items/two.md", "items/two-2.md"] {
        assert!(w.q.pairs.root.join(kept).exists(), "missing {kept}");
        assert!(origin.contains(&kept.to_string()), "not on origin {kept}");
    }
    let drift_item = w.q.pairs.read("tools/drift.json").unwrap();
    let two_item = w.q.pairs.read("tools/two.json").unwrap();
    assert_eq!(w.q.pairs.md(&drift_item), "Drifted body.\n");
    let two_md = w.q.pairs.md(&two_item);
    assert!(
        two_md.contains("First part.")
            && two_md.contains("Part 2")
            && two_md.contains("Second part."),
        "{two_md}"
    );
    let log_text = log(&w.q);
    for name in ["old-drift.md", "two.md", "two-2.md"] {
        assert!(!log_text.contains(name), "{log_text}");
    }

    assert!(call(&w.q, &["park", "tools", "Drifted.", "waits"]).is_ok());
    let parked = json_of(&w.q, "parked/tools/drift.json");
    assert_eq!(parked["content"], json!(["items/old-drift.md"]));
    assert!(call(&w.q, &["sync"]).is_ok());
    assert!(w.q.pairs.root.join("items/old-drift.md").exists());
    assert!(on_origin(&w).contains(&"items/old-drift.md".to_string()));
}

#[test]
fn replace_rewrites_words_and_keeps_what_text_cannot_hold() {
    let w = ready("replace");
    put(
        &w.q,
        "queued",
        "tools",
        "x",
        "Old title.",
        json!({"group": "g", "steps": [{"id": "s1", "title": "One"}], "queued": "2026-11-08 10:00"}),
        true,
    );
    let file = text_file(
        &w,
        "new.item",
        "**New title.** *(M · feature)* New words.\nMore.\n",
    );
    assert!(call(&w.q, &["replace", "tools", "x", &file, "abc1234"]).is_ok());
    let got = json_of(&w.q, "tools/x.json");
    assert_eq!(
        (
            got["title"].clone(),
            got["size"].clone(),
            got["kind"].clone()
        ),
        (json!("New title."), json!("M"), json!("feature"))
    );
    assert_eq!(got["group"], "g");
    assert_eq!(got["steps"][0]["id"], "s1");
    assert!(got.get("content").is_none());
    assert_eq!(
        got["queued"], "2026-11-08 10:00",
        "the queued time stays when the text gives none"
    );
    assert_eq!(md(&w.q, "x.md"), "New words.\nMore.\n");
    assert_eq!(last(&w), "part: Old title. (abc1234)");
    let words = text_file(&w, "words.item", "Only words.\n");
    assert!(call(&w.q, &["replace", "tools", "x", &words]).is_ok());
    let got = json_of(&w.q, "tools/x.json");
    assert_eq!(
        (got["title"].clone(), got["size"].clone()),
        (json!("New title."), json!("M")),
        "words with no bold title keep the head"
    );
    assert_eq!(md(&w.q, "x.md"), "Only words.\n");
    assert_eq!(
        last(&w),
        "rewritten: New title.",
        "a rewrite by hand is no shipped part, so Done never shows it"
    );
    assert!(call(
        &w.q,
        &[
            "replace",
            "tools",
            "x",
            &w.tmp.join("none.item").display().to_string()
        ]
    )
    .unwrap_err()
    .contains("none.item"));
}

#[test]
fn replace_on_a_parked_item_keeps_its_marks() {
    let w = ready("replace-parked");
    put(
        &w.q,
        "queued",
        "tools",
        "other",
        "Other.",
        json!({"kind": "feature"}),
        false,
    );
    put(
        &w.q,
        "parked",
        "tools",
        "p",
        "Parked one.",
        json!({"valuable": "worth it", "parked": {"at": "2026-11-08 11:00", "why": "a question"}, "needs": ["other"], "confirmed": ["yes"]}),
        true,
    );
    let words = text_file(&w, "w.item", "New words.\n");
    assert!(call(&w.q, &["replace", "tools", "p", &words]).is_ok());
    let got = json_of(&w.q, "parked/tools/p.json");
    assert_eq!(got["valuable"], "worth it");
    assert_eq!(got["parked"]["why"], "a question");
    assert_eq!(
        (got["needs"].clone(), got["confirmed"].clone()),
        (json!(["other"]), json!(["yes"]))
    );
    assert_eq!(md(&w.q, "p.md"), "New words.\n");
    let text = text_file(
        &w,
        "t.item",
        "**Parked one.** *(S · bug)* Whole new text.\n",
    );
    assert!(call(&w.q, &["replace", "tools", "p", &text]).is_ok());
    let got = json_of(&w.q, "parked/tools/p.json");
    assert_eq!(
        (got["valuable"].clone(), got["parked"]["why"].clone()),
        (json!("worth it"), json!("a question")),
        "a whole new text keeps them too"
    );
    assert!(
        got.get("needs").is_none(),
        "a need the new text does not name is gone"
    );
}

#[test]
fn replace_part_and_drop_part_touch_one_part() {
    let w = ready("parts");
    fold_of_three(&w);
    let file = text_file(
        &w,
        "new.item",
        "**Fold title.** *(M · behaviour)* New first words.\n",
    );
    assert!(call(&w.q, &["replace", "tools", "fold", &file]).is_ok());
    assert_eq!(md(&w.q, "fold.md"), "New first words.\n");
    fold_of_three(&w);
    let part1 = text_file(
        &w,
        "part1.md",
        "New first words.\nBuilt in 3 parts: (1) First; (2) Second; (3) Third.\n",
    );
    assert!(call(&w.q, &["replace-part", "tools", "fold", "1", &part1]).is_ok());
    let part = text_file(&w, "part.md", "Third, corrected.\n");
    assert!(call(&w.q, &["replace-part", "tools", "fold", "3", &part]).is_ok());
    assert_eq!(
        md(&w.q, "fold.md"),
        "New first words.\nBuilt in 3 parts: (1) First; (2) Second; (3) Third.\n\nPart 2\n\nSecond words.\n\nPart 3\n\nThird, corrected.\n"
    );
    assert_eq!(last(&w), "words: Fold title. (3)");
    assert!(call(&w.q, &["replace-part", "tools", "fold", "4", &part])
        .unwrap_err()
        .contains("no part '4'"));
    assert!(call(
        &w.q,
        &["drop-part", "tools", "fold", "2", "shipped as abc1234"]
    )
    .is_ok());
    assert_eq!(
        md(&w.q, "fold.md"),
        "New first words.\nBuilt in 2 parts: (1) First; (2) Third.\n\nPart 2\n\nThird, corrected.\n"
    );
    assert_eq!(
        last(&w),
        "part dropped: Fold title. (2: shipped as abc1234)"
    );
    assert!(log(&w.q).contains("tools: Fold title.: part 2 dropped (shipped as abc1234) by hand"));
    assert!(call(&w.q, &["drop-part", "tools", "fold", "2", "built"]).is_ok());
    assert_eq!(md(&w.q, "fold.md"), "New first words.\n");
    let before = git(&w.origin, &["rev-parse", "queue"]);
    assert!(call(&w.q, &["drop-part", "tools", "fold", "1", "x"])
        .unwrap_err()
        .contains("no fold parts"));
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
}

#[test]
fn text_verbs_refuse_a_building_item() {
    let w = ready("building");
    fold_of_three(&w);
    say_in_log(&w.q, "2026-11-08 10:00 [tools] start: Fold title.");
    let before = git(&w.origin, &["rev-parse", "queue"]);
    let file = text_file(&w, "new.item", "**Fold title.** *(M · behaviour)* New.\n");
    for args in [
        vec!["replace-part", "tools", "fold", "3", file.as_str()],
        vec!["drop-part", "tools", "fold", "3", "x"],
    ] {
        let why = call(&w.q, &args).unwrap_err();
        assert!(why.contains("is building now"), "{}: {why}", args[0]);
    }
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
    assert!(md(&w.q, "fold.md").starts_with("First words.\n"));
}

#[test]
fn replace_on_a_building_item_is_taken() {
    let w = ready("building-replace");
    add(&w.q, "one", "One thing.");
    say_in_log(&w.q, "2026-11-08 10:00 [tools] start: One thing.");
    let file = text_file(&w, "new.item", "**One thing.** *(S · bug)* New words.\n");
    call(&w.q, &["replace", "tools", "one", &file]).unwrap();
    assert!(md(&w.q, "one.md").contains("New words."));
    let record = fs::read_to_string(w.q.tools.join("state/joined/one-thing.md")).unwrap();
    assert!(record.contains("New words."), "{record}");
    assert!(log(&w.q).contains("tools: new part joins One thing. while it builds"));
}

#[test]
fn a_new_yes_is_refused_while_the_item_goes_to_main() {
    let w = ready("join-landing");
    add(&w.q, "one", "One thing.");
    let state = w.q.tools.join("state");
    let file = text_file(&w, "yes.md", "Pass a repeat too.\n");
    assert_eq!(Joined::close(&state, "One thing."), None);
    for verb in ["join", "replace"] {
        let why = call(&w.q, &[verb, "tools", "one", &file]).unwrap_err();
        assert!(why.contains("is going to main now"), "{verb}: {why}");
    }
    assert_eq!(md(&w.q, "one.md"), "Words of One thing.\n");
    assert!(!state.join("joined/one-thing.md").exists());
    Joined::open(&state, "One thing.");
    call(&w.q, &["join", "tools", "one", &file]).unwrap();
    assert_eq!(
        Joined::close(&state, "One thing.").as_deref(),
        Some("Pass a repeat too.")
    );
}

#[test]
fn a_landing_that_died_refuses_no_new_yes() {
    let w = ready("join-dead-landing");
    add(&w.q, "one", "One thing.");
    let state = w.q.tools.join("state");
    fs::create_dir_all(state.join("landing")).unwrap();
    fs::write(state.join("landing/one-thing"), "999999999").unwrap();
    let file = text_file(&w, "yes.md", "Pass a repeat too.\n");
    call(&w.q, &["join", "tools", "one", &file]).unwrap();
}

#[test]
fn join_on_a_building_item_adds_the_part_and_the_record() {
    let w = ready("join-building");
    add(&w.q, "one", "One thing.");
    say_in_log(&w.q, "2026-11-08 10:00 [tools] start: One thing.");
    let file = text_file(&w, "yes.md", "Pass a repeat too.\n");
    call(&w.q, &["join", "tools", "one", &file]).unwrap();
    let words = md(&w.q, "one.md");
    assert!(
        words.starts_with("Words of One thing.\nNew part (")
            && words.ends_with("): Pass a repeat too.\n"),
        "{words}"
    );
    let record = fs::read_to_string(w.q.tools.join("state/joined/one-thing.md")).unwrap();
    assert_eq!(record, "Pass a repeat too.\n");
    assert!(log(&w.q).contains("tools: new part joins One thing. while it builds"));
}

#[test]
fn join_refuses_a_part_the_item_already_holds() {
    let w = ready("join-duplicate");
    add(&w.q, "one", "One thing.");
    let first = text_file(&w, "yes1.md", "Part 5: do thing\nFirst body.\n");
    call(&w.q, &["join", "tools", "one", &first]).unwrap();
    let words_before = md(&w.q, "one.md");
    let head_before = git(&w.origin, &["rev-parse", "queue"]);
    let again = text_file(&w, "yes2.md", "Part 5: do thing   \nOther body.\n");
    let why = call(&w.q, &["join", "tools", "one", &again]).unwrap_err();
    assert!(why.contains("queuedir replace"), "{why}");
    assert_eq!(md(&w.q, "one.md"), words_before);
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), head_before);
}

#[test]
fn join_adds_a_second_part_with_a_different_first_line() {
    let w = ready("join-second");
    add(&w.q, "one", "One thing.");
    let first = text_file(&w, "yes1.md", "Part 5: do thing\n");
    let second = text_file(&w, "yes2.md", "Part 6: do other\n");
    call(&w.q, &["join", "tools", "one", &first]).unwrap();
    call(&w.q, &["join", "tools", "one", &second]).unwrap();
    let words = md(&w.q, "one.md");
    assert!(words.contains("): Part 5: do thing\n"), "{words}");
    assert!(words.contains("): Part 6: do other\n"), "{words}");
    let record = fs::read_to_string(w.q.tools.join("state/joined/one-thing.md")).unwrap();
    assert_eq!(record, "Part 5: do thing\nPart 6: do other\n");
}

#[test]
fn join_on_a_done_item_is_refused_with_the_follow_up_hint() {
    let w = ready("join-done");
    add(&w.q, "one", "One thing.");
    call(&w.q, &["done", "tools", "one", LANDED]).unwrap();
    let before = git(&w.origin, &["rev-parse", "queue"]);
    let file = text_file(&w, "yes.md", "Pass a repeat too.\n");
    for named in ["one", "One thing."] {
        let why = call(&w.q, &["join", "tools", named, &file]).unwrap_err();
        assert!(why.contains("write a follow-up item"), "{named}: {why}");
    }
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
}

#[test]
fn fold_makes_one_item_and_moves_the_needs() {
    let w = ready("fold");
    put(
        &w.q,
        "queued",
        "tools",
        "p1",
        "Part one.",
        json!({"confirmed": ["yes one"], "queued": "2026-11-08 12:00"}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "p2",
        "Part two.",
        json!({"confirmed": ["yes two"], "needs": ["p1", "out"], "queued": "2026-11-08 09:00"}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "q",
        "Q.",
        json!({"needs": ["p1#2"]}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "r",
        "R.",
        json!({"needs": ["out"]}),
        false,
    );
    assert!(call(&w.q, &["sync"]).is_ok());
    let fold = |ids: &[&str]| {
        let mut args = vec!["fold", "tools", "M", "The fold."];
        args.extend(ids);
        call(&w.q, &args)
    };
    say_in_log(&w.q, "2026-11-08 13:00 [tools] start: Part two.");
    assert!(fold(&["p1", "p2"]).unwrap_err().contains("building now"));
    assert!(fold(&["p1", "nowhere"]).unwrap_err().contains("nowhere"));
    assert!(
        w.q.pairs.root.join("tools/p1.json").exists(),
        "nothing changed"
    );
    say_in_log(&w.q, "2026-11-08 13:10 [tools] start: Q.");
    assert!(fold(&["p1", "p2"]).is_ok());
    let got = json_of(&w.q, "tools/the-fold.json");
    assert!(got.get("content").is_none());
    assert_eq!(got["confirmed"], json!(["yes one", "yes two"]));
    assert_eq!(
        (got["queued"].clone(), got["size"].clone()),
        (json!("2026-11-08 09:00"), json!("M"))
    );
    assert_eq!(
        got["needs"],
        json!(["out"]),
        "the need on a part goes, the outside need stays"
    );
    assert!(
        !w.q.pairs.root.join("tools/p1.json").exists()
            && !w.q.pairs.root.join("tools/p2.json").exists()
            && !w.q.pairs.root.join("items/p1.md").exists()
            && !w.q.pairs.root.join("items/p2.md").exists()
    );
    assert_eq!(
        md(&w.q, "the-fold.md"),
        "Words of Part one.\nBuilt in 2 parts: (1) Part one; (2) Part two.\n\nPart 2\n\nWords of Part two.\n"
    );
    assert_eq!(
        json_of(&w.q, "tools/q.json")["needs"],
        json!(["the-fold"]),
        "a need on a part now names the fold"
    );
    assert_eq!(json_of(&w.q, "tools/r.json")["needs"], json!(["out"]));
    assert!(log(&w.q).contains("folded 2 items into The fold."));
    assert_eq!(last(&w), "fold: The fold. (2 parts)");
    assert!(fold(&["the-fold", "q"]).is_err(), "q is building now");
    say_in_log(&w.q, "2026-11-08 13:20 [tools] start: Something else.");
    assert!(fold(&["the-fold", "q"]).is_ok());
    let got2 = json_of(&w.q, "tools/the-fold-2.json");
    assert!(got2.get("content").is_none());
    assert!(
        !w.q.pairs.root.join("items/the-fold.md").exists()
            && !w.q.pairs.root.join("items/q.md").exists()
    );
    assert_eq!(
        md(&w.q, "the-fold-2.md"),
        "Words of Part one.\nBuilt in 3 parts: (1) Part one; (2) Part two; (3) Q.\n\nPart 2\n\nWords of Part two.\n\nPart 3\n\nWords of Q.\n"
    );
    assert!(fold(&["r", "r"]).unwrap_err().contains("named twice"));
    assert!(w.q.pairs.root.join("tools/r.json").exists());
}

#[test]
fn fold_writes_the_parts_line_in_needs_order() {
    let w = ready("fold-parts");
    put(
        &w.q,
        "queued",
        "tools",
        "a",
        "Alpha page.",
        json!({}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "b",
        "Beta page.",
        json!({"needs": ["a"]}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "c",
        "Gamma page.",
        json!({}),
        false,
    );
    assert!(call(&w.q, &["sync"]).is_ok());
    assert!(call(&w.q, &["fold", "tools", "M", "The pages.", "b", "c", "a"]).is_ok());
    let got = json_of(&w.q, "tools/the-pages.json");
    assert!(got.get("content").is_none());
    assert!(
        !w.q.pairs.root.join("items/a.md").exists()
            && !w.q.pairs.root.join("items/b.md").exists()
            && !w.q.pairs.root.join("items/c.md").exists()
    );
    assert_eq!(
        md(&w.q, "the-pages.md"),
        "Words of Alpha page.\nBuilt in 3 parts: (1) Alpha page; (2) Beta page; (3) Gamma page.\n\nPart 2\n\nWords of Beta page.\n\nPart 3\n\nWords of Gamma page.\n",
        "a part after the one it needs, else as asked"
    );
    let parts = prw_dev::reader::parts::parts_of(&md(&w.q, "the-pages.md")).unwrap();
    assert_eq!(
        (parts.total, parts.built),
        (Some(3), 0),
        "the runner reads it as three parts"
    );
    put(
        &w.q,
        "queued",
        "tools",
        "d",
        "Delta page.",
        json!({}),
        false,
    );
    assert!(call(&w.q, &["sync"]).is_ok());
    assert!(call(
        &w.q,
        &["fold", "tools", "L", "More pages.", "the-pages", "d"]
    )
    .is_ok());
    assert_eq!(
        md(&w.q, "more-pages.md"),
        "Words of Alpha page.\nBuilt in 4 parts: (1) Alpha page; (2) Beta page; (3) Gamma page; (4) Delta page.\n\nPart 2\n\nWords of Beta page.\n\nPart 3\n\nWords of Gamma page.\n\nPart 4\n\nWords of Delta page.\n",
        "a fold folded again keeps every part once"
    );
}

fn conv(body: &str) -> prw_dev::queue::text::Converted {
    let text =
        format!("**A title with \"quotes\" and a stop.** *(M · behaviour)* First words.\n{body}");
    from_text("a-b", "tools", &text, &titles()).unwrap()
}

fn titles() -> HashMap<String, String> {
    [
        ("Other one", "other-one"),
        ("A \"quoted\" title", "quoted"),
        ("Short title", "short-title"),
    ]
    .map(|(t, i)| (t.to_string(), i.to_string()))
    .into()
}

#[test]
fn from_text_maps_each_line() {
    let got = from_text(
        "a-b",
        "tools",
        "**A title with \"quotes\" and a stop.** *(S · docs)* First words.\nMore words.\n",
        &titles(),
    )
    .unwrap();
    assert_eq!(
        (
            got.item.title.as_str(),
            got.item.size.word(),
            got.item.kind.word(),
            got.md.as_str(),
            got.later
        ),
        (
            "A title with \"quotes\" and a stop.",
            "S",
            "docs",
            "First words.\nMore words.\n",
            false
        )
    );
    assert_eq!(
        from_text(
            "a",
            "tools",
            "**A title that\nruns on** *(L · feature)*\nBody.\n",
            &titles()
        )
        .unwrap()
        .item
        .title,
        "A title that runs on"
    );
    let q = conv("Queued: 2026-10-27 12:34\nConfirmed: the maintainer, 2026-10-26, \"yes\".\n  Confirmed: the maintainer, 2026-10-27, \"ok\"\nBody line.\n");
    assert_eq!(
        (
            q.item.queued.as_deref(),
            q.item.confirmed.len(),
            q.md.as_str(),
            q.notes.len()
        ),
        (Some("2026-10-27 12:34"), 2, "First words.\nBody line.\n", 0)
    );
    assert_eq!(q.item.confirmed[0], "the maintainer, 2026-10-26, \"yes\".");
    let right = conv("Pinned: right after \"Other one\" (why)\n");
    assert_eq!(
        (right.item.needs, right.md.as_str()),
        (vec!["other-one".to_string()], "First words.\n")
    );
    assert_eq!(
        conv("Pinned: right after \"A \"quoted\" title.\" and \"more\" (why)\n")
            .item
            .needs,
        ["quoted"]
    );
    let unknown = conv("Pinned: right after \"Nobody\"\n");
    assert!(
        unknown.item.needs.is_empty()
            && unknown.notes.len() == 1
            && unknown.notes[0].contains("Nobody")
            && unknown.md.contains("Pinned: right after \"Nobody\"")
    );
    for line in [
        "Pinned: last",
        "Placed: last (the maintainer, 2026-10-22: \"later\")",
    ] {
        let got = conv(&format!("{line}\n"));
        assert!(got.later && got.md == "First words.\n", "{line}");
    }
    let cut = conv("Parked: 2026-10-22 23:24 · cut: dropped in a groom\n");
    assert_eq!(
        (
            cut.item.cut.as_ref().map(|c| c.why.as_str()),
            cut.item.parked.is_none()
        ),
        (Some("dropped in a groom"), true)
    );
    let parked = conv("Parked: 2026-10-22 23:24 · a question; its branch: tools/x\n");
    assert_eq!(
        parked
            .item
            .parked
            .as_ref()
            .map(|c| (c.at.as_str(), c.why.as_str())),
        Some(("2026-10-22 23:24", "a question; its branch: tools/x"))
    );
    let done = |line: &str| {
        conv(&format!("{line}\n"))
            .item
            .done
            .map(|d| (d.sha, d.version))
    };
    assert_eq!(
        done("Done: v1.212.3"),
        Some((None, Some("v1.212.3".to_string())))
    );
    assert_eq!(
        done("Done: v1.255.2 (2b295199c)"),
        Some((Some("2b295199c".to_string()), Some("v1.255.2".to_string())))
    );
    assert_eq!(
        done("Shipped: d389efd"),
        Some((Some("d389efd".to_string()), None))
    );
    let none = conv("Done: yesterday\n");
    assert!(
        none.item.done.is_none() && none.notes.len() == 1 && none.md.contains("Done: yesterday")
    );
    let lists = conv("Needs: item sm-step6-3 done\nWaits: item alive-one-check done\nWaits: the usage gate opens\nValuable: it saves a build\nRetry alone: no commit\n");
    assert_eq!(
        (
            lists.item.needs,
            lists.item.waits,
            lists.item.valuable.as_deref(),
            lists.item.retry.as_deref(),
            lists.md.as_str(),
            lists.notes.len()
        ),
        (
            vec!["sm-step6-3".to_string(), "alive-one-check".to_string()],
            vec!["the usage gate opens".to_string()],
            Some("it saves a build"),
            Some("no commit"),
            "First words.\n",
            0
        )
    );
    let odd = conv("Needs: the maintainer\nPinned: 7\nParked: soon\nQueued: 2026-10-27 12:00\nQueued: 2026-10-28 12:00\nValuable: a\nValuable: b\n");
    assert_eq!(odd.notes.len(), 4);
    assert!(
        odd.md.contains("Needs: the maintainer")
            && odd.md.contains("Pinned: 7")
            && odd.md.contains("Parked: soon")
    );
    assert!(odd.md.contains("Queued: 2026-10-28 12:00") && !odd.md.contains("Queued: 2026-10-27"));
    let open = conv(
        "Confirmed: the maintainer, \"keep the step quiet until\nfinish time\" (2026-10-23)\n",
    );
    assert!(open.item.confirmed.is_empty() && open.notes.len() == 1);
    let body = from_text(
        "a",
        "tools",
        "**T** x\nBody quotes *(L · docs)* here.\n",
        &titles(),
    )
    .unwrap();
    assert_eq!(
        (
            body.item.size.word(),
            body.item.kind.word(),
            body.md.as_str(),
            body.notes.len()
        ),
        ("L", "docs", "x\nBody quotes here.\n", 0)
    );
    let line2 = from_text(
        "a",
        "tools",
        "**Error: x**\nIt broke. *(M · bug)* Fix it.\n",
        &titles(),
    )
    .unwrap();
    assert_eq!(
        (
            line2.item.size.word(),
            line2.item.kind.word(),
            line2.md.as_str()
        ),
        ("M", "bug", "It broke. Fix it.\n")
    );
    for (lane, kind) in [
        ("bugs", "bug"),
        ("tests", "bug"),
        ("app", "behaviour"),
        ("tools", "behaviour"),
    ] {
        let none = from_text("a", lane, "**A title.** Words.\n", &titles()).unwrap();
        assert_eq!(
            (
                none.item.size.word(),
                none.item.kind.word(),
                none.md.as_str(),
                none.notes
            ),
            (
                "S",
                kind,
                "Words.\n",
                vec![format!("a: no tag, made S · {kind}")]
            ),
            "{lane}"
        );
    }
    assert!(from_text("a", "tools", "*(S · bug)* no title\n", &titles()).is_err());
    assert!(from_text("A bad id", "tools", "**T** *(S · bug)*\n", &titles()).is_err());
    assert!(!conv("Pinned: last\nDone: v1.2.3\n").later);
    let full = check(r#"{"id":"a-b","title":"A title","size":"S","kind":"bug","lane":"tools","queued":"2026-10-27 12:00","retry":"no commit","confirmed":["yes"],"waits":["a release"],"needs":["other-one"],"valuable":"saves","parked":{"at":"2026-10-27 13:00","why":"a question"},"done":{"sha":"abc1234","version":"v1.2.3"}}"#, "tools/a-b.json", "tools").unwrap();
    let back = from_text("a-b", "tools", &text_of(&full, "Body.\n"), &titles()).unwrap();
    assert_eq!(Pairs::to_json(&back.item), Pairs::to_json(&full));
    assert_eq!((back.md.as_str(), back.notes.len()), ("Body.\n", 0));
}

#[test]
fn a_part_need_above_the_total_is_refused() {
    let w = ready("part-need");
    fold_of_three(&w);
    put(
        &w.q,
        "queued",
        "tools",
        "eight",
        "Item eight.",
        json!({"kind": "feature"}),
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/eight.md"),
        "Built in 8 parts\nPart 1 built 2026-11-07: one\n",
    )
    .unwrap();
    put(
        &w.q,
        "queued",
        "tools",
        "plain",
        "Item plain.",
        json!({"kind": "feature"}),
        false,
    );
    put(
        &w.q,
        "queued",
        "tools",
        "w",
        "Waits.",
        json!({"kind": "feature"}),
        false,
    );
    assert!(call(&w.q, &["sync"]).is_ok());
    let replace = |need: &str| {
        let file = text_file(
            &w,
            "w.item",
            &format!("**Waits.** *(S · feature)* Why.\nNeeds: item {need} done\n"),
        );
        call(&w.q, &["replace", "tools", "w", &file])
    };
    assert!(replace("eight#9")
        .unwrap_err()
        .contains("needs eight#9: eight has 8 parts"));
    assert!(replace("plain#2")
        .unwrap_err()
        .contains("needs plain#2: plain has no parts"));
    assert!(replace("fold#4")
        .unwrap_err()
        .contains("needs fold#4: fold has 3 parts"));
    assert!(replace("eight#8").is_ok());
    assert!(
        replace("fold#3").is_ok(),
        "a fold has its part files for parts"
    );
    assert!(replace("nowhere#3")
        .unwrap_err()
        .contains("needs nowhere#3: no item named nowhere"));
    assert!(replace("nowhere")
        .unwrap_err()
        .contains("no item named nowhere"));
    assert!(replace("plain").is_ok(), "a queued item is a known need");
    let text = |need: &str| format!("**Adds.** *(S · feature)* Why.\nNeeds: item {need} done\n");
    assert!(w
        .q
        .add("tools", &text("nowhere"))
        .unwrap_err()
        .to_string()
        .contains("needs nowhere: no item named nowhere"));
    assert!(w.q.add("tools", &text("plain")).is_ok());
}

#[test]
fn a_wrong_call_says_the_usage() {
    let w = ready("wrong-call");
    for args in [
        vec!["replace", "tools", "x"],
        vec!["replace", "tools", "x", "f", "s", "extra"],
        vec!["fold", "tools", "M", "t", "a"],
        vec!["fold", "nolane", "M", "t", "a", "b"],
        vec!["parkinbox", "t", "why"],
        vec!["no-such-verb"],
        vec!["sync", "x"],
        vec!["replace-part", "tools", "x", "p"],
        vec!["drop-part", "nolane", "x", "p", "w"],
        vec![],
    ] {
        assert!(
            call(&w.q, &args)
                .unwrap_err()
                .starts_with("queuedir: the queue as a folder"),
            "{args:?}"
        );
    }
}

#[test]
fn the_runner_may_replace_the_item_it_builds() {
    let w = ready("runner-replace");
    add(&w.q, "one", "One thing.");
    say_in_log(&w.q, "2026-11-08 10:00 [tools] start: One thing.");
    let file = text_file(&w, "new.item", "**One thing.** *(S · bug)* Part built.\n");
    replaced_by_the_runner(&w, &file);
    assert_eq!(md(&w.q, "one.md"), "Part built.\n");
    assert_eq!(last(&w), "part: One thing. (abc1234)");
}

fn replaced_by_the_runner(w: &World, file: &str) {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args([
            "run", "queuedir", "replace", "tools", "one", file, "abc1234",
        ])
        .env("PR_WATCH_TOOLS", &w.q.tools)
        .env("QUEUE_BY", "the runner")
        .output()
        .unwrap();
    assert!(out.status.success());
}

#[test]
fn a_joined_part_stays_in_the_item_after_the_runners_part_replace() {
    let w = ready("join-part-replace");
    add(&w.q, "one", "One thing.");
    for words in ["Pass a repeat too.\nAnd say so.\n", "Count them.\n"] {
        let file = text_file(&w, "yes.md", words);
        call(&w.q, &["join", "tools", "one", &file]).unwrap();
    }
    let joined = md(&w.q, "one.md");
    let yes = joined.strip_prefix("Words of One thing.\n").unwrap();
    let old = "**One thing.** *(S · bug)* Part 1 built.\nQueued: 2026-11-08 10:00\n";
    replaced_by_the_runner(&w, &text_file(&w, "part.item", old));
    assert_eq!(md(&w.q, "one.md"), format!("Part 1 built.\n{yes}"));
    let carried = format!("**One thing.** *(S · bug)* Part 2 built.\n{yes}");
    replaced_by_the_runner(&w, &text_file(&w, "part.item", &carried));
    assert_eq!(md(&w.q, "one.md"), format!("Part 2 built.\n{yes}"));
}

#[test]
fn replace_keeps_a_done_mark_and_reaches_a_part_in_a_folder() {
    let w = ready("replace-done");
    put(
        &w.q,
        "done",
        "tools",
        "d",
        "Done one.",
        json!({"done": {"sha": "abc1234"}}),
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/d.md"),
        "First.\nBuilt in 2 parts.\n\nPart 2\n\nSecond.\n",
    )
    .unwrap();
    assert!(w.q.branch.save("done: Done one. (abc1234)"));
    let part = text_file(&w, "p.md", "Second, fixed.\n");
    assert!(call(&w.q, &["replace-part", "tools", "d", "2", &part]).is_ok());
    assert_eq!(
        md(&w.q, "d.md"),
        "First.\nBuilt in 2 parts.\n\nPart 2\n\nSecond, fixed.\n"
    );
    let text = text_file(&w, "t.item", "**Done one.** *(S · bug)* Fixed words.\n");
    assert!(call(&w.q, &["replace", "tools", "d", &text]).is_ok());
    assert_eq!(json_of(&w.q, "done/tools/d.json")["done"]["sha"], "abc1234");
    assert_eq!(md(&w.q, "d.md"), "Fixed words.\n");
}

fn write_log(q: &Queue, lines: &[&str]) {
    let dir = q.tools.join("state");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("queue.log"), lines.join("\n") + "\n").unwrap();
}

#[test]
fn an_item_whose_build_failed_and_parked_is_not_building() {
    let w = ready("building-ended");
    write_log(
        &w.q,
        &[
            "2026-11-09 13:20 [tools] start: Fix the thing",
            "2026-11-09 13:31 [tools]   build session: FAILED no commit",
            "2026-11-09 13:31 [tools]   parked: no commit",
        ],
    );
    assert!(!w.q.is_building("tools", "Fix the thing"));
}

#[test]
fn a_start_with_nothing_after_it_is_building() {
    let w = ready("building-open");
    write_log(&w.q, &["2026-11-09 13:20 [tools] start: Fix the thing"]);
    assert!(w.q.is_building("tools", "Fix the thing"));
    assert!(!w.q.is_building("tools", "Another thing"));
}

fn on_main(w: &World, rel: &str, text: &str) {
    fs::create_dir_all(w.clone.join(rel).parent().unwrap()).unwrap();
    fs::write(w.clone.join(rel), text).unwrap();
    git(&w.clone, &["add", rel]);
}

fn main_files(w: &World) -> Vec<String> {
    git(
        &w.origin,
        &["ls-tree", "-r", "--name-only", "main", "dev/specs"],
    )
    .lines()
    .map(String::from)
    .collect()
}

#[test]
fn done_deletes_the_specs_nothing_else_names_in_a_commit_on_main() {
    let w = ready("done-specs");
    for name in [
        "own.md",
        "own-picture.png",
        "another-items.md",
        "named-by-code.md",
        "design-system.md",
    ] {
        on_main(&w, &format!("dev/specs/{name}"), name);
    }
    on_main(
        &w,
        "dev/README.md",
        "the look is in specs/named-by-code.md\n",
    );
    git(&w.clone, &["commit", "-q", "-m", "specs"]);
    git(&w.clone, &["push", "-q", "origin", "main"]);
    add(&w.q, "one", "One thing.");
    add(&w.q, "two", "Two things.");
    let words = |id: &str, text: &str| {
        fs::write(w.q.pairs.root.join(format!("items/{id}.md")), text).unwrap();
    };
    words("one", "Spec: dev/specs/own.md and its picture specs/own-picture.png; see specs/another-items.md, specs/named-by-code.md, specs/design-system.md, specs/gone.md.\n");
    words("two", "Reads specs/another-items.md.\n");
    assert!(w.q.branch.save("words"));
    assert_eq!(
        call(&w.q, &["done", "tools", "One thing.", LANDED]),
        Ok(format!("done: One thing. ({LANDED})"))
    );
    assert_eq!(
        main_files(&w),
        [
            "dev/specs/another-items.md",
            "dev/specs/design-system.md",
            "dev/specs/named-by-code.md"
        ],
        "only own.md and its picture went"
    );
    assert_eq!(
        git(&w.origin, &["log", "-1", "--format=%s", "main"]),
        "Specs: One thing. shipped, its spec files deleted"
    );
    assert_eq!(
        git(&w.origin, &["show", "--stat", "--format=", "main"])
            .lines()
            .count(),
        3,
        "two files and the summary: one commit"
    );
    assert!(!w.clone.join("dev/specs/own.md").exists());
    assert_eq!(
        call(&w.q, &["done", "tools", "Two things.", LANDED_FULL]),
        Ok(format!("done: Two things. ({LANDED_FULL})"))
    );
    assert_eq!(
        main_files(&w),
        ["dev/specs/design-system.md", "dev/specs/named-by-code.md"],
        "two shipped: nothing else names another-items.md now"
    );
}

#[test]
fn done_with_no_spec_in_its_text_makes_no_commit_on_main() {
    let w = ready("done-no-specs");
    add(&w.q, "one", "One thing.");
    let before = git(&w.origin, &["rev-parse", "main"]);
    assert_eq!(
        call(&w.q, &["done", "tools", "One thing.", LANDED]),
        Ok(format!("done: One thing. ({LANDED})"))
    );
    assert_eq!(git(&w.origin, &["rev-parse", "main"]), before);
}

#[test]
fn done_and_park_end_a_hand_builds_hold() {
    let w = ready("hand-holds");
    let state = w.q.tools.join("state");
    let folder = w.q.tools.display().to_string();
    for (how, id) in [("done", "held-done"), ("park", "held-park")] {
        add(&w.q, id, id);
        assert!(HandHolds::put(&state, id, &folder));
        let _ = call(&w.q, &[how, "tools", id, LANDED]);
        assert!(!HandHolds::holds(&state, id), "{how}");
    }
}

#[test]
fn replace_and_groom_words_keep_head_when_text_starts_with_bold_label() {
    let w = ready("replace-bold-label");
    put(
        &w.q,
        "queued",
        "tools",
        "x",
        "Keep head.",
        json!({"size": "M", "kind": "bug", "confirmed": ["Yes."], "queued": "2026-11-08 10:00"}),
        true,
    );
    let label_only = text_file(
        &w,
        "label.item",
        "**Why.** Fails now.\n\n**Fix.** Change it.\n",
    );
    assert!(call(&w.q, &["replace", "tools", "x", &label_only]).is_ok());
    let got = json_of(&w.q, "tools/x.json");
    assert_eq!(
        (
            got["title"].clone(),
            got["size"].clone(),
            got["kind"].clone(),
            got["confirmed"].clone(),
        ),
        (
            json!("Keep head."),
            json!("M"),
            json!("bug"),
            json!(["Yes."]),
        )
    );
    assert_eq!(
        md(&w.q, "x.md"),
        "**Why.** Fails now.\n\n**Fix.** Change it.\n"
    );

    let tag_line2 = text_file(
        &w,
        "line2.item",
        "**Why.** Rewritten.\n*(S · feature)*\nBody.\n",
    );
    let told = groom::run_on(
        &w.q,
        &[
            "words".to_string(),
            "tools".to_string(),
            "Keep head".to_string(),
            tag_line2,
        ],
    );
    assert_eq!(told.code, 0, "{}", told.err);
    let got = json_of(&w.q, "tools/x.json");
    assert_eq!(
        (
            got["title"].clone(),
            got["size"].clone(),
            got["kind"].clone(),
            got["confirmed"].clone(),
        ),
        (
            json!("Keep head."),
            json!("M"),
            json!("bug"),
            json!(["Yes."]),
        )
    );
    assert!(md(&w.q, "x.md").starts_with("**Why.** Rewritten."));

    let reheaded = text_file(
        &w,
        "reheaded.item",
        "**New title.** *(L · feature)* Fresh body.\n",
    );
    assert!(call(&w.q, &["replace", "tools", "x", &reheaded]).is_ok());
    let got = json_of(&w.q, "tools/x.json");
    assert_eq!(
        (
            got["title"].clone(),
            got["size"].clone(),
            got["kind"].clone(),
        ),
        (json!("New title."), json!("L"), json!("feature"))
    );
}

#[test]
fn join_keeps_head_when_existing_md_starts_with_bold_label() {
    let w = ready("join-bold-label");
    add(&w.q, "other", "Other.");
    put(
        &w.q,
        "queued",
        "tools",
        "x",
        "Real title.",
        json!({
            "size": "M",
            "kind": "bug",
            "priority": "urgent",
            "needs": ["other"],
            "confirmed": ["Yes."],
            "queued": "2026-11-08 10:00",
        }),
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/x.md"),
        "**Why.** Existing bold label.\n",
    )
    .unwrap();
    assert!(w.q.branch.save("seed bold label"));

    let extra = text_file(&w, "extra.md", "Second.\n");
    assert!(call(&w.q, &["join", "tools", "Real title.", &extra]).is_ok());
    let got = json_of(&w.q, "tools/x.json");
    assert_eq!(
        (
            got["title"].clone(),
            got["size"].clone(),
            got["kind"].clone(),
            got["priority"].clone(),
            got["needs"].clone(),
            got["confirmed"].clone(),
        ),
        (
            json!("Real title."),
            json!("M"),
            json!("bug"),
            json!("urgent"),
            json!(["other"]),
            json!(["Yes."]),
        )
    );
    let words = md(&w.q, "x.md");
    assert_eq!(
        words.matches("**Why.** Existing bold label.").count(),
        1,
        "{words}"
    );
    assert_eq!(words.matches("New part").count(), 1, "{words}");
    assert_eq!(words.matches("Second.").count(), 1, "{words}");
    assert!(
        log(&w.q).contains("tools: new part joins Real title."),
        "{}",
        log(&w.q)
    );
    assert!(
        last(&w).contains("Real title."),
        "commit log should keep real title: {}",
        last(&w)
    );
}

#[test]
fn replace_removes_legacy_extra_content_files() {
    let w = ready("replace-legacy-two-files");
    fs::create_dir_all(w.q.pairs.root.join("tools")).unwrap();
    fs::create_dir_all(w.q.pairs.root.join("items")).unwrap();
    fs::write(
        w.q.pairs.root.join("tools/x.json"),
        serde_json::to_string_pretty(&json!({
            "id": "x",
            "title": "Legacy.",
            "size": "M",
            "kind": "bug",
            "lane": "tools",
            "queued": "2026-11-08 10:00",
            "content": ["items/x.md", "items/x-2.md"],
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(w.q.pairs.root.join("items/x.md"), "Old part 1.\n").unwrap();
    fs::write(w.q.pairs.root.join("items/x-2.md"), "Old part 2.\n").unwrap();
    assert!(w.q.branch.save("legacy two files"));

    let words = text_file(&w, "words.md", "New single text.\n");
    assert!(call(&w.q, &["replace", "tools", "x", &words]).is_ok());
    let got = json_of(&w.q, "tools/x.json");
    assert!(got.get("content").is_none());
    assert!(w.q.pairs.root.join("items/x.md").exists());
    assert!(!w.q.pairs.root.join("items/x-2.md").exists());
    assert_eq!(md(&w.q, "x.md"), "New single text.\n");
}

#[test]
fn join_and_replace_part_on_pre_migration_drifted_and_two_file_items_keep_all_text() {
    let w = ready("join-legacy");
    fs::create_dir_all(w.q.pairs.root.join("tools")).unwrap();
    fs::create_dir_all(w.q.pairs.root.join("items")).unwrap();
    fs::write(
        w.q.pairs.root.join("tools/drift.json"),
        serde_json::to_string_pretty(&json!({
            "id": "drift",
            "title": "Drifted.",
            "size": "M",
            "kind": "bug",
            "lane": "tools",
            "queued": "2026-11-08 10:00",
            "content": ["items/old-drift.md"],
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        w.q.pairs.root.join("items/old-drift.md"),
        "**Why.** Drifted body.\n",
    )
    .unwrap();
    fs::write(
        w.q.pairs.root.join("tools/two.json"),
        serde_json::to_string_pretty(&json!({
            "id": "two",
            "title": "Two parts.",
            "size": "L",
            "kind": "feature",
            "lane": "tools",
            "queued": "2026-11-08 10:00",
            "content": ["items/two.md", "items/two-2.md"],
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        w.q.pairs.root.join("items/two.md"),
        "**Why.** Part one.\nBuilt in 2 parts: (1) one; (2) two.\n",
    )
    .unwrap();
    fs::write(w.q.pairs.root.join("items/two-2.md"), "Part two body.\n").unwrap();
    fs::write(
        w.q.pairs.root.join("tools/editpart.json"),
        serde_json::to_string_pretty(&json!({
            "id": "editpart",
            "title": "Edit part.",
            "size": "M",
            "kind": "feature",
            "lane": "tools",
            "queued": "2026-11-08 10:00",
            "content": ["items/editpart.md", "items/editpart-2.md"],
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        w.q.pairs.root.join("items/editpart.md"),
        "Part one keep.\nBuilt in 2 parts: (1) one; (2) two.\n",
    )
    .unwrap();
    fs::write(
        w.q.pairs.root.join("items/editpart-2.md"),
        "Old part two.\n",
    )
    .unwrap();
    assert!(w.q.branch.save("seed legacy join and replace-part"));

    let extra = text_file(&w, "extra.md", "Joined extra.\n");
    assert!(call(&w.q, &["join", "tools", "Drifted.", &extra]).is_ok());
    let drift_json = json_of(&w.q, "tools/drift.json");
    assert_eq!(drift_json["title"], json!("Drifted."));
    assert!(drift_json.get("content").is_none());
    assert!(!w.q.pairs.root.join("items/old-drift.md").exists());
    let drift_md = md(&w.q, "drift.md");
    assert!(
        drift_md.contains("**Why.** Drifted body.")
            && drift_md.contains("New part")
            && drift_md.contains("Joined extra."),
        "{drift_md}"
    );

    assert!(call(&w.q, &["join", "tools", "Two parts.", &extra]).is_ok());
    let two_json = json_of(&w.q, "tools/two.json");
    assert_eq!(two_json["title"], json!("Two parts."));
    assert!(two_json.get("content").is_none());
    assert!(!w.q.pairs.root.join("items/two-2.md").exists());
    let two_md = md(&w.q, "two.md");
    assert!(
        two_md.contains("**Why.** Part one.")
            && two_md.contains("Part 2")
            && two_md.contains("Part two body.")
            && two_md.contains("New part")
            && two_md.contains("Joined extra."),
        "{two_md}"
    );

    let new_p2 = text_file(&w, "new_part2.md", "New part two.\n");
    assert!(call(&w.q, &["replace-part", "tools", "editpart", "2", &new_p2]).is_ok());
    let edit_json = json_of(&w.q, "tools/editpart.json");
    assert!(edit_json.get("content").is_none());
    assert!(!w.q.pairs.root.join("items/editpart-2.md").exists());
    let edit_md = md(&w.q, "editpart.md");
    assert!(
        edit_md.contains("Part one keep.")
            && edit_md.contains("Part 2")
            && edit_md.contains("New part two."),
        "{edit_md}"
    );
}

#[test]
fn uses_the_queue_remote_when_configured_and_leaves_origin_untouched() {
    let w = world("queue-remote");
    let queue_bare = w.tmp.join("queue.git");
    git(
        &w.tmp,
        &["init", "-q", "--bare", "-b", "queue", "queue.git"],
    );
    git(
        &w.clone,
        &["remote", "add", "queue", queue_bare.to_str().unwrap()],
    );

    assert_eq!(
        call(&w.q, &["ensure"]),
        Ok("ensure: queue branch ready".to_string())
    );
    add(&w.q, "private-item", "Private item.");

    let on_queue = Command::new("git")
        .arg("-C")
        .arg(&queue_bare)
        .args(["rev-parse", "-q", "--verify", "refs/heads/queue"])
        .output()
        .unwrap();
    assert!(
        on_queue.status.success(),
        "queue branch pushed to queue remote"
    );

    let on_origin = Command::new("git")
        .arg("-C")
        .arg(&w.origin)
        .args(["rev-parse", "-q", "--verify", "refs/heads/queue"])
        .output()
        .unwrap();
    assert!(
        !on_origin.status.success(),
        "origin stays clean of queue branch"
    );
}

fn commit_on(dir: &std::path::Path, file: &str) -> String {
    fs::write(dir.join(file), file).unwrap();
    git(dir, &["add", file]);
    git(dir, &["commit", "-q", "-m", file]);
    git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn done_refuses_a_commit_that_is_not_on_main() {
    let w = ready("done-side");
    add(&w.q, "one", "One thing.");
    git(&w.clone, &["checkout", "-q", "-b", "side"]);
    let side = commit_on(&w.clone, "side.txt");
    git(&w.clone, &["checkout", "-q", "main"]);
    let said = call(&w.q, &["done", "tools", "One thing.", &side]).unwrap_err();
    assert_eq!(said, format!("not done: its commit {side} is not on main"));
    assert!(
        files(&w.q, "tools").is_empty(),
        "{:?}",
        files(&w.q, "tools")
    );
    assert_eq!(files(&w.q, "parked/tools"), vec!["one.json"]);
    assert!(json_of(&w.q, "parked/tools/one.json")["parked"]["why"]
        .as_str()
        .unwrap()
        .contains("is not on main"));
    assert!(!log(&w.q).contains("shipped"), "{}", log(&w.q));
}

#[test]
fn done_takes_a_commit_on_main_even_when_it_came_after_the_last_fetch() {
    let w = ready("done-main");
    add(&w.q, "one", "One thing.");
    add(&w.q, "two", "Two things.");
    let first = commit_on(&w.clone, "first.txt");
    git(&w.clone, &["push", "-q", "origin", "main"]);
    assert!(call(&w.q, &["done", "tools", "One thing.", &first]).is_ok());
    let _ = second(&w);
    let other = w.tmp.join("other");
    let later = commit_on(&other, "later.txt");
    git(&other, &["push", "-q", "origin", "main"]);
    assert!(call(&w.q, &["done", "tools", "Two things.", &later]).is_ok());
    assert_eq!(
        serde_json::from_str::<Value>(&at_done(&w, "done/tools/two.json")).unwrap()["done"]["sha"],
        json!(later)
    );
}

#[test]
fn join_says_what_it_did() {
    let w = ready("join-says");
    add(&w.q, "one", "One thing.");
    let file = w.tmp.join("more.md");
    fs::write(&file, "A new yes.\n").unwrap();
    let line = call(
        &w.q,
        &["join", "tools", "One thing.", file.to_str().unwrap()],
    )
    .unwrap();
    assert_eq!(line, "joined: One thing.");
    assert_eq!(line, last(&w));
}

#[test]
fn replace_says_what_it_did() {
    let w = ready("replace-says");
    add(&w.q, "one", "One thing.");
    let file = w.tmp.join("whole.md");
    fs::write(&file, "One thing.\n\nNew words.\n").unwrap();
    let line = call(
        &w.q,
        &["replace", "tools", "One thing.", file.to_str().unwrap()],
    )
    .unwrap();
    assert!(line.contains("One thing."), "{line}");
    assert_eq!(line, last(&w));
}

#[test]
fn a_refused_join_says_nothing_on_stdout() {
    let w = ready("join-refused");
    add(&w.q, "one", "One thing.");
    let file = w.tmp.join("more.md");
    fs::write(&file, "A new yes.\n").unwrap();
    let args = ["join", "tools", "One thing.", file.to_str().unwrap()];
    assert!(call(&w.q, &args).is_ok());
    let why = call(&w.q, &args).unwrap_err();
    assert!(why.contains("already holds that part"), "{why}");
}

#[test]
fn part_verbs_refuse_an_item_with_no_fold_parts() {
    let w = ready("no-fold");
    put(
        &w.q,
        "queued",
        "tools",
        "joined",
        "Joined title.",
        json!({"kind": "behaviour", "size": "S"}),
        false,
    );
    let text = "Base words.\n\nNew part (2026-12-20 10:00):\nMore words.\n";
    fs::write(w.q.pairs.root.join("items/joined.md"), text).unwrap();
    assert!(call(&w.q, &["sync"]).is_ok());
    let before = git(&w.origin, &["rev-parse", "queue"]);
    let file = text_file(&w, "other.md", "Other.\n");
    let why = call(&w.q, &["replace-part", "tools", "joined", "1", &file]).unwrap_err();
    assert!(why.contains("has no fold parts"), "{why}");
    assert!(why.starts_with("queuedir replace-part:"), "{why}");
    let why = call(&w.q, &["drop-part", "tools", "joined", "1", "x"]).unwrap_err();
    assert!(why.contains("has no fold parts"), "{why}");
    assert!(why.starts_with("queuedir drop-part:"), "{why}");
    assert_eq!(md(&w.q, "joined.md"), text);
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
}

#[test]
fn an_item_in_the_wrong_lane_is_fixed_by_a_whole_write() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("queuedir-fix-lanes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("tools")).unwrap();
    let wrong = r#"{"id":"y","title":"Y.","size":"S","kind":"bug","lane":"bugs"}"#;
    let file = root.join("tools/y.json");
    fs::write(&file, wrong).unwrap();
    let old = root.join("second-name");
    fs::hard_link(&file, &old).unwrap();
    Pairs::at(&root).fix_lanes();
    assert_eq!(fs::read_to_string(&old).unwrap(), wrong);
    let fixed = check(&fs::read_to_string(&file).unwrap(), "tools/y.json", "tools").unwrap();
    assert_eq!(fixed.lane, "tools");
}
