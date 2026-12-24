use crate::queueworld;
use prw_dev::cmds::devhome::DevHome;
use prw_dev::cmds::lanemark::LaneMark;
use prw_dev::loops::lanequeue::LaneQueue;
use prw_dev::loops::partsubject::PartSubject;
use prw_dev::loops::pass::Pass;
use prw_dev::loops::pick::Pick;
use prw_dev::loops::tools::{ToolsWorld, Tree};
use prw_dev::loops::toolstree::ToolsTree;
use prw_dev::loops::toolsworld::Real as ToolsReal;
use prw_dev::queue::found::Found;
use prw_dev::queue::listing::Listed;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::trylock::TryLock;
use prw_dev::ship::world::Real as Ship;
use queueworld::{git, log, put, queue_of, ready, second, World};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;

const BRANCH: &str = "tools/first-item";

fn made(name: &str) -> (World, ToolsTree) {
    let w = ready(name);
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    (w, ToolsTree::on(ship))
}

fn lifted(ship: &Ship) -> Option<Pick> {
    LaneQueue(ship).first_lifted(&|_| false)
}

fn queued(w: &World, id: &str, title: &str, extra: Value) {
    put(&w.q, "queued", "tools", id, title, extra, true);
}

#[test]
fn a_fresh_tree_is_at_origin_main_on_its_branch() {
    let (w, real) = made("fresh-tree");
    let other = second(&w).branch.repo;
    fs::write(other.join("dev/new.txt"), "new\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "main moved"]);
    git(&other, &["push", "-q", "origin", "main"]);
    let main = git(&w.origin, &["rev-parse", "main"]);
    assert_ne!(git(&w.clone, &["rev-parse", "HEAD"]), main);

    assert!(real.fresh_tree(BRANCH));
    let tree = real.ship.borrow().work.join("tools");
    assert_eq!(git(&tree, &["rev-parse", "HEAD"]), main);
    assert_eq!(real.branch_now(), BRANCH);

    assert!(real.branch_exists(BRANCH) && !real.branch_exists("tools/first-item-2"));
    let free = Tree::free_branch("First item.", &mut |branch| real.branch_exists(branch));
    assert_eq!(free, "tools/first-item-2");

    assert!(real.fresh_tree(&free));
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
    let ship = real.ship.borrow();
    assert_eq!(LaneQueue(&ship).first_item(), None);
    assert_eq!(LaneQueue(&ship).unread_line(), "");

    queued(&w, "a-waits", "A waits.", json!({"needs": ["never-built"]}));
    queued(&w, "b-plain", "B plain.", json!({"size": "M"}));
    let first = LaneQueue(&ship).first_item().unwrap();
    assert_eq!(
        first,
        Pick {
            name: "b-plain.json".into(),
            title: "B plain.".into(),
            text: first.text.clone(),
            size: "M".into(),
            ..Pick::default()
        }
    );
    assert!(
        first.text.starts_with("**B plain.** *(M · bug)*")
            && first.text.contains("Words of B plain."),
        "{}",
        first.text
    );

    queued(&w, "a-waits", "A waits.", json!({}));
    assert_eq!(LaneQueue(&ship).first_item().unwrap().name, "a-waits.json");

    fs::write(w.q.pairs.root.join("tools/broken.json"), "{").unwrap();
    assert!(
        LaneQueue(&ship)
            .unread_line()
            .starts_with("tools/broken.json: "),
        "{}",
        LaneQueue(&ship).unread_line()
    );
    assert_eq!(LaneQueue(&ship).first_item().unwrap().name, "a-waits.json");
}

#[test]
fn new_items_are_the_files_added_since_the_last_look() {
    let (w, real) = made("new-items");
    queued(&w, "old-one", "Old one.", json!({}));
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    put(
        &w.q,
        "queued",
        "tools",
        "new-one",
        "New one.",
        json!({}),
        false,
    );
    assert_eq!(LaneQueue(&real.ship.borrow()).new_items(), ["New one."]);
    assert!(
        git(&w.origin, &["ls-tree", "-r", "--name-only", "queue"]).contains("tools/new-one.json")
    );
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    fs::write(
        w.q.tools.join("state/queue-seen-tools.json"),
        "[\"old-one.item\"]",
    )
    .unwrap();
    assert_eq!(LaneQueue(&real.ship.borrow()).new_items(), ["New one."]);
}

fn seen_root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-seen-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("state")).unwrap();
    dir
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_string()).collect()
}

fn listed(list: &[&str]) -> Listed {
    Listed {
        items: list
            .iter()
            .map(|name| Found {
                name: (*name).to_string(),
                title: (*name).to_string(),
            })
            .collect(),
        unread: vec![],
    }
}

#[test]
fn a_worker_that_finds_the_seen_list_locked_skips_its_look() {
    let (w, real) = made("seen-locked");
    queued(&w, "old-one", "Old one.", json!({}));
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    put(
        &w.q,
        "queued",
        "tools",
        "new-one",
        "New one.",
        json!({}),
        false,
    );
    let file = w.q.tools.join("state/queue-seen-tools.json");
    let lock = w.q.tools.join("state/queue-seen-tools.lock");
    let before = fs::read(&file).unwrap();
    assert!(TryLock::take(&lock));
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    assert_eq!(fs::read(&file).unwrap(), before);
    TryLock::free(&lock);
    assert_eq!(LaneQueue(&real.ship.borrow()).new_items(), ["New one."]);
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
}

#[test]
fn an_older_list_never_writes_over_a_newer_one_while_the_lock_is_held() {
    let dir = seen_root("older");
    let file = dir.join("state/queue-seen-tools.json");
    let lock = dir.join("state/queue-seen-tools.lock");
    LaneQueue::seen_and_listed(&lock, &file, || Some(listed(&["old-one", "new-one"]))).unwrap();
    let before = fs::read(&file).unwrap();
    assert!(TryLock::take(&lock));
    let seen_flag = std::cell::Cell::new(false);
    let look = LaneQueue::seen_and_listed(&lock, &file, || {
        seen_flag.set(true);
        Some(listed(&["old-one"]))
    });
    TryLock::free(&lock);
    assert_eq!(look, None);
    assert!(!seen_flag.get());
    assert_eq!(fs::read(&file).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn eight_workers_looking_at_once_report_a_new_item_once() {
    let dir = seen_root("eight");
    let file = dir.join("state/queue-seen-tools.json");
    let lock = dir.join("state/queue-seen-tools.lock");
    fs::write(&file, "[\"old-one\"]").unwrap();
    let new_one = "new-one".to_string();
    let got_new = |look: &Option<(Option<Vec<String>>, Vec<String>)>| {
        look.as_ref().is_some_and(|(seen, listed)| {
            listed.contains(&new_one) && seen.as_ref().is_some_and(|seen| !seen.contains(&new_one))
        })
    };
    let barrier = std::sync::Barrier::new(8);
    let looks: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    LaneQueue::seen_and_listed(&lock, &file, || {
                        Some(listed(&["old-one", "new-one"]))
                    })
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let skipped = looks.iter().filter(|look| look.is_none()).count();
    let reported = looks.iter().filter(|look| got_new(look)).count();
    assert_eq!(reported, 1);
    for _ in 0..skipped {
        let look =
            LaneQueue::seen_and_listed(&lock, &file, || Some(listed(&["old-one", "new-one"])));
        assert!(look.is_some());
        assert!(!got_new(&look));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_look_whose_list_panics_leaves_the_seen_lock_free() {
    let dir = seen_root("panics");
    let file = dir.join("state/queue-seen-tools.json");
    let lock = dir.join("state/queue-seen-tools.lock");
    let broken = std::panic::catch_unwind(|| {
        LaneQueue::seen_and_listed(&lock, &file, || panic!("the list broke"))
    });
    assert!(broken.is_err());
    assert_eq!(
        LaneQueue::seen_and_listed(&lock, &file, || Some(listed(&["new-one"]))),
        Some((None, names(&["new-one"])))
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_seen_lock_is_free_after_every_look() {
    let (w, real) = made("seen-free");
    queued(&w, "old-one", "Old one.", json!({}));
    let lock = w.q.tools.join("state/queue-seen-tools.lock");
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    assert!(TryLock::take(&lock));
    TryLock::free(&lock);
    put(
        &w.q,
        "queued",
        "tools",
        "new-one",
        "New one.",
        json!({}),
        false,
    );
    assert_eq!(LaneQueue(&real.ship.borrow()).new_items(), ["New one."]);
    assert!(TryLock::take(&lock));
    TryLock::free(&lock);
}

#[test]
fn an_unreadable_queue_folder_leaves_the_seen_list_unchanged() {
    let (w, real) = made("unreadable-folder");
    queued(&w, "one", "One.", json!({}));
    queued(&w, "two", "Two.", json!({}));
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    let file = w.q.tools.join("state/queue-seen-tools.json");
    let before = fs::read(&file).unwrap();
    let dir = w.q.pairs.root.join("tools");
    let backup = w.tmp.join("tools-backup");
    fs::rename(&dir, &backup).unwrap();
    fs::write(&dir, "not a folder").unwrap();
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    assert_eq!(fs::read(&file).unwrap(), before);
    fs::remove_file(&dir).unwrap();
    fs::rename(&backup, &dir).unwrap();
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
}

#[test]
fn an_unreadable_seen_item_is_not_reported_again_when_it_recovers() {
    let (w, real) = made("unreadable-seen-item");
    queued(&w, "one", "One.", json!({}));
    queued(&w, "two", "Two.", json!({}));
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    let path = w.q.pairs.root.join("tools/one.json");
    let good = fs::read_to_string(&path).unwrap();
    fs::write(&path, "{").unwrap();
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    fs::write(&path, &good).unwrap();
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
}

#[test]
fn a_new_unreadable_item_is_reported_once_when_its_text_is_good() {
    let (w, real) = made("unreadable-new-item");
    queued(&w, "one", "One.", json!({}));
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    let path = w.q.pairs.root.join("tools/two.json");
    fs::write(&path, "{").unwrap();
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
    put(&w.q, "queued", "tools", "two", "Two.", json!({}), false);
    assert_eq!(LaneQueue(&real.ship.borrow()).new_items(), ["Two."]);
    assert_eq!(
        LaneQueue(&real.ship.borrow()).new_items(),
        Vec::<String>::new()
    );
}

#[test]
fn the_lifted_pick_is_the_first_high_item_and_its_need_goes_first() {
    let (w, real) = made("lifted-pick");
    let ship = real.ship.borrow();
    queued(&w, "other", "Other.", json!({}));
    queued(&w, "here", "Here.", json!({}));
    assert_eq!(lifted(&ship), None);

    queued(&w, "here", "Here.", json!({"priority": "high"}));
    assert_eq!(lifted(&ship).unwrap().name, "here.json");

    queued(&w, "needed", "Needed.", json!({}));
    queued(
        &w,
        "here",
        "Here.",
        json!({"priority": "high", "needs": ["needed"]}),
    );
    assert_eq!(lifted(&ship).unwrap().name, "needed.json");
}

#[test]
fn pause_here_is_the_lanes_own_mark() {
    let (w, real) = made("pause-mark");
    let pause_mark = || LaneQueue(&real.ship.borrow()).pause_mark();
    assert_eq!(pause_mark(), "");
    LaneMark::run(
        &w.q.tools,
        &[
            "tools".to_string(),
            "pause-here".to_string(),
            "First item.".to_string(),
        ],
    )
    .unwrap();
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
    .unwrap();
    assert_eq!(pause_mark().trim(), "");
}

#[test]
fn the_stamp_changes_with_the_program() {
    let (w, _) = made("stamp");
    let program = w.tmp.join("prw-dev");
    fs::write(&program, "one").unwrap();
    let first = Pass::stamp_of(&program);
    assert_eq!(Pass::stamp_of(&program), first);
    fs::write(&program, "a new build").unwrap();
    assert_ne!(Pass::stamp_of(&program), first);
}

fn pass(ship: &Ship) -> Option<Pick> {
    LaneQueue(ship)
        .first_item()
        .filter(|pick| LaneQueue(ship).picture_ready(pick))
}

fn picked(ship: &Ship) -> Option<Pick> {
    while let Some(pick) = LaneQueue(ship).first_item() {
        if LaneQueue(ship).picture_ready(&pick) {
            return Some(pick);
        }
    }
    None
}

fn lifted_picked(ship: &Ship) -> Option<Pick> {
    while let Some(pick) = lifted(ship) {
        if LaneQueue(ship).picture_ready(&pick) {
            return Some(pick);
        }
    }
    None
}

fn draw_line(ship: &Ship, id: &str, brief: &str) -> bool {
    let file = ship.home.join("draws.txt");
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    let _ = writeln!(text, "{id}: {}", brief.lines().next().unwrap_or(""));
    fs::write(&file, text).unwrap();
    true
}

fn with_pictures(name: &str) -> (World, ToolsTree) {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let (w, real) = made(name);
    real.ship.borrow_mut().home = w.tmp.join("home");
    fs::create_dir_all(&real.ship.borrow().home).unwrap();
    real.ship.borrow_mut().draw = draw_line;
    (w, real)
}

#[test]
fn a_missing_picture_holds_its_item_and_the_next_builds() {
    let (w, real) = with_pictures("missing-picture");
    let ship = real.ship.borrow();
    queued(&w, "needs-pic", "Needs picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/needs-pic.md"),
        "Look at ~/.pr-watch-dev/mockups/card/after.png first.\n",
    )
    .unwrap();
    queued(&w, "plain-next", "Plain next.", json!({}));

    let first = picked(&ship).unwrap();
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
    let ship = real.ship.borrow();
    let pic = ship.home.join(".pr-watch-dev/mockups/card/after.png");
    fs::create_dir_all(pic.parent().unwrap()).unwrap();
    fs::write(&pic, "png").unwrap();
    queued(&w, "has-pic", "Has picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/has-pic.md"),
        "Look at ~/.pr-watch-dev/mockups/card/after.png and after.png.\n",
    )
    .unwrap();

    assert_eq!(picked(&ship).unwrap().name, "has-pic.json");
    assert!(prw_dev::queue::pictures::Waits::read(&w.q.tools.join("state")).is_empty());
}

#[test]
fn a_high_pick_with_a_missing_picture_is_held() {
    let (w, real) = with_pictures("high-missing-picture");
    let ship = real.ship.borrow();
    let high = || json!({"priority": "high"});
    queued(&w, "high-one", "High one.", high());
    fs::write(
        w.q.pairs.root.join("items/high-one.md"),
        "Missing ~/.pr-watch-dev/mockups/high/one.png.\n",
    )
    .unwrap();
    queued(&w, "high-two", "High two.", high());
    queued(&w, "plain", "Plain.", json!({}));

    assert_eq!(lifted_picked(&ship).unwrap().name, "high-two.json");
    fs::remove_file(w.q.pairs.root.join("tools/high-two.json")).unwrap();
    assert_eq!(lifted_picked(&ship), None);
    assert_eq!(picked(&ship).unwrap().name, "plain.json");
}

#[test]
fn a_drawn_picture_holds_until_the_yes() {
    let (w, real) = with_pictures("drawn-until-yes");
    let ship = real.ship.borrow();
    queued(&w, "held-pic", "Held picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/held-pic.md"),
        "See ~/.pr-watch-dev/mockups/held/pic.png.\n",
    )
    .unwrap();

    assert_eq!(picked(&ship), None);
    let pic = ship.home.join(".pr-watch-dev/mockups/held/pic.png");
    fs::create_dir_all(pic.parent().unwrap()).unwrap();
    fs::write(&pic, "png").unwrap();
    assert_eq!(picked(&ship), None, "drawn, still waiting for yes");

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
    assert_eq!(picked(&ship).unwrap().name, "held-pic.json");
}

#[test]
fn picture_yes_refuses_a_broken_waits_file_and_changes_nothing() {
    let (w, _real) = with_pictures("broken-pic-waits");
    queued(&w, "held-pic", "Held picture.", json!({}));
    let item_path = w.q.pairs.root.join("items/held-pic.md");
    let before = "See ~/.pr-watch-dev/mockups/held/pic.png.\n";
    fs::write(&item_path, before).unwrap();
    let waits_path = w.q.tools.join("state/picture-waits.json");
    fs::create_dir_all(waits_path.parent().unwrap()).unwrap();
    let broken = [0xff, 0xfe];
    fs::write(&waits_path, broken).unwrap();

    let err = prw_dev::cmds::queuedir::run_on(
        &w.q,
        &["picture-yes".into(), "tools".into(), "held-pic".into()],
    )
    .unwrap_err();
    assert!(err.to_string().contains("picture-waits.json"), "{err}");
    assert_eq!(fs::read(&waits_path).unwrap(), broken);
    assert_eq!(fs::read_to_string(&item_path).unwrap(), before);
}

#[test]
fn the_mockup_agent_starts_once_per_wait() {
    let (w, real) = with_pictures("mockup-once");
    let ship = real.ship.borrow();
    queued(&w, "once-pic", "Once picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/once-pic.md"),
        "See ~/.pr-watch-dev/mockups/once/pic.png.\n",
    )
    .unwrap();

    for _ in 0..3 {
        assert_eq!(picked(&ship), None);
    }
    let draws = fs::read_to_string(ship.home.join("draws.txt")).unwrap();
    assert_eq!(draws.lines().count(), 1, "{draws}");
}

#[test]
fn two_missing_pictures_in_a_row_start_one_mockup_per_pass() {
    let (w, real) = with_pictures("two-missing");
    let ship = real.ship.borrow();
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

    assert_eq!(pass(&ship), None);
    let draws = fs::read_to_string(ship.home.join("draws.txt")).unwrap();
    assert_eq!(draws.lines().count(), 1, "one mockup per pass: {draws}");
    assert!(draws.starts_with("pic-one:"), "{draws}");

    assert_eq!(pass(&ship), None);
    assert_eq!(
        fs::read_to_string(ship.home.join("draws.txt"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    assert_eq!(pass(&ship).unwrap().name, "plain.json");
}

#[test]
fn a_mockup_session_that_ended_with_no_picture_is_said_once() {
    let (w, real) = with_pictures("ended-no-picture");
    let ship = real.ship.borrow();
    queued(&w, "lost-pic", "Lost picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/lost-pic.md"),
        "See ~/.pr-watch-dev/mockups/lost/pic.png.\n",
    )
    .unwrap();
    assert_eq!(picked(&ship), None);
    let state = w.q.tools.join("state");
    assert!(prw_dev::queue::pictures::Waits::read(&state)["lost-pic"].agent);

    fs::write(
        prw_dev::queue::pictures::Waits::end_file(&state, "lost-pic"),
        "{}",
    )
    .unwrap();
    assert_eq!(picked(&ship), None);
    assert!(!prw_dev::queue::pictures::Waits::read(&state)["lost-pic"].agent);
    assert_eq!(picked(&ship), None);
    let said = log(&w.q)
        .matches("the mockup agent ended and ~/.pr-watch-dev/mockups/lost/pic.png is still missing")
        .count();
    assert_eq!(said, 1, "{}", log(&w.q));
}

#[test]
fn pause_here_on_a_held_item_stops_the_items_under_it() {
    let (w, real) = with_pictures("pause-held");
    let ship = real.ship.borrow();
    queued(&w, "held-pic", "Held picture.", json!({}));
    fs::write(
        w.q.pairs.root.join("items/held-pic.md"),
        "See ~/.pr-watch-dev/mockups/pause/pic.png.\n",
    )
    .unwrap();
    queued(&w, "under-pause", "Under pause.", json!({}));

    assert_eq!(picked(&ship).unwrap().name, "under-pause.json");
    LaneMark::run(
        &w.q.tools,
        &[
            "tools".to_string(),
            "pause-here".to_string(),
            "held-pic".to_string(),
        ],
    )
    .unwrap();
    assert_eq!(LaneQueue(&ship).first_item().unwrap().name, "held-pic.json");
}

#[test]
fn a_tools_worker_two_claims_as_two_and_builds_in_its_own_folder() {
    let w = ready("tools-worker-two");
    std::env::set_var("LANE", "tools");
    std::env::set_var("WORKER", "2");
    std::env::set_var("PR_WATCH_WORK", w.tmp.join("work"));
    let mut real = ToolsReal::at(&w.q.tools);
    std::env::remove_var("LANE");
    std::env::remove_var("WORKER");
    std::env::remove_var("PR_WATCH_WORK");
    let state = DevHome::of(&w.q.tools).join("state");

    assert!(ToolsWorld::claim(&mut real, "First item."));
    let claims: Value =
        serde_json::from_str(&fs::read_to_string(state.join("workers-tools.json")).unwrap())
            .unwrap();
    assert_eq!(claims, json!({"2": ["First item."]}));

    ToolsWorld::flight(&mut real, &["build", "--item", "First item."]);
    assert!(state.join("standing-tools2.json").exists());
    assert!(!state.join("standing-tools.json").exists());

    assert!(ToolsWorld::fresh_tree(&mut real, BRANCH));
    assert!(w.tmp.join("work/tools-2/.git").exists());
    assert!(!w.tmp.join("work/tools").exists());
    assert!(!w.tmp.join("work/dev-2").exists());
}

#[test]
fn a_tools_lane_worker_two_gets_its_own_tools_folders() {
    let lane = Lane::of("tools", "2", "", "");
    assert_eq!(
        (
            lane.worker,
            lane.dev.as_str(),
            lane.fix.as_str(),
            lane.marks.as_str()
        ),
        (2, "tools-2", "tools-2-fix", "tools2")
    );
    let first = Lane::of("tools", "1", "", "");
    assert_eq!(
        (
            first.worker,
            first.dev.as_str(),
            first.fix.as_str(),
            first.marks.as_str()
        ),
        (1, "tools", "tools-fix", "tools")
    );
}

#[test]
fn a_tools_lane_shipped_mark_leaves_the_app_lanes_marks_alone() {
    use prw_dev::ship::release::ShipRelease as _;
    use prw_dev::ship::world::Real as ShipReal;

    let w = ready("tools-marks-own");
    let app_mark = DevHome::of(&w.q.tools).join("state/lane-app.json");
    let tools_mark = DevHome::of(&w.q.tools).join("state/lane-tools.json");
    fs::create_dir_all(app_mark.parent().unwrap()).unwrap();
    fs::write(&app_mark, "{\"shipped\":\"oldapp0\"}\n").unwrap();

    let ship = ShipReal::on(w.q, Lane::of("tools", "1", "", ""));
    ship.shipped("tools01");

    assert_eq!(
        fs::read_to_string(&app_mark).unwrap(),
        "{\"shipped\":\"oldapp0\"}\n"
    );
    assert!(fs::read_to_string(&tools_mark).unwrap().contains("tools01"));
}

#[test]
fn a_real_claim_over_an_unwritable_file_says_why_once() {
    let w = ready("tools-unsaved-claim");
    let mut real = ToolsReal::at(&w.q.tools);
    let claims = DevHome::of(&w.q.tools).join("state/workers-tools.json");
    fs::remove_file(&claims).unwrap();
    fs::create_dir_all(&claims).unwrap();

    let first = real.claim_once("First item.");
    let second = real.claim_once("First item.");
    assert_eq!(
        first,
        prw_dev::loops::workers::Claimed::Unsaved { sleep: true }
    );
    assert_eq!(second, first);
    assert_eq!(
        log(&w.q).matches("could not be saved").count(),
        1,
        "{}",
        log(&w.q)
    );
}

#[test]
fn a_tools_item_lands_for_real_through_the_common_ship() {
    use prw_dev::ship::shipped::Shipped;
    use prw_dev::ship::shipping::Shipping;
    use prw_dev::ship::trainworld::TrainReal;

    let (w, tree) = made("tools-lands-real");
    queueworld::passes_dev_checks(&w.clone);
    queued(&w, "first", "First item.", json!({}));
    assert!(tree.fresh_tree(BRANCH));
    tree.flight(&[
        "build",
        "--item",
        "First item.",
        "--branch",
        BRANCH,
        "--by",
        "runner",
    ]);
    let wt = tree.tree();
    fs::write(wt.join("dev/notes.txt"), "built\n").unwrap();
    git(&wt, &["add", "dev/notes.txt"]);
    git(&wt, &["commit", "-q", "-m", "First item."]);
    let sha = tree.head(&tree.wt());

    let landed = {
        let ship = tree.ship.borrow();
        let lane = ship.lane.clone();
        Shipping::new(&*ship, &*ship, &*ship, &*ship, &*ship, &*ship).ship_with_train(
            &TrainReal::of(&ship),
            &lane,
            &sha,
            "First item.",
        )
    };
    assert_eq!(landed, Shipped::Shipped);

    tree.finish_land(BRANCH, true);
    assert!(!wt.exists(), "worktree is gone");
    assert!(!tree.branch_exists(BRANCH), "branch is gone");
    assert!(
        git(&w.origin, &["log", "-1", "--format=%s", "main"]).contains("First item."),
        "main has the commit"
    );
    assert!(
        git(&w.clone, &["log", "-1", "--format=%s", "HEAD"]).contains("First item."),
        "clone took main"
    );
    assert_eq!(queueworld::files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(queueworld::last(&w), "shipped: First item.");
}

#[test]
fn unpushed_parks_the_tools_build_under_refs_parked_and_clears_tree() {
    let (w, tree) = made("tools-unpushed-park");
    queued(&w, "first", "First item.", json!({}));
    assert!(tree.fresh_tree(BRANCH));
    let wt = tree.tree();
    fs::write(wt.join("dev/notes.txt"), "unpushed\n").unwrap();
    git(&wt, &["add", "dev/notes.txt"]);
    git(&wt, &["commit", "-q", "-m", "First item."]);
    let sha = tree.head(&tree.wt());

    let shipping = DevHome::of(&w.q.tools).join("state/shipping-tools.json");
    fs::write(&shipping, "{}").unwrap();
    assert!(tree.park_unpushed(&sha, "First item."));
    assert!(!shipping.exists(), "shipping-tools.json cleared on park");
    assert!(
        !tree.park_unpushed(&sha, "No such item."),
        "missing item returns false"
    );
    tree.finish_land(BRANCH, false);

    assert!(!wt.exists(), "worktree is gone");
    assert!(!tree.branch_exists(BRANCH), "branch is gone");
    assert_eq!(queueworld::files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(queueworld::files(&w.q, "parked/tools"), ["first.json"]);
    assert_eq!(git(&w.clone, &["rev-parse", "refs/parked/first-item"]), sha);
}

#[test]
fn part_subject_sets_part_title_and_first_body_line() {
    let md = "**First item: more** *(S · bug)* Built in 4 parts.\nPart 1 built 2026-11-03: a.\nPart 2 built 2026-11-04: the second thing. Then more.\n";
    let msg = PartSubject::part_message("First item: more\n\nBody line.", md).unwrap();
    assert_eq!(
        msg,
        "First item, part 2: the second thing\n\nPart 2 of 4.\n\nBody line."
    );
}

#[test]
fn finish_land_keeps_branch_when_keep_left_commits_uncommitted_work() {
    let (_w, tree) = made("tools-finish-land-keeps-dirty");
    assert!(tree.fresh_tree(BRANCH));
    let wt = tree.tree();
    fs::write(wt.join("dev/notes.txt"), "committed\n").unwrap();
    git(&wt, &["add", "dev/notes.txt"]);
    git(&wt, &["commit", "-q", "-m", "First item."]);
    fs::write(wt.join("dev/unsaved.txt"), "left behind\n").unwrap();

    tree.finish_land(BRANCH, false);

    assert!(!wt.exists(), "worktree is gone");
    assert!(
        tree.branch_exists(BRANCH),
        "branch stays because keep_left committed uncommitted work onto it"
    );
    let shown = git(
        &tree.ship.borrow().q.branch.repo,
        &["show", &format!("{BRANCH}:dev/unsaved.txt")],
    );
    assert_eq!(shown, "left behind");
}

#[test]
fn unready_rejects_zero_commits_and_dirty_worktree() {
    let (_w, tree) = made("tools-unready-checks");
    assert!(tree.fresh_tree(BRANCH));
    let wt = tree.tree();
    assert!(
        tree.unready(BRANCH)
            .is_some_and(|why| why.contains("nothing was committed")),
        "0 commits is unready"
    );

    fs::write(wt.join("dev/notes.txt"), "committed\n").unwrap();
    git(&wt, &["add", "dev/notes.txt"]);
    git(&wt, &["commit", "-q", "-m", "First item."]);
    assert_eq!(tree.unready(BRANCH), None, "clean commit is ready");

    fs::write(wt.join("dev/dirty.txt"), "unsaved\n").unwrap();
    assert!(
        tree.unready(BRANCH)
            .is_some_and(|why| why.contains("uncommitted")),
        "dirty worktree is unready"
    );
}
