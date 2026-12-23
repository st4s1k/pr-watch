use crate::queueworld;
use crate::shipkit;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::park::Park;
use prw_dev::ship::world::Real;
use serde_json::json;
use shipkit::kit;

const WHY: &str = "it does not parse";

#[test]
fn the_item_is_parked_its_build_marked_and_main_the_last_shipped() {
    let mut w = kit();
    assert!(shipkit::park_run(&mut w, "abcdef0123", WHY, ""));
    let parked = format!("park First item. What it does. · {WHY} · abcdef0");
    assert_eq!(
        w.steps,
        [
            "hold",
            "fetch",
            parked.as_str(),
            "refs/parked/first-item abcdef0123",
            "shipped main0",
            "let go"
        ]
    );
    assert_eq!(
        w.said,
        [format!(
            "  parked \"First item.\": {WHY} (dev/queue/parked; the queue goes on)"
        )]
    );
    assert_eq!(
        w.holds,
        [(
            "park of abcdef0".to_string(),
            "pushes the park of abcdef0".to_string()
        )]
    );
}

#[test]
fn a_park_with_no_build_marks_no_ref() {
    let mut w = kit();
    assert!(shipkit::park_run(&mut w, "-", WHY, "Second item"));
    assert_eq!(
        w.steps,
        [
            "hold",
            "fetch",
            format!("park Second item · {WHY} · -").as_str(),
            "shipped main0",
            "let go"
        ]
    );
}

#[test]
fn no_build_and_no_title_parks_nothing() {
    let mut w = kit();
    assert!(!shipkit::park_run(&mut w, "-", WHY, ""));
    assert_eq!(w.steps, ["hold", "fetch", "let go"]);
    assert_eq!(w.said, ["  park: no queue item matches \"\""]);
}

#[test]
fn a_title_that_matches_nothing_falls_back_to_the_commits_subject() {
    let mut w = kit();
    w.matches = |name| name.starts_with("First item.");
    assert!(shipkit::park_run(&mut w, "abcdef0123", WHY, "Old title."));
    assert_eq!(
        w.steps_of("park "),
        [
            format!("park Old title. · {WHY} · abcdef0"),
            format!("park First item. What it does. · {WHY} · abcdef0")
        ]
    );
}

#[test]
fn no_match_is_said_and_nothing_is_marked_or_shipped() {
    let mut w = kit();
    w.matches = |_| false;
    assert!(!shipkit::park_run(&mut w, "abcdef0123", WHY, "Gone item."));
    assert_eq!(w.said, ["  park: no queue item matches \"Gone item.\""]);
    assert!(
        w.steps_of("refs/parked").is_empty() && w.steps_of("shipped").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(w.steps.last().map(String::as_str), Some("let go"));
}

#[test]
fn a_refused_park_says_its_refusal_and_not_no_match() {
    let mut w = kit();
    w.park_refused = Some("the queue folder is being pushed".into());
    assert!(!shipkit::park_run(&mut w, "abcdef0123", WHY, "First item."));
    assert_eq!(w.said, ["  park: the queue folder is being pushed"]);
    assert!(
        w.steps_of("refs/parked").is_empty() && w.steps_of("shipped").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(w.steps.last().map(String::as_str), Some("let go"));
}

#[test]
fn the_lock_is_taken_before_the_fetch() {
    let mut w = kit();
    assert!(shipkit::park_run(&mut w, "abc", WHY, ""));
    assert_eq!(w.steps[..2], ["hold", "fetch"]);
}

#[test]
fn a_wrong_call_is_2_and_touches_nothing() {
    let tools = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("park-wrong-{}", std::process::id()));
    let words = |n: usize| vec!["-".to_string(); n];
    assert_eq!(prw_dev::ship::park::Park::main(&tools, &words(1)), 2);
    assert_eq!(prw_dev::ship::park::Park::main(&tools, &words(5)), 2);
    assert_eq!(
        prw_dev::ship::release::ReleaseCut::main(&tools, &words(1)),
        2
    );
    assert!(prw_dev::ship::park::Park::press(&tools, &words(0))
        .unwrap_err()
        .to_string()
        .starts_with("usage: prw-dev run park "));
    assert!(!tools.exists());
}

#[test]
fn the_real_world_parks_the_item_marks_its_build_and_lets_the_lock_go() {
    let queueworld::World {
        tmp: _tmp,
        origin,
        clone,
        q,
    } = queueworld::ready("park-real");
    queueworld::put(
        &q,
        "queued",
        "app",
        "first-item",
        "First item.",
        json!({}),
        true,
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    let state = q.tools.join("state");
    let w = Real::on(q, Lane::of("", "", "", ""));
    assert!(Park::run(&w, &w, &w, &sha, WHY, "First item."));

    assert_eq!(queueworld::files(&w.q, "parked/app"), ["first-item.json"]);
    let why = queueworld::json_of(&w.q, "parked/app/first-item.json")["parked"]["why"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        why,
        format!("{WHY}; its build is refs/parked/first-item ({})", &sha[..7])
    );
    assert!(
        queueworld::git(&origin, &["ls-tree", "-r", "--name-only", "queue"])
            .contains("parked/app/first-item.json")
    );
    assert_eq!(
        queueworld::git(&clone, &["rev-parse", "refs/parked/first-item"]),
        sha
    );
    let marks: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(state.join("lane-app.json")).unwrap())
            .unwrap();
    assert_eq!(marks["shipped"], format!("{sha}\n"));
    assert!(!state.join(".ship.lock").exists());
    let log = queueworld::log(&w.q);
    assert!(
        log.contains(&format!(
            "  parked \"First item.\": {WHY} (dev/queue/parked; the queue goes on)\n"
        )),
        "{log}"
    );
}

#[test]
fn a_tests_lane_park_says_the_maintainer_decides() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("park-tests");
    queueworld::put(
        &q,
        "queued",
        "tests",
        "fix-the-test",
        "Fix the test.",
        json!({}),
        true,
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    let w = Real::on(q, Lane::of("testfix", "", "", ""));
    assert!(Park::run(&w, &w, &w, &sha, WHY, "Fix the test."));
    let why = queueworld::json_of(&w.q, "parked/tests/fix-the-test.json")["parked"]["why"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        why,
        format!(
            "{WHY}; its build is refs/parked/fix-the-test ({}); the maintainer decides",
            &sha[..7]
        )
    );
}

#[test]
fn a_park_whose_push_fails_keeps_its_build_and_goes_on() {
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("park-not-pushed");
    queueworld::put(
        &q,
        "queued",
        "bugs",
        "first-item",
        "First item.",
        json!({}),
        true,
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    let nowhere = tmp.join("nowhere.git");
    queueworld::git(
        &clone,
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    let w = Real::on(q, Lane::of("bugs", "", "", ""));

    let parked = Park::run(&w, &w, &w, &sha, WHY, "First item.");
    let said = w.said.borrow().join("\n");
    assert!(parked, "said:\n{said}");
    assert_eq!(queueworld::files(&w.q, "parked/bugs"), ["first-item.json"]);
    assert_eq!(
        queueworld::git(&clone, &["rev-parse", "refs/parked/first-item"]),
        sha
    );
    assert!(said.contains("committed here, not on origin"), "{said}");
    assert!(
        said.contains(&format!(
            "  parked \"First item.\": {WHY} (dev/queue/parked; the queue goes on)"
        )),
        "{said}"
    );
    assert!(!said.contains("no queue item matches"), "{said}");
}

#[test]
fn a_park_with_an_unusable_queue_worktree_is_false_with_no_ref() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("park-broken-worktree");
    queueworld::put(
        &q,
        "queued",
        "bugs",
        "first-item",
        "First item.",
        json!({}),
        true,
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    std::fs::remove_file(q.pairs.root.join(".git")).unwrap();
    std::fs::create_dir_all(q.pairs.root.with_file_name("queue.before")).unwrap();
    let w = Real::on(q, Lane::of("bugs", "", "", ""));

    assert!(!Park::run(&w, &w, &w, &sha, WHY, "First item."));
    assert_eq!(
        queueworld::git(&clone, &["for-each-ref", "refs/parked"]),
        ""
    );
}

#[test]
fn a_refused_park_stays_false_with_no_ref() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("park-refused");
    queueworld::put(
        &q,
        "queued",
        "bugs",
        "first-item",
        "First item.",
        json!({}),
        true,
    );
    queueworld::put(
        &q,
        "parked",
        "bugs",
        "first-item",
        "First item.",
        json!({}),
        false,
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    let w = Real::on(q, Lane::of("bugs", "", "", ""));

    assert!(!Park::run(&w, &w, &w, &sha, WHY, "First item."));
    assert_eq!(
        queueworld::git(&clone, &["for-each-ref", "refs/parked"]),
        ""
    );
}
