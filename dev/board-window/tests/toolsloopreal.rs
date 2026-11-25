// The tools loop's world on a real git and a real queue folder (src/loops/toolsworld.rs and lane.rs, and the worktree's making in
// src/toolsland/world.rs): a made-up clone with a bare origin in a temp folder, the item's worktree beside it. A fresh worktree
// is at main as origin has it, on its own branch; the first item follows the queue rule; the items added since the last look;
// the VIP marks; the lane's "pause here"; the program's stamp. Ported from the queue's half of runner/ts/tests/toolsreal.test.mjs. No test starts a session, asks the usage
// gate or tells this Mac's tmux anything. The loop's steps on a made-up world: toolsloop.rs.
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::cmds::lanemark::LaneMark;
use prw_dev::loops::lanequeue::LaneQueue;
use prw_dev::loops::pass::Pass;
use prw_dev::loops::pick::Pick;
use prw_dev::loops::tools::Tree;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use prw_dev::toolsland::world::Real;
use prw_dev::toolsland::LandWorld;
use queueworld::{git, log, put, queue_of, ready, second, World};
use serde_json::{json, Value};
use std::fs;

const BRANCH: &str = "tools/first-item";

/// A clone with its queue made, and the landing's real world on it (its ship world is the loop's too)
fn made(name: &str) -> (World, Real) {
    let w = ready(name);
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let real = Real {
        ship,
        cargo_lock: w.tmp.join("cargo.lock"),
        check: prw_dev::program::Program::cargo_run,
        start: prw_dev::session::cmd::SessionCmd::start,
    };
    (w, real)
}

/// The first VIP item, none passed over
fn vip_item(ship: &Ship) -> Option<Pick> {
    LaneQueue(ship).vip_item(&|_| false)
}

fn queued(w: &World, id: &str, title: &str, extra: Value) {
    put(&w.q, "queued", "tools", id, title, extra, true);
}

#[test]
fn a_fresh_tree_is_at_origin_main_on_its_branch() {
    let (w, mut real) = made("fresh-tree");
    let other = second(&w).branch.repo; // another Mac moves main: the clone has not taken it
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

    assert!(real.branch_exists(BRANCH) && !real.branch_exists("tools/first-item-2"));
    let free = Tree::free_branch("First item.", &mut |branch| real.branch_exists(branch)); // a kept branch is passed
    assert_eq!(free, "tools/first-item-2");

    assert!(real.fresh_tree(&free)); // the worktree made again: the first branch stays
    assert_eq!(real.branch_now(), free);
    assert!(real.branch_exists(BRANCH));

    assert!(
        !real.fresh_tree(BRANCH),
        "a branch that is there is never made again"
    );
    assert!(
        log(&w.q).contains("already exists"),
        "git's why is in queue.log: {}",
        log(&w.q)
    );
}

#[test]
fn the_first_item_follows_the_queue_rule() {
    let (w, real) = made("first-item");
    let ship = &real.ship;
    assert_eq!(LaneQueue(ship).first_item(), None);
    assert_eq!(LaneQueue(ship).unread_line(), "");

    queued(&w, "a-waits", "A waits.", json!({"needs": ["never-built"]}));
    queued(&w, "b-plain", "B plain.", json!({"size": "M"}));
    let first = LaneQueue(ship).first_item().unwrap(); // an item with a need not done is passed over
    assert_eq!(
        first,
        Pick {
            name: "b-plain.json".into(),
            title: "B plain.".into(),
            text: first.text.clone(),
            size: "M".into()
        }
    );
    assert!(
        first.text.starts_with("**B plain.** *(M · bug)*")
            && first.text.contains("Words of B plain."),
        "{}",
        first.text
    );

    queued(&w, "a-waits", "A waits.", json!({})); // its need gone: S before M, it goes first
    assert_eq!(LaneQueue(ship).first_item().unwrap().name, "a-waits.json");

    fs::write(w.q.pairs.root.join("tools/broken.json"), "{").unwrap(); // a broken pair: named, passed over
    assert!(
        LaneQueue(ship)
            .unread_line()
            .starts_with("tools/broken.json: "),
        "{}",
        LaneQueue(ship).unread_line()
    );
    assert_eq!(LaneQueue(ship).first_item().unwrap().name, "a-waits.json");
}

#[test]
fn new_items_are_the_files_added_since_the_last_look() {
    let (w, real) = made("new-items");
    queued(&w, "old-one", "Old one.", json!({}));
    assert!(LaneQueue(&real.ship).new_items().is_empty()); // the first look only notes the files there are
    put(
        &w.q,
        "queued",
        "tools",
        "new-one",
        "New one.",
        json!({}),
        false,
    ); // written by hand: the look commits it first
    assert_eq!(LaneQueue(&real.ship).new_items(), ["New one."]);
    assert!(
        git(&w.origin, &["ls-tree", "-r", "--name-only", "queue"]).contains("tools/new-one.json")
    );
    assert!(LaneQueue(&real.ship).new_items().is_empty());
    fs::write(
        w.q.tools.join("state/queue-seen-tools.json"),
        "[\"old-one.item\"]",
    )
    .unwrap(); // a file turned into a pair is not new
    assert_eq!(LaneQueue(&real.ship).new_items(), ["New one."]);
}

#[test]
fn a_vip_mark_whose_item_left_is_dropped() {
    let (w, real) = made("vip-left");
    let ship = &real.ship;
    queued(&w, "other", "Other.", json!({}));
    queued(&w, "here", "Here.", json!({}));
    assert_eq!(vip_item(ship), None);

    let file = w.q.tools.join("state/vip-tools.json");
    let mark = |id: &str, title: &str| json!({"item": id, "title": title, "who": "you", "at": ""});
    fs::write(
        &file,
        json!([mark("gone", "Gone."), mark("here", "Here.")]).to_string(),
    )
    .unwrap();
    assert_eq!(vip_item(ship).unwrap().name, "here.json"); // before the other one
    let left: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(left, json!([mark("here", "Here.")]));

    queued(&w, "needed", "Needed.", json!({}));
    queued(&w, "here", "Here.", json!({"needs": ["needed"]})); // what a VIP needs is built first
    assert_eq!(vip_item(ship).unwrap().name, "needed.json");

    fs::write(
        w.q.pairs.root.join("items/here.md"),
        "Built in 3 parts.\nPart 1 built 2026-11-10.\n",
    )
    .unwrap();
    LaneQueue(ship).vip_done("here.json"); // more parts to build: its mark stays
    assert!(file.exists());
    fs::write(w.q.pairs.root.join("items/here.md"), "Words of Here.\n").unwrap();
    LaneQueue(ship).vip_done("here.json");
    assert!(!file.exists());
}

#[test]
fn pause_here_is_the_lanes_own_mark() {
    let (w, real) = made("pause-mark");
    let pause_mark = || LaneQueue(&real.ship).pause_mark();
    assert_eq!(pause_mark(), "");
    LaneMark::run(
        &w.q.tools,
        &[
            "tools".to_string(),
            "pause-here".to_string(),
            "First item.".to_string(),
        ],
    )
    .unwrap(); // the devboard's ‖
    LaneMark::run(
        &w.q.tools,
        &[
            "bugs".to_string(),
            "pause-here".to_string(),
            "A bug.".to_string(),
        ],
    )
    .unwrap();
    assert_eq!(pause_mark().trim(), "First item.");
    LaneMark::run(
        &w.q.tools,
        &["tools".to_string(), "pause-here".to_string(), String::new()],
    )
    .unwrap(); // the line taken away
    assert_eq!(pause_mark().trim(), "");
}

#[test]
fn the_stamp_changes_with_the_program() {
    let (w, _) = made("stamp");
    let program = w.tmp.join("prw-dev");
    fs::write(&program, "one").unwrap();
    let first = Pass::stamp_of(&program);
    assert_eq!(Pass::stamp_of(&program), first); // the same file: no restart after every item
    fs::write(&program, "a new build").unwrap();
    assert_ne!(Pass::stamp_of(&program), first);
}

/// One runner pass: its first item, held (none) when its picture is missing
fn pass(ship: &Ship) -> Option<Pick> {
    LaneQueue(ship)
        .first_item()
        .filter(|pick| LaneQueue(ship).picture_ready(pick))
}

/// The passes until an item is ready to build (a held item is passed over); none when no pass gives one
fn picked(ship: &Ship) -> Option<Pick> {
    while let Some(pick) = LaneQueue(ship).first_item() {
        if LaneQueue(ship).picture_ready(&pick) {
            return Some(pick);
        }
    }
    None
}

/// The same for the VIP pick
fn vip_picked(ship: &Ship) -> Option<Pick> {
    while let Some(pick) = LaneQueue(ship).vip_item(&|_| false) {
        if LaneQueue(ship).picture_ready(&pick) {
            return Some(pick);
        }
    }
    None
}

fn draw_line(ship: &Ship, id: &str, brief: &str) -> bool {
    let file = ship.home.join("draws.txt");
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    text.push_str(&format!("{id}: {}\n", brief.lines().next().unwrap_or("")));
    fs::write(&file, text).unwrap();
    true
}

fn with_pictures(name: &str) -> (World, Real) {
    let (w, mut real) = made(name);
    real.ship.home = w.tmp.join("home");
    fs::create_dir_all(&real.ship.home).unwrap();
    real.ship.draw = draw_line;
    (w, real)
}

#[test]
fn a_missing_picture_holds_its_item_and_the_next_builds() {
    let (w, real) = with_pictures("missing-picture");
    let ship = &real.ship;
    queued(&w, "needs-pic", "Needs picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/needs-pic.md"),
        "Look at ~/.pr-watch-dev/mockups/card/after.png first.\n",
    )
    .unwrap();
    queued(&w, "plain-next", "Plain next.", json!({}));

    let first = picked(ship).unwrap();
    assert_eq!(first.name, "plain-next.json");
    let waits = prw_dev::queue::pictures::Waits::read(&w.q.tools.join("state"));
    assert_eq!(
        waits["needs-pic"].missing,
        vec!["~/.pr-watch-dev/mockups/card/after.png"]
    );
    assert!(waits["needs-pic"].agent);
    assert!(
        log(&w.q).contains("Needs picture.: needs a picture, ~/.pr-watch-dev/mockups/card/after.png is missing; the mockup agent draws it again"),
        "{}",
        log(&w.q)
    );
}

#[test]
fn an_item_whose_picture_is_there_builds() {
    let (w, real) = with_pictures("picture-there");
    let ship = &real.ship;
    let pic = ship.home.join(".pr-watch-dev/mockups/card/after.png");
    fs::create_dir_all(pic.parent().unwrap()).unwrap();
    fs::write(&pic, "png").unwrap();
    queued(&w, "has-pic", "Has picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/has-pic.md"),
        "Look at ~/.pr-watch-dev/mockups/card/after.png and after.png.\n",
    )
    .unwrap();

    assert_eq!(picked(ship).unwrap().name, "has-pic.json");
    assert!(prw_dev::queue::pictures::Waits::read(&w.q.tools.join("state")).is_empty());
}

#[test]
fn a_vip_pick_with_a_missing_picture_is_held() {
    let (w, real) = with_pictures("vip-missing-picture");
    let ship = &real.ship;
    queued(&w, "vip-one", "VIP one.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/vip-one.md"),
        "Missing ~/.pr-watch-dev/mockups/vip/one.png.\n",
    )
    .unwrap();
    queued(&w, "vip-two", "VIP two.", json!({}));
    queued(&w, "plain", "Plain.", json!({}));
    let file = w.q.tools.join("state/vip-tools.json");
    let mark = |id: &str, title: &str| json!({"item": id, "title": title, "who": "you", "at": ""});
    fs::write(
        &file,
        json!([mark("vip-one", "VIP one."), mark("vip-two", "VIP two.")]).to_string(),
    )
    .unwrap();

    assert_eq!(vip_picked(ship).unwrap().name, "vip-two.json");
    LaneQueue(ship).vip_done("vip-two.json");
    assert_eq!(vip_picked(ship), None);
    assert_eq!(picked(ship).unwrap().name, "plain.json");
}

#[test]
fn a_drawn_picture_holds_until_the_yes() {
    let (w, real) = with_pictures("drawn-until-yes");
    let ship = &real.ship;
    queued(&w, "held-pic", "Held picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/held-pic.md"),
        "See ~/.pr-watch-dev/mockups/held/pic.png.\n",
    )
    .unwrap();

    assert_eq!(picked(ship), None);
    let pic = ship.home.join(".pr-watch-dev/mockups/held/pic.png");
    fs::create_dir_all(pic.parent().unwrap()).unwrap();
    fs::write(&pic, "png").unwrap();
    assert_eq!(picked(ship), None, "drawn, still waiting for yes");

    prw_dev::cmds::queuedir::run_on(
        &w.q,
        &["picture-yes".into(), "tools".into(), "held-pic".into()],
    )
    .unwrap();
    assert!(prw_dev::queue::pictures::Waits::read(&w.q.tools.join("state")).is_empty());
    let md = fs::read_to_string(w.q.pairs.root.join("items/held-pic.md")).unwrap();
    assert!(
        md.contains("Picture: the maintainer, ")
            && md.contains(", yes to the redrawn ~/.pr-watch-dev/mockups/held/pic.png."),
        "{md}"
    );
    assert_eq!(picked(ship).unwrap().name, "held-pic.json");
}

#[test]
fn the_mockup_agent_starts_once_per_wait() {
    let (w, real) = with_pictures("mockup-once");
    let ship = &real.ship;
    queued(&w, "once-pic", "Once picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/once-pic.md"),
        "See ~/.pr-watch-dev/mockups/once/pic.png.\n",
    )
    .unwrap();

    for _ in 0..3 {
        assert_eq!(picked(ship), None);
    }
    let draws = fs::read_to_string(ship.home.join("draws.txt")).unwrap();
    assert_eq!(draws.lines().count(), 1, "{draws}");
}

#[test]
fn two_missing_pictures_in_a_row_start_one_mockup_per_pass() {
    let (w, real) = with_pictures("two-missing");
    let ship = &real.ship;
    queued(&w, "pic-one", "Pic one.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/pic-one.md"),
        "See ~/.pr-watch-dev/mockups/one/pic.png.\n",
    )
    .unwrap();
    queued(&w, "pic-two", "Pic two.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/pic-two.md"),
        "See ~/.pr-watch-dev/mockups/two/pic.png.\n",
    )
    .unwrap();
    queued(&w, "plain", "Plain.", json!({}));

    assert_eq!(pass(ship), None); // pic-one is held, its mockup starts
    let draws = fs::read_to_string(ship.home.join("draws.txt")).unwrap();
    assert_eq!(draws.lines().count(), 1, "one mockup per pass: {draws}");
    assert!(draws.starts_with("pic-one:"), "{draws}");

    assert_eq!(pass(ship), None); // then pic-two
    assert_eq!(
        fs::read_to_string(ship.home.join("draws.txt"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    assert_eq!(pass(ship).unwrap().name, "plain.json");
}

#[test]
fn a_mockup_session_that_ended_with_no_picture_is_said_once() {
    let (w, real) = with_pictures("ended-no-picture");
    let ship = &real.ship;
    queued(&w, "lost-pic", "Lost picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/lost-pic.md"),
        "See ~/.pr-watch-dev/mockups/lost/pic.png.\n",
    )
    .unwrap();
    assert_eq!(picked(ship), None);
    let state = w.q.tools.join("state");
    assert!(prw_dev::queue::pictures::Waits::read(&state)["lost-pic"].agent);

    fs::write(
        prw_dev::queue::pictures::Waits::end_file(&state, "lost-pic"),
        "{}",
    )
    .unwrap(); // the session ended, no file drawn
    assert_eq!(picked(ship), None);
    assert!(!prw_dev::queue::pictures::Waits::read(&state)["lost-pic"].agent);
    assert_eq!(picked(ship), None);
    let said = log(&w.q)
        .matches("the mockup agent ended and ~/.pr-watch-dev/mockups/lost/pic.png is still missing")
        .count();
    assert_eq!(said, 1, "{}", log(&w.q));
}

#[test]
fn pause_here_on_a_held_item_stops_the_items_under_it() {
    let (w, real) = with_pictures("pause-held");
    let ship = &real.ship;
    queued(&w, "held-pic", "Held picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/held-pic.md"),
        "See ~/.pr-watch-dev/mockups/pause/pic.png.\n",
    )
    .unwrap();
    queued(&w, "under-pause", "Under pause.", json!({}));

    assert_eq!(picked(ship).unwrap().name, "under-pause.json");
    LaneMark::run(
        &w.q.tools,
        &[
            "tools".to_string(),
            "pause-here".to_string(),
            "Held picture.".to_string(),
        ],
    )
    .unwrap();
    assert_eq!(LaneQueue(ship).first_item().unwrap().name, "held-pic.json"); // the runner stops here before it checks the picture
}
