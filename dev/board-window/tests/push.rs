// The doctor's push (src/ship/push.rs, the twin of runner/ts/push.ts) on a made-up world: under the ship lock, replayed over a
// main that moved, a push that fails waits for GitHub (1, 2, 4, 8, then every 10 min), said on its first try and every 6th, main
// moving meanwhile replays it again, the lock let go on every way out. The last two run the real world on a made-up clone with
// a bare origin: a push over a moved main, and a clash handed to a stand-in for node. Ported from runner/ts/tests/push.test.mjs,
// which stays for push.ts.
#[path = "common/queueworld.rs"]
mod queueworld;
#[path = "common/shipkit.rs"]
mod shipkit;
use prw_dev::ship::push::{push_and_mark, push_and_release, push_only, push_wait};
use prw_dev::ship::world::Real;
use prw_dev::ship::Lane;
use serde_json::{json, Value};
use shipkit::{kit, Kit};
use std::fs;

/// A push of `item` by that lane's runner, on a kit a test changed first: the kit after it
fn pushed(lane: &str, change: impl FnOnce(&mut Kit)) -> Kit {
    let mut w = kit();
    change(&mut w);
    assert_eq!(push_and_release(&mut w, lane, "item", None).as_deref(), Some("item"));
    w
}

#[test]
fn main_did_not_move_pushed_then_released_under_the_lock() {
    let w = pushed("", |_| {});
    assert_eq!(w.steps, ["hold", "fetch", "push item", "shipped item", "fetch", "cut v1.3.0 at main0", "let go"]);
    assert_eq!(w.said, ["  pushed item to main", "  released v1.3.0"]);
    assert_eq!(w.holds, [("push and release of item".to_string(), "pushes item and releases".to_string())]);
}

#[test]
fn the_lane_decides_the_cut_and_the_bump() {
    let bugs = pushed("bugs", |_| {});
    assert_eq!(bugs.said.last().unwrap(), "  released v1.2.4"); // whatever the changelog says
    assert_eq!(bugs.kind, "");
    let both = pushed("bugs", |w| w.kind = "minor".into()); // a feature push whose cut did not land
    assert_eq!(both.said.last().unwrap(), "  released v1.3.0");
    let failed = pushed("bugs", |w| w.cuts = vec![false]);
    assert_eq!(failed.kind, "patch"); // left for the next cut
    for lane in ["testfix", "tools"] {
        let w = pushed(lane, |w| w.kind = "patch".into());
        assert_eq!(w.kind, "patch", "{lane}");
        assert!(w.steps_of("cut").is_empty(), "{lane}: {:?}", w.steps);
        assert_eq!(w.said, ["  pushed item to main"], "{lane}");
    }
    let refactor = pushed("refactor", |_| {});
    assert_eq!(refactor.steps_of("cut"), ["cut v1.3.0 at main0"]);
}

#[test]
fn main_moved_replayed_and_that_sha_pushed() {
    let mut w = kit();
    w.ancestors = vec![false];
    assert_eq!(push_only(&mut w, "item").as_deref(), Some("item'"));
    assert_eq!(w.steps, ["fetch", "replay item", "push item'", "shipped item'"]);
    assert_eq!(w.said, ["  item replayed over main: item'", "  pushed item' to main"]);
}

#[test]
fn a_replay_that_cannot_stops_nothing_pushed_lock_let_go() {
    let mut w = kit();
    w.ancestors = vec![false];
    w.replays = vec![String::new()];
    assert_eq!(push_and_release(&mut w, "", "abcdef0123", None), None);
    assert_eq!(w.said.last().unwrap(), "  main moved under abcdef0: stopping (rebase by hand)");
    assert!(w.steps_of("push").is_empty() && w.steps_of("cut").is_empty() && w.steps_of("shipped").is_empty(), "{:?}", w.steps);
    assert_eq!(w.steps.last().unwrap(), "let go");
}

#[test]
fn main_moves_again_and_again_stops_at_the_third_replay() {
    let mut w = kit();
    w.ancestors = vec![false; 4];
    assert_eq!(push_only(&mut w, "item"), None);
    assert_eq!(w.steps, ["fetch", "replay item", "fetch", "replay item'", "fetch", "replay item''"]); // fetched again from the second
    assert_eq!(w.said.last().unwrap(), "  main moved under item''' again and again: stopping (rebase by hand)");
}

#[test]
fn a_failed_push_waits_1_2_4_8_then_10_min_said_first_and_every_6th() {
    let mut w = kit();
    w.pushes = vec![false; 7];
    assert_eq!(push_only(&mut w, "item").as_deref(), Some("item"));
    assert_eq!(w.slept, [60, 120, 240, 480, 600, 600, 600]);
    let failed = |min: u32| format!("  push failed (GitHub not reachable?): trying again every {min} min");
    assert_eq!(w.said, [failed(1), failed(10), "  pushed item to main".to_string()]);
    assert_eq!([1, 2, 3, 4, 5, 9].map(push_wait), [60, 120, 240, 480, 600, 600]);
}

#[test]
fn main_moves_while_the_push_waits_replayed_again_then_pushed() {
    let mut w = kit();
    w.pushes = vec![false];
    w.ancestors = vec![true, false]; // main moved during the wait
    assert_eq!(push_only(&mut w, "item").as_deref(), Some("item'"));
    assert_eq!(w.steps, ["fetch", "push item", "fetch", "replay item", "push item'", "shipped item'"]);
    assert_eq!(w.said[1..], ["  item replayed over main: item'", "  pushed item' to main"]);
}

#[test]
fn a_wrong_call_is_2() {
    let tools = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("push-wrong-{}", std::process::id()));
    let words = |n: usize| vec!["abc1234".to_string(); n];
    assert_eq!(prw_dev::ship::push::main(&tools, &words(0)), 2); // one sha, no more
    assert_eq!(prw_dev::ship::push::main(&tools, &words(2)), 2);
    assert!(!tools.exists());
}

#[test]
fn a_real_push_over_a_moved_main() {
    let queueworld::World { tmp, origin, clone, q } = queueworld::ready("push-real");
    queueworld::put(&q, "queued", "tests", "fix-the-test", "Fix the test.", json!({}), true);
    let commit = |file: &str, subject: &str| {
        fs::write(clone.join(file), format!("{subject}\n")).unwrap();
        queueworld::git(&clone, &["add", "-A"]);
        queueworld::git(&clone, &["commit", "-q", "-m", subject]);
        queueworld::git(&clone, &["rev-parse", "HEAD"])
    };
    queueworld::git(&clone, &["checkout", "-q", "-b", "item"]);
    let sha = commit("item.txt", "Fix the test"); // a session drops the title's full stop
    queueworld::git(&clone, &["checkout", "-q", "main"]);
    let moved = commit("other.txt", "Another runner's item");
    queueworld::git(&clone, &["push", "-q", "origin", "main"]); // main moved under the item
    let state = q.tools.join("state");
    let mut w = Real::on(q, Lane::of("testfix", "", "", ""));
    w.work = tmp.join("work"); // never this Mac's work folders
    fs::create_dir_all(&w.work).unwrap();

    assert!(push_and_mark(&mut w, "testfix", "tests", &sha));

    let landed = queueworld::git(&origin, &["rev-parse", "main"]);
    assert_eq!(queueworld::git(&origin, &["log", "-1", "--format=%P %s", "main"]), format!("{moved} Fix the test")); // on top of the moved main
    assert_eq!(queueworld::git(&w.work.join("ship"), &["rev-parse", "HEAD"]), landed);
    let marks: Value = serde_json::from_str(&fs::read_to_string(state.join("lane-testfix.json")).unwrap()).unwrap();
    assert_eq!(marks["shipped"], format!("{landed}\n"));
    assert!(queueworld::files(&w.q, "tests").is_empty(), "the item left its queue");
    let done: Value = serde_json::from_str(&queueworld::git(&origin, &["show", "queue~1:done/tests/fix-the-test.json"])).unwrap();
    assert_eq!(done["done"], json!({"sha": &landed[..7]})); // the sha that landed, not the one given
    assert!(!state.join(".ship.lock").exists());
    let log = queueworld::log(&w.q);
    assert!(log.contains(&format!("  {} replayed over main: {}\n", &sha[..7], &landed[..7])), "{log}");
    assert!(log.contains(&format!("  pushed {} to main\n", &landed[..7])), "{log}");
    assert!(!log.contains("released") && !log.contains("nothing to release"), "a test fix only pushes: {log}");
}

/// A stand-in for node: it says it runs .ts files, keeps its words and what it got of the lock and the tools folder in $CALLS,
/// and answers as node's `replay` part does (exit 1 and "failed" when $NODE_FAILS is set)
const NODE: &str = r#"#!/bin/sh
if [ "$1" = -p ]; then echo strip; exit 0; fi
printf '%s\n' "$*" "HELD=$HELD" "PR_WATCH_TOOLS=$PR_WATCH_TOOLS" > "$CALLS"
if [ -n "$NODE_FAILS" ]; then echo failed; exit 1; fi
echo "  abc1234 clashes with main (a.txt): a short session settles it"
echo settled00
echo
"#;

#[test]
fn a_clash_goes_to_nodes_replay_part_with_the_lock_named_and_its_last_line_is_the_answer() {
    use prw_dev::ship::World;
    use std::os::unix::fs::PermissionsExt;
    let queueworld::World { tmp, origin: _origin, clone, q } = queueworld::world("push-clash");
    let commit = |text: &str, subject: &str| {
        fs::write(clone.join("a.txt"), text).unwrap();
        queueworld::git(&clone, &["add", "-A"]);
        queueworld::git(&clone, &["commit", "-q", "-m", subject]);
        queueworld::git(&clone, &["rev-parse", "HEAD"])
    };
    queueworld::git(&clone, &["checkout", "-q", "-b", "item"]);
    let sha = commit("the item's\n", "The item");
    queueworld::git(&clone, &["checkout", "-q", "main"]);
    commit("main's\n", "Main changed the same file");
    queueworld::git(&clone, &["push", "-q", "origin", "main"]);
    let (bin, calls, tools) = (tmp.join("bin"), tmp.join("calls.txt"), q.tools.clone());
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("node"), NODE).unwrap();
    fs::set_permissions(bin.join("node"), fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display())); // this test's process only (nextest: one each)
    std::env::set_var("CALLS", &calls);
    let mut w = Real::on(q, Lane::of("", "", "", ""));
    w.work = tmp.join("work"); // never this Mac's work folders
    fs::create_dir_all(&w.work).unwrap();
    let ship = w.work.join("ship");

    assert_eq!(w.replay(&sha), "settled00"); // the last line that is not empty
    let words = format!("--no-warnings {}/runner/ts/cli.mjs replay {} {sha} origin/main ", tools.display(), ship.display()); // from: none
    let got = format!("{words}\nHELD={}/state/.ship.lock\nPR_WATCH_TOOLS={}\n", tools.display(), tools.display());
    assert_eq!(fs::read_to_string(&calls).unwrap(), got);
    let stopped = queueworld::git(&ship, &["rev-parse", "--git-path", "rebase-merge"]);
    assert!(!ship.join(&stopped).exists() && !std::path::Path::new(&stopped).exists(), "git's own rebase was given up first: {stopped}");

    std::env::set_var("NODE_FAILS", "1");
    assert_eq!(w.replay(&sha), ""); // node could not: nothing is pushed
}
