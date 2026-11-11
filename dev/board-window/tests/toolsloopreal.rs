// The tools loop's world on a real git and a real queue folder (src/loops/toolsworld.rs, and the worktree's making in
// src/toolsland/world.rs): a made-up clone with a bare origin in a temp folder, the item's worktree beside it. A fresh worktree
// is at main as origin has it, on its own branch; the first item follows the queue rule; the items added since the last look;
// the VIP marks; the lane's "pause here"; the old inbox; the program's stamp. Ported from the queue's half of runner/ts/tests/toolsreal.test.mjs. No test starts a session, asks the usage
// gate or tells this Mac's tmux anything. The loop's steps on a made-up world: toolsloop.rs.
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::loops::tools::{free_branch, Pick};
use prw_dev::cmds::lanemark;
use prw_dev::loops::toolsworld::{first_item, gate_answer, new_items, old_inbox, pause_mark, stamp_of, take_old, unread_line, vip_done, vip_item};
use prw_dev::ship::world::Real as Ship;
use prw_dev::ship::Lane;
use prw_dev::toolsland::world::Real;
use prw_dev::toolsland::LandWorld;
use queueworld::{files, git, log, put, queue_of, ready, second, World};
use serde_json::{json, Value};
use std::fs;

const BRANCH: &str = "tools/first-item";

/// A clone with its queue made, and the landing's real world on it (its ship world is the loop's too)
fn made(name: &str) -> (World, Real) {
    let w = ready(name);
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let real = Real { ship, cargo_lock: w.tmp.join("cargo.lock") };
    (w, real)
}

fn queued(w: &World, id: &str, title: &str, extra: Value) {
    put(&w.q, "queued", "tools", id, title, extra, true);
}

#[test]
fn a_fresh_tree_is_at_origin_main_on_its_branch() {
    let (w, mut real) = made("fresh-tree");
    let other = second(&w).repo; // another Mac moves main: the clone has not taken it
    fs::write(other.join("dev/new.txt"), "new\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "main moved"]);
    git(&other, &["push", "-q", "origin", "main"]);
    let main = git(&w.origin, &["rev-parse", "main"]);
    assert_ne!(git(&w.clone, &["rev-parse", "HEAD"]), main);

    assert!(real.fresh_tree(BRANCH));
    let tree = real.ship.work.join("tools");
    assert_eq!(git(&tree, &["rev-parse", "HEAD"]), main);
    assert_eq!(real.branch_now(), BRANCH);
    assert!(log(&w.q).contains("[tools]   no devboard/.claude-plugin/types in the live folder"), "{}", log(&w.q));

    assert!(real.branch_exists(BRANCH) && !real.branch_exists("tools/first-item-2"));
    let free = free_branch("First item.", &mut |branch| real.branch_exists(branch)); // a kept branch is passed
    assert_eq!(free, "tools/first-item-2");

    let types = "devboard/.claude-plugin/types";
    fs::create_dir_all(w.clone.join("dev").join(types).join("deep")).unwrap();
    fs::write(w.clone.join("dev").join(types).join("deep/plugin.d.ts"), "export {}\n").unwrap();
    assert!(real.fresh_tree(&free)); // the worktree made again: the first branch stays, the board's types copied in
    assert_eq!(real.branch_now(), free);
    assert!(real.branch_exists(BRANCH));
    assert_eq!(fs::read_to_string(tree.join("dev").join(types).join("deep/plugin.d.ts")).unwrap(), "export {}\n");

    assert!(!real.fresh_tree(BRANCH), "a branch that is there is never made again");
    assert!(log(&w.q).contains("already exists"), "git's why is in queue.log: {}", log(&w.q));
}

#[test]
fn the_first_item_follows_the_queue_rule() {
    let (w, real) = made("first-item");
    let ship = &real.ship;
    assert_eq!(first_item(ship), None);
    assert_eq!(unread_line(ship), "");

    queued(&w, "a-waits", "A waits.", json!({"pinned": true, "needs": ["never-built"]}));
    queued(&w, "b-plain", "B plain.", json!({"size": "M"}));
    let first = first_item(ship).unwrap(); // an item with a need not done is passed over, pinned or not
    assert_eq!(first, Pick { name: "b-plain.json".into(), title: "B plain.".into(), text: first.text.clone(), size: "M".into() });
    assert!(first.text.starts_with("**B plain.** *(M · bug)*") && first.text.contains("Words of B plain."), "{}", first.text);

    queued(&w, "a-waits", "A waits.", json!({"pinned": true})); // its need gone: pinned, it goes first
    assert_eq!(first_item(ship).unwrap().name, "a-waits.json");

    fs::write(w.q.root.join("tools/broken.json"), "{").unwrap(); // a broken pair: named, passed over
    assert!(unread_line(ship).starts_with("tools/broken.json: "), "{}", unread_line(ship));
    assert_eq!(first_item(ship).unwrap().name, "a-waits.json");
}

#[test]
fn new_items_are_the_files_added_since_the_last_look() {
    let (w, real) = made("new-items");
    queued(&w, "old-one", "Old one.", json!({}));
    assert!(new_items(&real.ship).is_empty()); // the first look only notes the files there are
    put(&w.q, "queued", "tools", "new-one", "New one.", json!({}), false); // written by hand: the look commits it first
    assert_eq!(new_items(&real.ship), ["New one."]);
    assert!(git(&w.origin, &["ls-tree", "-r", "--name-only", "queue"]).contains("tools/new-one.json"));
    assert!(new_items(&real.ship).is_empty());
    fs::write(w.q.tools.join("state/queue-seen-tools.json"), "[\"old-one.item\"]").unwrap(); // a file turned into a pair is not new
    assert_eq!(new_items(&real.ship), ["New one."]);
}

#[test]
fn a_vip_mark_whose_item_left_is_dropped() {
    let (w, real) = made("vip-left");
    let ship = &real.ship;
    queued(&w, "pinned", "Pinned.", json!({"pinned": true}));
    queued(&w, "here", "Here.", json!({}));
    assert_eq!(vip_item(ship), None);

    let file = w.q.tools.join("state/vip-tools.json");
    let mark = |id: &str, title: &str| json!({"item": id, "title": title, "who": "you", "at": ""});
    fs::write(&file, json!([mark("gone", "Gone."), mark("here", "Here.")]).to_string()).unwrap();
    assert_eq!(vip_item(ship).unwrap().name, "here.json"); // before the pinned one
    let left: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(left, json!([mark("here", "Here.")]));

    queued(&w, "needed", "Needed.", json!({}));
    queued(&w, "here", "Here.", json!({"needs": ["needed"]})); // what a VIP needs is built first
    assert_eq!(vip_item(ship).unwrap().name, "needed.json");

    fs::write(w.q.root.join("items/here.md"), "Built in 3 parts.\nPart 1 built 2026-11-10.\n").unwrap();
    vip_done(ship, "here.json"); // more parts to build: its mark stays
    assert!(file.exists());
    fs::write(w.q.root.join("items/here.md"), "Words of Here.\n").unwrap();
    vip_done(ship, "here.json");
    assert!(!file.exists());
}

#[test]
fn pause_here_is_the_lanes_own_mark() {
    let (w, _) = made("pause-mark");
    let state = w.q.tools.join("state");
    assert_eq!(pause_mark(&state), "");
    lanemark::run(&w.q.tools, &["tools".to_string(), "pause-here".to_string(), "First item.".to_string()]).unwrap(); // the devboard's ‖
    lanemark::run(&w.q.tools, &["bugs".to_string(), "pause-here".to_string(), "A bug.".to_string()]).unwrap();
    assert_eq!(pause_mark(&state).trim(), "First item.");
    lanemark::run(&w.q.tools, &["tools".to_string(), "pause-here".to_string(), String::new()]).unwrap(); // the line taken away
    assert_eq!(pause_mark(&state).trim(), "");
}

#[test]
fn an_old_inbox_file_is_queued_or_kept_as_failed() {
    let (w, _) = made("old-inbox");
    let dir = w.q.tools.join("inbox/tools");
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(old_inbox(&dir), []);
    fs::write(dir.join("b-untagged.item"), "**Untagged.** Words with no tag.\n").unwrap();
    fs::write(dir.join("a-tagged.item"), "**Tagged.** *(S · bug)* Words of Tagged.\n").unwrap();
    fs::write(dir.join("notes.txt"), "no item").unwrap();
    let names = |pairs: &[(&str, &str)]| pairs.iter().map(|(name, title)| (name.to_string(), title.to_string())).collect::<Vec<_>>();
    assert_eq!(old_inbox(&dir), names(&[("a-tagged.item", "Tagged."), ("b-untagged.item", "Untagged.")]));

    assert_eq!(take_old(&w.q, &dir, "a-tagged.item"), "");
    assert_eq!(files(&w.q, "tools"), ["a-tagged.json"]);
    let why = take_old(&w.q, &dir, "b-untagged.item"); // refused: kept beside, with its why said
    assert!(!why.is_empty() && !why.contains('\n'), "{why}");
    assert_eq!(files(&w.q, "tools"), ["a-tagged.json"]);
    assert_eq!(old_inbox(&dir), []);
    let mut done: Vec<String> = fs::read_dir(dir.join("done")).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    done.sort();
    assert_eq!(done, ["a-tagged.item", "b-untagged.item.failed"]);
}

#[test]
fn the_stamp_changes_with_the_program_and_the_gate_answers_by_its_exit() {
    let (w, _) = made("stamp");
    let program = w.tmp.join("prw-dev");
    fs::write(&program, "one").unwrap();
    let first = stamp_of(&program);
    assert_eq!(stamp_of(&program), first); // the same file: no restart after every item
    fs::write(&program, "a new build").unwrap();
    assert_ne!(stamp_of(&program), first);

    assert_eq!(gate_answer(Some(0)), Ok(true));
    assert_eq!(gate_answer(Some(1)), Ok(false));
    assert_eq!(gate_answer(Some(75)), Err("the usage gate could not be asked (exit 75): no build starts".to_string()));
    assert_eq!(gate_answer(None), Err("the usage gate could not be asked (exit none): no build starts".to_string()));
}
