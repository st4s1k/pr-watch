use crate::clonekit::{write, CloneKit};
use crate::queueworld;
use prw_dev::cmds::files;
use prw_dev::cmds::queuedir;
use prw_dev::loops::build::git::Git as _;
use prw_dev::loops::build::queue::{BuildQueue as _, QueueListed as _};
use prw_dev::loops::build::sessions::Sessions as _;
use prw_dev::loops::build::ship::{BuildShip as _, ParkedBuilds as _};
use prw_dev::loops::build::BuildLoop;
use prw_dev::loops::buildworld::Real;
use prw_dev::loops::cmd::LoopCmd;
use prw_dev::loops::passworld::{LoopEnd, PassWorld};
use prw_dev::loops::shipbeside::How;
use prw_dev::queue::partfiles::PartFiles;
use prw_dev::queue::Queue;
use prw_dev::ship::freeze::Freeze;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::notes::Notes;
use prw_dev::ship::queue::ShipQueue as _;
use prw_dev::ship::world::Real as Ship;
use queueworld::{git, identity, json_of, log, put, queue_of, ready, world, World};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn stand_in(dir: &Path, plan: &str) -> How {
    let (calls, go) = (
        dir.join("ship-calls").display().to_string(),
        dir.join("go").display().to_string(),
    );
    let body = format!(
        "echo \"$1 $2\" >> '{calls}'\nstep=$(echo '{plan}' | cut -d, -f\"$(wc -l < '{calls}' | tr -d ' ')\")\ncase \"$step\" in\n  fail) echo 'Error: boom' >&2; exit 1 ;;\n  wrong) exit 2 ;;\n  args) echo \"$LANE $2 $4\" > \"$3\" ;;\n  wait) while [ ! -f '{go}' ]; do sleep 0.1; done; echo shipped > \"$3\" ;;\n  *) echo \"$step\" > \"$3\" ;;\nesac\n"
    );
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("ship.sh"), body).unwrap();
    How {
        program: "/bin/sh".into(),
        words: vec![dir.join("ship.sh").display().to_string()],
        again: 0,
        lane: "queue".into(),
    }
}

fn real_of(w: &World, lane: &str, worker: &str) -> Real {
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of(lane, worker, "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    Real::on(ship, stand_in(&w.tmp, "wait"))
}

fn made(name: &str, lane: &str) -> (World, Real) {
    let w = ready(name);
    let real = real_of(&w, lane, "");
    (w, real)
}

fn made_on_queue_remote(name: &str) -> (World, Real) {
    let w = world(name);
    let bare = w.tmp.join("queue.git");
    git(
        &w.tmp,
        &["init", "-q", "--bare", "-b", "queue", "queue.git"],
    );
    git(
        &w.clone,
        &["remote", "add", "queue", bare.to_str().unwrap()],
    );
    assert!(w.q.branch.ensure());
    let real = real_of(&w, "", "");
    (w, real)
}

fn titles(real: &mut Real, sha: &str) -> Vec<String> {
    let mut titles: Vec<String> = real
        .work_at(sha)
        .into_iter()
        .map(|pick| pick.title)
        .collect();
    titles.sort();
    titles
}

fn commit(w: &World, subject: &str) -> String {
    git(&w.clone, &["commit", "-q", "--allow-empty", "-m", subject]);
    git(&w.clone, &["rev-parse", "HEAD"])
}

#[test]
fn the_item_being_shipped_is_hidden_from_the_next_pick() {
    let (w, mut real) = made("shipping-hidden", "");
    let long = "The title column (32 px), not 14 px.";
    put(&w.q, "queued", "app", "long", long, json!({}), true);
    put(
        &w.q,
        "queued",
        "app",
        "other",
        "Other one.",
        json!({}),
        true,
    );
    let main = git(&w.clone, &["rev-parse", "origin/main"]);
    let sha = commit(&w, "The title column");
    assert_eq!(titles(&mut real, &sha), ["Other one.", long]);
    real.ship(&sha, long, false);
    assert_eq!(titles(&mut real, &sha), ["Other one."]);
    fs::write(w.tmp.join("go"), "").unwrap();
    assert_eq!(real.shipped(), "shipped");
    assert_eq!(titles(&mut real, &sha), ["Other one.", long]);
    fs::remove_file(w.tmp.join("go")).unwrap();

    let first = commit(&w, "Other one.");
    assert_eq!(
        titles(&mut real, &first),
        [long],
        "an in-flight commit's item is left out"
    );
    real.ship(&first, "", false);
    assert_eq!(titles(&mut real, &main), [long]);
    fs::write(w.tmp.join("go"), "").unwrap();
    assert_eq!(real.shipped(), "shipped");
    let pick = real
        .work_at(&main)
        .into_iter()
        .find(|pick| pick.title == "Other one.")
        .unwrap();
    assert_eq!(
        (pick.name.as_str(), pick.size.as_str()),
        ("other.json", "S")
    );
    assert!(
        pick.text.starts_with("**Other one.** *(S · bug)*")
            && pick.text.contains("Words of Other one."),
        "{}",
        pick.text
    );
}

#[test]
fn an_item_whose_need_is_not_done_is_left_out() {
    let (w, mut real) = made("unmet-need", "");
    put(
        &w.q,
        "queued",
        "app",
        "later-one",
        "Later one.",
        json!({"needs": ["first-one"]}),
        true,
    );
    put(
        &w.q,
        "queued",
        "app",
        "first-one",
        "First one.",
        json!({"size": "M"}),
        true,
    );
    put(
        &w.q,
        "queued",
        "app",
        "plain",
        "Plain one.",
        json!({"size": "M"}),
        true,
    );
    let sha = commit(&w, "a commit");
    assert_eq!(titles(&mut real, &sha), ["First one.", "Plain one."]);
    queuedir::run_on(
        &w.q,
        &["done", "app", "first-one", queueworld::LANDED].map(String::from),
    )
    .unwrap();
    assert_eq!(titles(&mut real, &sha), ["Later one.", "Plain one."]);
}

#[test]
fn the_real_queue_lists_two_items_with_one_title_and_knows_what_it_could_not_read() {
    let (w, real) = made("listed", "bugs");
    for id in ["one", "two"] {
        put(&w.q, "queued", "bugs", id, "One thing.", json!({}), true);
    }
    assert_eq!(real.item_text("One thing."), "");
    assert_eq!(real.listed("One thing."), Some(true));
    assert_eq!(real.listed("Gone."), Some(false));
    fs::write(w.q.pairs.root.join("bugs/bad.json"), "{").unwrap();
    assert_eq!(real.listed("Gone."), None);
}

#[test]
fn a_parts_old_file_is_taken_away_and_leftovers_go_on_a_branch() {
    let (w, real) = made("part-path", "bugs");
    let part = real.part_path("A part item.", 1);
    assert!(
        part.ends_with("/state/items/bugs-a-part-item.part-1.item"),
        "{part}"
    );
    fs::write(&part, "left by an earlier build\n").unwrap();
    assert_eq!(real.part_path("A part item.", 1), part);
    assert!(
        Path::new(&part).exists(),
        "a review's fix session keeps what the build wrote"
    );
    real.drop_part("A part item.", 1);
    assert!(
        !Path::new(&part).exists(),
        "an earlier build's file must not mark this one's ship"
    );

    real.dev_tree();
    let dev = w.tmp.join("work/bugs");
    assert_eq!(real.dev(), dev.display().to_string());
    real.keep();
    fs::write(dev.join("part5.txt"), "left = 1\n").unwrap();
    real.keep();
    let branch = git(
        &dev,
        &["branch", "--list", "stopped/*", "--format=%(refname:short)"],
    );
    assert!(branch.starts_with("stopped/bugs-"), "{branch}");
    assert!(
        log(&w.q).contains(&format!(
            "[bugs] kept what bugs had uncommitted: branch {branch}\n"
        )),
        "{}",
        log(&w.q)
    );
    assert_eq!(log(&w.q).matches("kept what").count(), 1);
    assert_eq!(git(&dev, &["status", "--porcelain"]), "");
    assert_eq!(
        real.plan_file("first"),
        w.q.tools
            .join("state/plans/bugs-first.md")
            .display()
            .to_string()
    );
}

#[test]
fn a_cut_off_builds_unsaved_work_goes_on_a_branch_and_not_in_the_stash() {
    let (w, real) = made("cut-off-unsaved", "bugs");
    real.dev_tree();
    let dev = w.tmp.join("work/bugs");
    let head = git(&dev, &["rev-parse", "HEAD"]);
    let tracked = git(&dev, &["ls-files"]).lines().next().unwrap().to_string();
    fs::write(dev.join("half.txt"), "half = 1\n").unwrap();
    fs::write(dev.join(&tracked), "changed by the cut-off build\n").unwrap();

    real.set_aside(&head);

    assert_eq!(git(&dev, &["stash", "list"]), "");
    let branch = git(
        &dev,
        &["branch", "--list", "stopped/*", "--format=%(refname:short)"],
    );
    assert!(branch.starts_with("stopped/bugs-"), "{branch}");
    assert_eq!(branch.lines().count(), 1, "{branch}");
    let stat = git(&dev, &["show", "--stat", "--format=", &branch]);
    assert!(stat.contains("half.txt"), "{stat}");
    assert!(stat.contains(&tracked), "{stat}");
    assert_eq!(
        log(&w.q)
            .matches("kept what bugs had uncommitted: branch stopped/bugs-")
            .count(),
        1,
        "{}",
        log(&w.q)
    );
    assert_eq!(git(&dev, &["status", "--porcelain"]), "");
    assert_eq!(git(&dev, &["rev-parse", "HEAD"]), head);
}

#[test]
fn a_cut_off_builds_work_that_cannot_be_kept_stays_where_it_is() {
    let (w, real) = made("cut-off-unkept", "bugs");
    real.dev_tree();
    let dev = w.tmp.join("work/bugs");
    let base = git(&dev, &["rev-parse", "HEAD"]);
    git(
        &dev,
        &["commit", "-q", "--allow-empty", "-m", "Past the base"],
    );
    let head = git(&dev, &["rev-parse", "HEAD"]);
    git(&dev, &["branch", "stopped"]);
    fs::write(dev.join("half.txt"), "half = 1\n").unwrap();

    real.set_aside(&base);

    assert_eq!(git(&dev, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        fs::read_to_string(dev.join("half.txt")).unwrap(),
        "half = 1\n"
    );
    let log = log(&w.q);
    assert!(
        log.contains("could not keep what bugs had uncommitted ("),
        "{log}"
    );
    assert!(log.contains("): the folder stays where it is\n"), "{log}");
    assert!(!log.contains("kept what bugs"), "{log}");
}

#[test]
fn a_cut_off_build_with_a_clean_folder_makes_no_branch() {
    let (w, real) = made("cut-off-clean", "bugs");
    real.dev_tree();
    let dev = w.tmp.join("work/bugs");
    let head = git(&dev, &["rev-parse", "HEAD"]);

    real.set_aside(&head);

    assert_eq!(
        git(
            &dev,
            &["branch", "--list", "stopped/*", "--format=%(refname:short)"]
        ),
        ""
    );
    assert_eq!(git(&dev, &["stash", "list"]), "");
    assert!(!log(&w.q).contains("kept what"), "{}", log(&w.q));
    assert_eq!(git(&dev, &["rev-parse", "HEAD"]), head);
}

#[test]
fn the_feature_runner_counts_the_bugs_on_origin_for_the_board() {
    let (w, real) = made("bugs-count", "");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    put(&w.q, "queued", "bugs", "bug-b", "Bug B.", json!({}), true);
    put(&w.q, "queued", "app", "feat", "Feat.", json!({}), true);
    assert_eq!(real.bugs_queued(), Some(2));
    let list = fs::read_to_string(w.q.tools.join("state/lane-bugs.json")).unwrap();
    assert!(
        list.contains("bug-a") && list.contains("bug-b"),
        "the first count keeps the list: {list}"
    );
    put(&w.q, "queued", "bugs", "bug-c", "Bug C.", json!({}), true);
    assert_eq!(
        real.bugs_queued(),
        Some(2),
        "a bug queued after the list does not count"
    );
    let mark = w.q.tools.join("state/.queue-bugs-wait");
    real.mark_bugs(2);
    assert_eq!(fs::read_to_string(&mark).unwrap(), "2\n");
    real.mark_bugs(0);
    assert!(!mark.exists());
    assert_eq!(real_of(&w, "bugs", "").bugs_queued(), Some(0));
}

#[test]
fn the_feature_runner_counts_the_bugs_on_the_queue_remote() {
    let (w, real) = made_on_queue_remote("bugs-count-remote");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    put(&w.q, "queued", "bugs", "bug-b", "Bug B.", json!({}), true);
    assert_eq!(git(&w.origin, &["branch", "--list", "queue"]), "");
    assert_eq!(real.bugs_queued(), Some(2));
    let list = fs::read_to_string(w.q.tools.join("state/lane-bugs.json")).unwrap();
    let list: Value = serde_json::from_str(&list).unwrap();
    assert_eq!(list["freeze"], json!(["bug-a", "bug-b"]));
}

#[test]
fn a_bugs_lane_with_no_branch_to_read_is_unread_not_empty() {
    let (w, real) = made("bugs-unread", "");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    assert_eq!(real.bugs_queued(), Some(1));
    git(&w.origin, &["update-ref", "-d", "refs/heads/queue"]);
    git(&w.clone, &["update-ref", "-d", "refs/remotes/origin/queue"]);
    assert_eq!(real.bugs_queued(), None);
    assert_eq!(real_of(&w, "bugs", "").bugs_queued(), Some(0));
}

#[test]
fn a_queue_remote_that_is_gone_leaves_the_bugs_lane_unread() {
    let (w, real) = made("bugs-remote-gone", "");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    assert_eq!(real.bugs_queued(), Some(1));
    fs::rename(&w.origin, w.tmp.join("moved-away")).unwrap();
    let ship = real.ship.borrow();
    assert_eq!(ship.queued_now("bugs"), None);
    assert_eq!(
        Freeze::hold(&*ship, &*ship, &*ship, true).as_deref(),
        Some("  release waits: the bugs lane could not be read")
    );
}

#[test]
fn bugs_paused_by_hand_do_not_hold_the_feature_runner() {
    let (w, real) = made("bugs-paused", "");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    put(&w.q, "queued", "bugs", "bug-b", "Bug B.", json!({}), true);
    let state = w.q.tools.join("state");
    let holds = |text: &str| fs::write(state.join("holds.json"), text).unwrap();
    assert_eq!(real.bugs_queued(), Some(2));

    holds(r#"{"paused": {"bugs": "x"}}"#);
    assert_eq!(real.bugs_queued(), Some(0), "the lane is paused");
    holds(r#"{"paused": {"all": "x"}}"#);
    assert_eq!(real.bugs_queued(), Some(0), "every lane is paused");
    holds(r#"{"paused": {"tests": "x"}}"#);
    assert_eq!(real.bugs_queued(), Some(2), "another lane is paused");

    files::update_record(&state.join("lane-bugs.json"), |record| {
        record.insert("pause-here".into(), "bug-b".into());
    })
    .unwrap();
    assert_eq!(real.bugs_queued(), Some(1), "the mark is on the second bug");
}

#[test]
fn a_bugs_needs_are_read_on_the_queue_remote() {
    let (w, real) = made_on_queue_remote("bugs-need-remote");
    put(&w.q, "queued", "app", "feat", "Feat.", json!({}), true);
    let needs = json!({"needs": ["feat"]});
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", needs, true);
    assert_eq!(real.bugs_queued(), Some(0));
    let (w, real) = made_on_queue_remote("bugs-no-need-remote");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    assert_eq!(real.bugs_queued(), Some(1));
}

#[test]
fn the_tests_lane_is_fetched_from_the_queue_remote() {
    let (w, real) = made_on_queue_remote("tests-lane-remote");
    put(&w.q, "queued", "tests", "red-a", "Red A.", json!({}), true);
    let queued = || real.ship.borrow().queued_now("tests");
    assert_eq!(queued(), Some(vec!["red-a".to_string()]));

    let other = w.tmp.join("other");
    git(&w.tmp, &["clone", "-q", "queue.git", "other"]);
    identity(&other);
    fs::write(other.join("tests/red-b.json"), "{}\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "added: red-b"]);
    git(&other, &["push", "-q", "origin", "queue"]);
    assert_eq!(
        queued(),
        Some(vec!["red-a".to_string(), "red-b".to_string()])
    );
}

#[test]
fn the_bugs_wait_mark_is_replaced_whole() {
    let (w, real) = made("bugs-mark-whole", "");
    let mark = w.q.tools.join("state/.queue-bugs-wait");
    real.mark_bugs(2);
    let old = crate::common::second_name(&mark);
    real.mark_bugs(3);
    assert_eq!(fs::read_to_string(&old).unwrap(), "2\n");
    assert_eq!(fs::read_to_string(&mark).unwrap(), "3\n");
}

#[test]
fn the_lanes_seen_list_is_replaced_whole() {
    let (w, real) = made("queue-seen-whole", "refactor");
    let file = w.q.tools.join("state/queue-seen-refactor.json");
    put(&w.q, "queued", "refactor", "one", "One.", json!({}), true);
    real.new_items();
    let old = crate::common::second_name(&file);
    put(&w.q, "queued", "refactor", "two", "Two.", json!({}), true);
    real.new_items();
    let names = |path: &Path| -> Vec<String> {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };
    let (before, after) = (names(&old), names(&file));
    assert!(
        before.len() == 1 && before[0].contains("one"),
        "the second name keeps the first list: {before:?}"
    );
    assert!(
        after.len() == 2 && after.iter().any(|name| name.contains("two")),
        "the file holds the new list: {after:?}"
    );
}

#[test]
fn a_bug_that_needs_an_app_item_does_not_hold_the_feature_runner() {
    let (w, real) = made("bugs-need-app", "");
    put(&w.q, "queued", "app", "feat", "Feat.", json!({}), true);
    put(
        &w.q,
        "queued",
        "bugs",
        "bug-a",
        "Bug A.",
        json!({"needs": ["feat"]}),
        true,
    );
    assert_eq!(real.bugs_queued(), Some(0));
    let (w, real) = made("bugs-no-need", "");
    put(&w.q, "queued", "bugs", "bug-a", "Bug A.", json!({}), true);
    assert_eq!(real.bugs_queued(), Some(1));
}

#[test]
fn bugs_that_need_an_app_item_all_the_way_down_do_not_hold_the_feature_runner() {
    let (w, real) = made("bugs-need-app-chain", "");
    put(&w.q, "queued", "app", "feat", "Feat.", json!({}), true);
    put(&w.q, "queued", "app", "card", "Card.", json!({}), true);
    put(
        &w.q,
        "queued",
        "bugs",
        "bug-a",
        "Bug A.",
        json!({"needs": ["feat"]}),
        true,
    );
    put(
        &w.q,
        "queued",
        "bugs",
        "bug-b",
        "Bug B.",
        json!({"needs": ["bug-a"]}),
        true,
    );
    put(
        &w.q,
        "queued",
        "bugs",
        "bug-c",
        "Bug C.",
        json!({"needs": ["bug-a", "feat"]}),
        true,
    );
    put(
        &w.q,
        "queued",
        "bugs",
        "bug-d",
        "Bug D.",
        json!({"needs": ["bug-b", "bug-c"]}),
        true,
    );
    put(
        &w.q,
        "queued",
        "bugs",
        "bug-e",
        "Bug E.",
        json!({"needs": ["card#3"]}),
        true,
    );
    put(&w.q, "queued", "bugs", "bug-f", "Bug F.", json!({}), true);
    assert_eq!(real.bugs_queued(), Some(1));
}

#[test]
fn a_bug_whose_needed_part_of_an_app_item_is_built_holds_the_feature_runner() {
    let (w, real) = made("bugs-need-built-part", "");
    put(&w.q, "queued", "app", "card", "Card.", json!({}), false);
    let words = w.q.pairs.root.join("items/card.md");
    fs::write(words, "Built in 2 parts.\nPart 1 built.\n").unwrap();
    for (id, need) in [("bug-a", "card#1"), ("bug-b", "card#2")] {
        let needs = json!({"needs": [need]});
        put(&w.q, "queued", "bugs", id, "Bug.", needs, true);
    }
    assert_eq!(real.bugs_queued(), Some(1), "only bug-a can be built now");
}

#[test]
fn the_loops_own_queue_moves_are_the_runners() {
    let (w, real) = made("runner-moves", "refactor");
    put(
        &w.q,
        "queued",
        "refactor",
        "old-one",
        "Old one.",
        json!({}),
        true,
    );
    assert_eq!(real.new_items(), Vec::<String>::new());

    real.drop_item("Old one.", "passes on main abc1234: done, no session");
    assert!(!w.q.pairs.root.join("refactor/old-one.json").exists());
    let said = log(&w.q);
    assert!(
        said.lines().any(|line| line.contains("Old one.")
            && line.contains("passes on main abc1234")
            && line.ends_with("by the runner")),
        "{said}"
    );
    real.drop_item("No such one.", "why");
    assert!(
        log(&w.q).contains("[refactor]   queuedir drop: no refactor item 'No such one.'\n"),
        "{}",
        log(&w.q)
    );
    assert!(std::env::var_os("QUEUE_BY").is_none());
}

#[test]
fn a_loop_that_fails_waits_for_its_ship_then_says_it_stops() {
    let w = ready("loop-fails");
    let waited = std::cell::Cell::new(false);
    assert_eq!(
        LoopCmd::exit_of(
            &w.q.tools,
            || panic!("no worktree\n  at somewhere"),
            || waited.set(true)
        ),
        1
    );
    assert!(
        waited.get() && log(&w.q).ends_with("stopping: the loop failed in prw-dev (no worktree)\n"),
        "{}",
        log(&w.q)
    );
    assert_eq!(
        LoopCmd::exit_of(
            &w.q.tools,
            || LoopEnd::Stopped,
            || panic!("no panic, no wait")
        ),
        0
    );
    assert_eq!(LoopCmd::exit_of(&w.q.tools, || LoopEnd::Stopping, || {}), 1);
}

fn shipped_as(name: &str, plan: &str, program: Option<&str>) -> (String, Vec<String>) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("shipbeside-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut how = stand_in(&dir, plan);
    if let Some(program) = program {
        how.program = program.into();
    }
    let said = RefCell::new(vec![]);
    let answer = how.ship_beside(
        &|line| said.borrow_mut().push(line.to_string()),
        "sha1",
        "First item.",
        false,
    );
    let _ = fs::remove_dir_all(&dir);
    (answer, said.into_inner())
}

#[test]
fn a_ship_beside_gives_its_answer() {
    assert_eq!(
        shipped_as("answer", "parked", None),
        ("parked".to_string(), vec![])
    );
    assert_eq!(
        shipped_as("args", "args", None),
        ("queue sha1 First item.".to_string(), vec![]),
        "the app lane names itself too"
    );
    let ship = |lane: &str| {
        let q = Queue::at(Path::new("/t/dev"));
        How::own(&Ship::on(q, Lane::of(lane, "", "", ""))).lane
    };
    assert_eq!([ship(""), ship("bugs")], ["queue", "bugs"]);
    assert_eq!(Lane::of("queue", "", "", "").env, "");
}

#[test]
fn a_ship_that_fails_before_an_answer_is_said_once_and_started_again() {
    let (answer, said) = shipped_as("fails", "fail,fail,shipped", None);
    assert_eq!(answer, "shipped");
    assert_eq!(said, ["  ship failed (1): Error: boom"]);
}

#[test]
fn a_wrong_call_is_not_started_again_and_no_program_gives_no_answer() {
    assert_eq!(
        shipped_as("wrong", "wrong,shipped", None),
        (String::new(), vec![])
    );
    assert_eq!(
        shipped_as("nowhere", "shipped", Some("/nowhere/prw-dev")),
        (
            String::new(),
            vec!["  ship: no program at /nowhere/prw-dev any more".to_string()]
        )
    );
}

#[test]
fn a_retry_alone_puts_the_item_back_at_the_top_under_the_ship_lock() {
    let (w, real) = made("retry-alone", "testfix");
    put(
        &w.q,
        "queued",
        "tests",
        "a-test",
        "A test.",
        json!({}),
        true,
    );
    put(
        &w.q,
        "queued",
        "tests",
        "b-test",
        "B test.",
        json!({}),
        true,
    );
    assert!(real.retry_alone("B test.", "its batch build made no commit for it"));
    assert_eq!(
        json_of(&w.q, "tests/b-test.json")["retry"],
        "its batch build made no commit for it"
    );
    assert_eq!(
        real.first_lifted().unwrap().title,
        "B test.",
        "the retried item is high: the loop takes it first"
    );
    assert!(log(&w.q).contains("[testfix]   retry alone \"B test.\": its batch build made no commit for it (top of the queue, built alone next)\n"), "{}", log(&w.q));
    assert!(
        git(&w.origin, &["log", "-1", "--format=%s %an", "queue"]).contains("retry alone: B test."),
        "the queue's own commit is on origin"
    );
    assert_eq!(
        real.last_shipped(),
        git(&w.clone, &["rev-parse", "origin/main"])
    );
    assert!(!real.retry_alone("No such test.", "why"));
    assert!(
        log(&w.q).contains("[testfix]   retry: no queue item matches \"No such test.\"\n"),
        "{}",
        log(&w.q)
    );
    assert!(
        !w.q.tools.join("state/.ship.lock").exists(),
        "the ship lock is let go on every way out"
    );
    assert!(
        std::env::var_os("QUEUE_BY").is_none(),
        "the runner's name in the queue's lines is for its own moves alone"
    );
}

#[test]
fn three_workers_of_a_lane_never_take_the_same_item() {
    let w = ready("three-workers");
    fs::write(
        w.q.tools.join("state/sessions.json"),
        r#"{"bugs": {"workers": 3}}"#,
    )
    .unwrap();
    let mut one = real_of(&w, "bugs", "");
    let mut two = real_of(&w, "bugs", "2");
    let mut three = real_of(&w, "bugs", "3");
    put(&w.q, "queued", "bugs", "a-one", "A one.", json!({}), true);
    put(&w.q, "queued", "bugs", "b-one", "B one.", json!({}), true);
    put(&w.q, "queued", "bugs", "c-one", "C one.", json!({}), true);
    let main = git(&w.clone, &["rev-parse", "origin/main"]);
    let claims = || -> Value {
        serde_json::from_str(
            &fs::read_to_string(w.q.tools.join("state/workers-bugs.json")).unwrap(),
        )
        .unwrap()
    };
    assert_eq!(claims(), json!({"1": [], "2": [], "3": []}));
    assert!(
        one.claim("A one.")
            && !two.claim("A one.")
            && two.claim("B one.")
            && !three.claim("B one.")
            && three.claim("C one.")
    );
    assert_eq!(
        claims(),
        json!({"1": ["A one."], "2": ["B one."], "3": ["C one."]})
    );
    let mine = |r: &mut Real| titles(r, &main);
    assert_eq!(
        (mine(&mut one), mine(&mut two), mine(&mut three)),
        (
            vec!["A one.".to_string()],
            vec!["B one.".to_string()],
            vec!["C one.".to_string()]
        )
    );

    let sha = commit(&w, "A one, built");
    one.ship(&sha, "A one.", false);
    assert!(!two.claim("A one.") && !one.claim("B one."));
    fs::write(w.tmp.join("go"), "").unwrap();
    assert_eq!(one.shipped(), "shipped");
    assert_eq!(claims()["1"], json!(["A one."]));
    assert_eq!(three.dev(), w.tmp.join("work/bugs-3").display().to_string());

    fs::write(
        w.q.tools.join("state/sessions.json"),
        r#"{"bugs": {"workers": 2}}"#,
    )
    .unwrap();
    let again = real_of(&w, "bugs", "");
    assert!(claims().get("3").is_none());
    assert!(again.claim("C one."));
    three.leave();
    assert!(claims().get("3").is_none());
}

fn until(what: &str, seen: impl Fn() -> bool) {
    let start = Instant::now();
    while !seen() {
        assert!(start.elapsed() < Duration::from_secs(60), "{what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn the_bug_runners_loop_waits_for_a_bug_and_ends_on_its_stop() {
    let w = ready("loop-bugs");
    let state = w.q.tools.join("state");
    fs::write(state.join("gate.json"), "{\"mode\":\"whole\",\"on\":false}").unwrap();
    let bin = w.tmp.join("home/.pr-watch-dev/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join(prw_core::session::start::host_exe_name()), "").unwrap();
    let mut run = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
    run.args(["run", "loop"])
        .env("PR_WATCH_TOOLS", &w.q.tools)
        .env("PR_WATCH_WORK", w.tmp.join("work"))
        .env("HOME", w.tmp.join("home"))
        .env("LANE", "bugs");
    for name in [
        "PR_WATCH_REPO",
        "PR_WATCH_DEV_HOME",
        "WORKER",
        "FIRST",
        "HELD",
        "WHO",
        "QUEUE_BY",
        "PRW_SESSION_LOOP",
    ] {
        run.env_remove(name);
    }
    let mut child = run
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    until("the idle line", || {
        log(&w.q).contains("[bugs] no bugs queued: waiting for one\n")
            && state.join(".bugs-idle").exists()
    });
    assert!(w.tmp.join("work/bugs").is_dir());
    let stopped = Instant::now();
    fs::write(
        state.join("holds.json"),
        json!({"stopped": {"bugs": {"at": "2026-11-12 10:00", "why": ""}}}).to_string(),
    )
    .unwrap();
    let ended = child.wait().unwrap();
    let heard = stopped.elapsed();
    let said = log(&w.q);
    assert!(heard < Duration::from_secs(10), "heard after {heard:?}");
    assert_eq!(ended.code(), Some(0), "{said}");
    assert_eq!(said.matches("no bugs queued").count(), 1, "{said}");
    assert!(
        said.ends_with("[bugs] stopped (STOP file)\n")
            && said.contains("[bugs] STOP file: the wait ends\n"),
        "{said}"
    );
    assert!(
        !fs::read_to_string(state.join("holds.json"))
            .unwrap()
            .contains("bugs"),
        "its stop is gone"
    );
}

#[test]
fn the_lifted_pick_keeps_own_shipping_with_parts_left_and_skips_taken_by_other() {
    let w = ready("high-parts-real");
    fs::write(
        w.q.tools.join("state/sessions.json"),
        r#"{"bugs": {"workers": 2}}"#,
    )
    .unwrap();
    let one = real_of(&w, "bugs", "");
    let two = real_of(&w, "bugs", "2");
    for (id, title) in [("high-parts", "High parts."), ("high-plain", "High plain.")] {
        let high = json!({"priority": "high"});
        put(&w.q, "queued", "bugs", id, title, high, true);
    }
    fs::write(
        w.q.pairs.root.join("items/high-parts.md"),
        "Built in 2 parts: (1) one; (2) two.\n",
    )
    .unwrap();
    let sha = commit(&w, "High parts, part 1: one");
    one.ship(&sha, "High parts.", true);
    assert_eq!(one.first_lifted().unwrap().title, "High parts.");
    assert_eq!(two.first_lifted().unwrap().title, "High plain.");

    let part_file = w.q.tools.join("state/items/bugs-high-parts.part-1.item");
    fs::create_dir_all(part_file.parent().unwrap()).unwrap();
    fs::write(&part_file, "**High parts.** *(S · bug)* Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.\n").unwrap();
    assert_eq!(one.first_lifted().unwrap().title, "High parts.");

    fs::write(&part_file, "**High parts.** *(S · bug)* Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.\nPart 2 built 2026-11-24: two.\n").unwrap();
    assert_eq!(one.first_lifted().unwrap().title, "High plain.");

    fs::write(&part_file, "").unwrap();
    assert_eq!(one.first_lifted().unwrap().title, "High parts.");

    fs::remove_file(&part_file).unwrap();
    fs::write(
        w.q.pairs.root.join("items/high-parts.md"),
        "Built in 2 parts: (1) one; (2) two.\nPart 1 built 2026-11-24: one.\n",
    )
    .unwrap();
    assert_eq!(one.first_lifted().unwrap().title, "High plain.");

    fs::write(w.tmp.join("go"), "").unwrap();
    assert_eq!(one.shipped(), "shipped");
}

#[test]
fn real_work_at_shows_an_item_with_parts_left_while_it_ships() {
    let w = ready("work-parts-real");
    fs::write(
        w.q.tools.join("state/sessions.json"),
        r#"{"bugs": {"workers": 2}}"#,
    )
    .unwrap();
    let mut one = real_of(&w, "bugs", "");
    let two = real_of(&w, "bugs", "2");
    put(
        &w.q,
        "queued",
        "bugs",
        "parts-item",
        "Parts item.",
        json!({}),
        true,
    );
    fs::write(
        w.q.pairs.root.join("items/parts-item.md"),
        "Built in 3 parts: (1) one; (2) two; (3) three.\n",
    )
    .unwrap();
    let sha = commit(&w, "Parts item, part 1: one");
    let shown = |real: &mut Real| real.work_at(&sha).iter().any(|p| p.title == "Parts item.");
    assert!(two.claim("Parts item."));
    assert!(!shown(&mut one), "worker 2 holds it");
    two.leave();
    one.ship(&sha, "Parts item.", false);
    assert!(
        shown(&mut one),
        "the queue text has parts left: its next part builds in the checks"
    );

    let part = w.q.tools.join("state/items/bugs-parts-item.part-1.item");
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(&part, "**Parts item.** *(S · bug)* Built in 3 parts: (1) one; (2) two; (3) three.\nPart 1 built 2026-11-24: one.\n").unwrap();
    assert!(shown(&mut one));
    fs::write(&part, "**Parts item.** *(S · bug)* Built in 3 parts: (1) one; (2) two; (3) three.\nPart 1 built 2026-11-24: one.\nPart 2 built 2026-11-24: two.\nPart 3 built 2026-11-24: three.\n").unwrap();
    assert!(
        !shown(&mut one),
        "the hand part's file says every part is built"
    );
    fs::remove_file(&part).unwrap();

    fs::write(w.tmp.join("go"), "").unwrap();
    assert_eq!(one.shipped(), "shipped");
}

#[test]
fn a_fresh_build_clears_a_stale_plain_file_but_keeps_the_one_in_its_checks() {
    let World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = ready("stale-plain");
    let items = q.tools.join("state/items");
    fs::create_dir_all(&items).unwrap();
    let plain = items.join("app-big-item.item");
    let files = PartFiles::new(&q.tools, "app", "Big item");

    fs::write(&plain, "Built in 3 parts.\nPart 1 built.\nPart 2 built.\n").unwrap();
    assert!(files.of(1).is_none(), "built 2 is not part 1");
    files.drop(1);
    assert!(
        !plain.exists(),
        "a build of part 1 clears a text that says more is built"
    );

    fs::write(&plain, "Built in 3 parts.\nPart 1 built.\n").unwrap();
    files.drop(2);
    assert!(
        plain.exists(),
        "part 1 in its checks: a build of part 2 keeps it"
    );
    assert!(files.of(1).is_some());
}

#[test]
fn a_lane_paused_by_hand_holds_its_queued_bugs_from_the_release() {
    use prw_dev::ship::ShipQueue;
    let w = ready("held-by-hand");
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("app", "", "", ""));
    for (id, title) in [
        ("a-bug", "A bug."),
        ("b-bug", "B bug."),
        ("c-bug", "C bug."),
    ] {
        put(&w.q, "queued", "bugs", id, title, json!({}), true);
    }
    let state = prw_dev::cmds::devhome::DevHome::of(&w.q.tools).join("state");
    let held = |ship: &mut Ship| {
        let mut ids = ship.held_by_hand("bugs");
        ids.sort();
        ids
    };
    assert!(held(&mut ship).is_empty(), "no pause, nothing held");

    fs::write(state.join("holds.json"), r#"{"paused": {"queue": "x"}}"#).unwrap();
    assert!(held(&mut ship).is_empty(), "another lane's pause is none");

    fs::write(
        state.join("lane-bugs.json"),
        "{\"pause-here\": \"b-bug\\n\"}",
    )
    .unwrap();
    assert_eq!(held(&mut ship), ["b-bug", "c-bug"], "from the mark down");

    fs::write(state.join("holds.json"), r#"{"paused": {"bugs": "x"}}"#).unwrap();
    assert_eq!(held(&mut ship), ["a-bug", "b-bug", "c-bug"]);

    fs::write(state.join("holds.json"), r#"{"paused": {"all": "x"}}"#).unwrap();
    assert_eq!(held(&mut ship), ["a-bug", "b-bug", "c-bug"]);
}

#[test]
fn real_replay_replays_a_commit_without_double_borrowing_ship() {
    let w = ready("real-replay");
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.clone.parent().unwrap().to_path_buf();
    ship.lane.dev = w.clone.file_name().unwrap().to_string_lossy().into_owned();
    ship.loud = false;
    let real = Real::on(ship, stand_in(&w.tmp, "wait"));
    let main = git(&w.clone, &["rev-parse", "origin/main"]);
    let first = commit(&w, "First");
    fs::write(w.clone.join("replayed.txt"), "hi\n").unwrap();
    git(&w.clone, &["add", "replayed.txt"]);
    git(&w.clone, &["commit", "-q", "-m", "Second"]);
    let second = git(&w.clone, &["rev-parse", "HEAD"]);
    let replayed = real.replay(&second, &main, &first).sha();
    assert_ne!(replayed, "");
    assert_eq!(
        git(&w.clone, &["log", "-1", "--format=%s", &replayed]),
        "Second"
    );
}

#[test]
fn a_kept_build_replays_only_its_own_commits_onto_main() {
    let w = ready("kept-fork");
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.clone.parent().unwrap().to_path_buf();
    ship.lane.dev = w.clone.file_name().unwrap().to_string_lossy().into_owned();
    ship.loud = false;
    let real = Real::on(ship, stand_in(&w.tmp, "wait"));
    let main = git(&w.clone, &["rev-parse", "origin/main"]);
    fs::write(w.clone.join("parked.txt"), "a\n").unwrap();
    git(&w.clone, &["add", "parked.txt"]);
    git(&w.clone, &["commit", "-q", "-m", "A."]);
    let parked = git(&w.clone, &["rev-parse", "HEAD"]);
    fs::write(w.clone.join("kept.txt"), "b\n").unwrap();
    git(&w.clone, &["add", "kept.txt"]);
    git(&w.clone, &["commit", "-q", "-m", "B."]);
    let built = git(&w.clone, &["rev-parse", "HEAD"]);
    real.keep_build("B.", &built, &parked);
    let kept = real.parked_build("B.").unwrap();
    let moved = real.replay(&kept, &main, &real.parked_from(&kept)).sha();
    assert_ne!(moved, "");
    assert_eq!(
        git(
            &w.clone,
            &["log", "--format=%s", &format!("{main}..{moved}")]
        ),
        "B."
    );
    let under = Command::new("git")
        .args(["-C", &w.clone.to_string_lossy()])
        .args(["merge-base", "--is-ancestor", &parked, &moved])
        .status()
        .unwrap();
    assert!(!under.success(), "A's parked commit ships inside B");
    real.drop_parked("B.");
    assert_eq!(real.parked_build("B."), None);
    assert_eq!(real.parked_from(&kept), "");
}

#[test]
fn a_parked_build_older_than_the_items_words_is_not_resumed() {
    let (w, real) = made("parked-words", "");
    put(&w.q, "queued", "app", "old", "Old words.", json!({}), true);
    let sha = commit(&w, "Old words.");
    git(&w.clone, &["update-ref", "refs/parked/old-words", &sha]);
    assert_eq!(real.parked_build("Old words."), Some(sha));
    let words = w.q.pairs.root.join("items/old.md");
    let later = std::time::SystemTime::now() + Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(words)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert_eq!(real.parked_build("Old words."), None);
}

struct Passes<'a> {
    w: &'a World,
    left: usize,
    gate_open: bool,
}

impl PassWorld for Passes<'_> {
    fn say(&mut self, line: &str) {
        files::say(&self.w.q.tools, line);
    }
    fn sleep(&mut self, _seconds: u64) {}
    fn came(&mut self) -> bool {
        self.left == 0
    }
    fn restart_held(&mut self) -> bool {
        false
    }
    fn unstop(&mut self) {}
    fn gate(&mut self) -> bool {
        self.left -= 1;
        self.gate_open
    }
    fn week_full(&mut self) -> bool {
        false
    }
    fn room(&mut self) -> String {
        String::new()
    }
    fn now(&mut self) -> jiff::Zoned {
        jiff::Zoned::now()
    }
    fn gate_file(&mut self) -> String {
        String::new()
    }
    fn lock(&mut self) -> String {
        String::new()
    }
    fn idle(&mut self) -> bool {
        false
    }
    fn set_idle(&mut self, _on: bool) {}
    fn pause_mark(&mut self) -> String {
        String::new()
    }
    fn wait_now(&mut self) -> String {
        String::new()
    }
    fn waiting(&mut self, _why: &str) {}
    fn code(&mut self) -> String {
        String::new()
    }
    fn restart_me(&mut self) {}
}

fn app_passes(m: &CloneKit, passes: usize, gate_open: bool) {
    let real = real_of(&m.w, "", "");
    let mut pass = Passes {
        w: &m.w,
        left: passes,
        gate_open,
    };
    let ended = BuildLoop::new(&mut pass, &real, &real, &real, &real, &real).run("");
    assert_eq!(ended, LoopEnd::Stopped, "{}", log(&m.w.q));
}

fn a_pass_takes_the_edited_note_to_main(name: &str, gate_open: bool) {
    let m = CloneKit::made(name, &[("memory/a.md", "a\n")]);
    m.pushed(&[("other.md", "o\n")], "ahead");
    write(&m.w.clone.join("dev/memory/a.md"), "a edited\n");
    app_passes(&m, 1, gate_open);
    assert_eq!(m.origin(&["show", "main:dev/memory/a.md"]), "a edited");
    assert_eq!(
        m.origin(&["log", "-2", "--format=%s", "main"]),
        format!("{}\nahead", Notes::COMMIT)
    );
    assert_eq!(
        m.clone(&["rev-parse", "HEAD"]),
        m.origin(&["rev-parse", "main"]),
        "the clone took main"
    );
    assert_eq!(m.clone(&["status", "--porcelain"]), "");
}

#[test]
fn a_pass_of_the_app_lane_with_an_empty_queue_takes_an_edited_note_to_main() {
    a_pass_takes_the_edited_note_to_main("lane-note", true);
}

#[test]
fn a_pass_with_the_usage_gate_shut_takes_an_edited_note_to_main_too() {
    a_pass_takes_the_edited_note_to_main("lane-note-gate", false);
}

#[test]
fn an_edit_main_also_changed_is_said_once_over_three_passes_and_stays() {
    let m = CloneKit::made("lane-clash", &[("x.ts", "start\n")]);
    m.pushed(&[("x.ts", "main\n")], "ahead");
    write(&m.w.clone.join("dev/x.ts"), "mine\n");
    app_passes(&m, 3, true);
    let said = log(&m.w.q);
    let line = "  the clone takes it later: your edits to dev/x.ts in the clone\n";
    assert_eq!(said.matches(line).count(), 1, "{said}");
    assert_eq!(m.in_clone("dev/x.ts"), "mine\n");
}
