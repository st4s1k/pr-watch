use crate::common;
use common::{
    at, commit_files, item_of, parts_of, plan_ended, session, tag_head, Lanes, Suite, LOOPS,
};
use prw_dev::flightfacts::{Facts, FlightFacts};
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::flight::{self, Flight, InFlight};
use prw_dev::reader::itemcosts::Costs;
use prw_dev::reader::items::{Kind, Priority, Size};
use prw_dev::reader::parts::PartMark;
use prw_dev::reader::procs::ps_lines;
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::shipping::StageState::{self, Done, Failed, Running, Waits};
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Error;
use serde_json::json;

const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\n**Fixed** a thing.\n\n## v1.2.3\n";

fn the_item(w: &Lanes, changelog: &str) -> String {
    let sha = commit_files(
        &w.t,
        "The item. More words",
        &[("a.txt", "x"), ("CHANGELOG.md", changelog)],
    );
    tag_head(&w.t, "v1.2.3");
    w.t.item(
        "app",
        "the-item",
        json!({"title": "The item.", "size": "M", "kind": "bug"}),
    );
    sha
}

fn shipped_of(flights: &common::Flights, key: &str) -> InFlight {
    match flights.iter().find(|(k, _)| *k == key).map(|(_, f)| f) {
        Some(Ok(f)) => f.clone(),
        other => panic!("{key} has no flight: {other:?}"),
    }
}

fn stage(f: &Flight, name: StageName) -> Stage {
    f.stages
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no {name:?} stage"))
        .clone()
}

fn words(s: &Stage) -> (StageState, &str, &str, &str) {
    (
        s.state,
        s.value.as_str(),
        s.unit.as_str(),
        s.detail.as_str(),
    )
}

#[test]
fn an_item_handed_to_its_check_shows_its_four_stages_and_the_step_it_is_on() {
    let mut w = Lanes::new("check", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let s7 = &sha[..7];
    w.table = ps_lines(&format!(
        "{LOOPS}  210   200     2:00 /x/board-window/target/release/prw-dev run ship {sha}\n"
    ));
    let log = [
        "09:40 start: The item.",
        &format!("10:10   build session: READY {s7} The item."),
        &format!("10:28   {s7} parses"),
        &format!("10:29   {s7} runs cargo"),
    ];
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(
        (f.item.as_str(), f.commit.as_str(), f.size, f.kind.clone()),
        ("The item", s7, Some(Size::M), Some(Kind::Bug))
    );
    assert_eq!(
        words(&stage(&f, StageName::Build)),
        (Done, "30", "min", "09:40 – 10:10 · ready"),
        "its own build's times"
    );
    let check = stage(&f, StageName::Check);
    assert_eq!(
        (words(&check), check.step.as_str()),
        ((Running, "2", "min", "cargo runs · since 10:28"), "cargo")
    );
    assert_eq!(
        words(&stage(&f, StageName::Push)),
        (Waits, "–", "", "after the check")
    );
    assert_eq!(
        words(&stage(&f, StageName::Release)),
        (Waits, "–", "", "next patch, v1.2.4"),
        "the CHANGELOG's Unreleased has no Added"
    );
    w.table = ps_lines(LOOPS);
    let passed = format!("10:29   {s7} passes its changed files' tests");
    let f = item_of(
        &w.flights(&[log[0], log[1], log[2], passed.as_str()]),
        "queue",
    );
    assert_eq!(
        words(&stage(&f, StageName::Check)),
        (Done, "10:28", "", "scripts parse")
    );
    assert_eq!(
        stage(&f, StageName::Push).state,
        Waits,
        "shipping goes on: the item is still in flight"
    );
}

#[test]
fn an_added_in_the_changelog_makes_the_next_release_a_minor_one() {
    let w = Lanes::new("minor", LOOPS);
    let sha = the_item(&w, "## Unreleased\n\n**Added** a feature.\n\n## v1.2.3\n");
    let log = [format!("10:28   {} parses", &sha[..7])];
    let f = item_of(&w.flights(&[log[0].as_str()]), "queue");
    assert_eq!(stage(&f, StageName::Release).detail, "next minor, v1.3.0");
}

#[test]
fn a_check_that_fails_is_red_with_its_files_and_the_fix_session() {
    let mut w = Lanes::new("failed", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let s7 = &sha[..7];
    let log = [format!("10:28   {s7} does not parse: dev/a/b.sh dev/c.sh")];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(
        words(&stage(&f, StageName::Check)),
        (Failed, "✕", "", "does not parse: b.sh c.sh")
    );
    assert_eq!(
        stage(&f, StageName::Push).state,
        Waits,
        "the later stages wait, they do not look failed"
    );
    w.sessions.runner = vec![session("", "fix", "201", 5, "")];
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(
        stage(&f, StageName::Check).detail,
        "does not parse: b.sh c.sh · a fix session works on it"
    );
    w.sessions.runner = vec![session("bugs", "fix", "301", 5, "")];
    assert_eq!(
        stage(&item_of(&w.flights(&log), "queue"), StageName::Check).detail,
        "does not parse: b.sh c.sh"
    );
}

#[test]
fn a_push_that_main_moved_under_is_red_and_a_release_being_cut_runs() {
    let mut w = Lanes::new("push", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let s7 = &sha[..7];
    let parsed = format!("10:28   {s7} parses");
    let moved = [
        parsed.as_str(),
        "10:30   main moved under the push, trying again",
    ];
    let push = stage(&item_of(&w.flights(&moved), "queue"), StageName::Push);
    assert_eq!(words(&push), (Failed, "–", "", "main moved: by hand"));
    let pushed = format!("10:29   pushed {sha} to main");
    w.table = ps_lines(&format!(
        "{LOOPS}  220   200     0:30 bash bin/release.sh v1.2.4\n"
    ));
    let f = item_of(&w.flights(&[parsed.as_str(), pushed.as_str()]), "queue");
    assert_eq!(
        words(&stage(&f, StageName::Push)),
        (Done, "10:29", "", "to main"),
        "the time of its own push line"
    );
    let release = stage(&f, StageName::Release);
    assert_eq!(
        (words(&release), release.step.as_str(), f.pushed.as_deref()),
        (
            (Running, "0", "of ~3 min", "v1.2.4 · being cut"),
            "v1.2.4",
            Some(sha.as_str())
        )
    );
}

#[test]
fn a_build_three_times_past_its_usual_with_no_line_is_stuck_unless_its_session_still_steps() {
    let mut w = Lanes::new(
        "stuck",
        &format!("{LOOPS}  201   200  5:30:00 claude -p go\n"),
    );
    the_item(&w, CHANGELOG);
    w.sessions.runner = vec![session("", "build", "201", 330, "")];
    let mut s = prw_dev::standing::Standing::new(
        "queue",
        "queue",
        prw_dev::standing::Stage::Build,
        at("2026-10-30 05:00").as_second(),
    );
    s.item = "The item.".into();
    s.pid = 200;
    s.write(&w.t.path().join("state/standing-queue.json"))
        .unwrap();
    let log = ["05:00 start: The item."];
    let build = stage(&item_of(&w.flights(&log), "queue"), StageName::Build);
    assert_eq!(
        (
            build.state,
            build.stuck,
            build.value.as_str(),
            build.unit.as_str()
        ),
        (Running, true, "stuck", "5 h 30 min")
    );
    assert_eq!(build.detail, "(usually 30 min) · the watchdog is on it");
    let gave_up = [
        "05:00 start: The item.",
        "09:00 watchdog: the runner Build stuck 4 h, left for the maintainer",
    ];
    assert_eq!(
        stage(&item_of(&w.flights(&gave_up), "queue"), StageName::Build).detail,
        "(usually 30 min) · the watchdog gave up"
    );
    w.watchdog = Ok(false);
    assert_eq!(
        stage(&item_of(&w.flights(&log), "queue"), StageName::Build).detail,
        "(usually 30 min) · the watchdog is not running"
    );
    w.watchdog = Ok(true);
    w.sessions.runner = vec![session("", "build", "201", 330, "10:25")];
    let build = stage(&item_of(&w.flights(&log), "queue"), StageName::Build);
    assert_eq!((build.state, build.stuck), (Running, false));
    assert_eq!(
        words(&build),
        (Running, "330", "of ~30 min", "ready ~10:30"),
        "past its time and still building"
    );
    w.sessions.runner = vec![session("", "build", "201", 330, "")];
    s.set_wait(prw_dev::standing::WaitWhy::Paused, None, w.now.as_second());
    s.write(&w.t.path().join("state/standing-queue.json"))
        .unwrap();
    w.held.pause = Some(prw_dev::reader::holds::Pause {
        by: prw_dev::reader::holds::By::You,
        since: Ok("09:00".into()),
        waiting_for: vec![],
        why: String::new(),
    });
    assert!(!stage(&item_of(&w.flights(&log), "queue"), StageName::Build).stuck);
}

#[test]
fn a_night_of_sleep_does_not_count() {
    let mut w = Lanes::new(
        "sleep",
        &format!("{LOOPS}  201   200  5:30:00 claude -p go\n"),
    );
    the_item(&w, CHANGELOG);
    w.sessions.runner = vec![session("", "build", "201", 330, "")];
    let mut standing = prw_dev::standing::Standing::new(
        "queue",
        "queue",
        prw_dev::standing::Stage::Build,
        at("2026-10-30 05:00").as_second(),
    );
    standing.item = "The item.".into();
    standing.pid = 200;
    standing
        .write(&w.t.path().join("state/standing-queue.json"))
        .unwrap();
    let (t0, t1, t2) = (
        at("2026-10-30 05:00").as_second(),
        at("2026-10-30 10:00").as_second(),
        at("2026-10-30 10:30").as_second(),
    );
    w.t.file(
        "state/.mac-sleep",
        &format!("{t0} 0\n{t1} 18000\n{t2} 18000\nnot a note\n"),
    );
    let log = ["05:00 start: The item."];
    assert!(
        !stage(&item_of(&w.flights(&log), "queue"), StageName::Build).stuck,
        "5 h of 5 h 30 min asleep: 30 min awake"
    );
    w.t.file(
        "state/.mac-sleep",
        &format!("{t0} 0\n{t1} 3600\n{t2} 3600\n"),
    );
    assert!(
        stage(&item_of(&w.flights(&log), "queue"), StageName::Build).stuck,
        "1 h asleep: 4 h 30 min awake"
    );
}

#[test]
fn an_item_built_in_parts_reads_its_part_and_its_total() {
    let mut w = Lanes::new(
        "parts",
        &format!("{LOOPS}  201   200     9:00 claude -p go\n"),
    );
    let title = "One look across the app: each section one surface.";
    w.t.item("app", "one-look", json!({"title": title, "size": "L"}));
    w.t.file("queue/items/one-look.md", "Why: x.\nBuilt in five parts. Part 1 built 2026-10-29: the head.\nNext, part 2: the main page's rows (the rows only).\n");
    w.sessions.runner = vec![session("", "build", "201", 9, "")];
    let building = item_of(&w.flights(&[&format!("10:20 start: {title}")]), "queue");
    assert_eq!(building.item, "One look across the app");
    assert_eq!(
        building
            .parts
            .as_ref()
            .map(|p| (p.part, p.total, p.list.len())),
        Some((2, Some(5), 5))
    );
    let sha = commit_files(
        &w.t,
        "One look across the app, part 2: the main page's rows. More words",
        &[("a.txt", "x"), ("CHANGELOG.md", CHANGELOG)],
    );
    let s7 = &sha[..7];
    w.table = ps_lines(LOOPS);
    w.sessions.runner = vec![];
    let log = [
        format!("09:40 start: {title}"),
        format!("10:10   build session: READY {s7} {title}"),
        format!("10:11   {s7} parses"),
    ];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    assert_eq!(
        item_of(&w.flights(&log), "queue").item,
        "One look across the app, part 2 of 5: the main page's rows"
    );
    let other = commit_files(
        &w.t,
        "Something else, part 3: other rows. More",
        &[("b.txt", "y")],
    );
    let log = [format!("10:11   {} parses", &other[..7])];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    assert_eq!(
        item_of(&w.flights(&log), "queue").item,
        "Something else, part 3: other rows"
    );
}

#[test]
fn the_last_part_pushed_reads_built_in_its_list() {
    let w = Lanes::new("last-part", LOOPS);
    let title = "The oak table: legs and top.";
    w.t.item("app", "oak", json!({"title": title, "size": "M"}));
    w.t.file(
        "queue/items/oak.md",
        "Built in 2 parts: (1) the legs; (2) the top.\nPart 1 built 2026-10-27: the legs.\n",
    );
    let sha = commit_files(
        &w.t,
        "The oak table, part 2: the top. More words",
        &[("a.txt", "x"), ("CHANGELOG.md", CHANGELOG)],
    );
    let s7 = &sha[..7];
    let log = [
        format!("09:40 start: {title}"),
        format!("10:10   build session: READY {s7} {title}"),
        format!("10:11   {s7} parses"),
    ];
    let said: Vec<&str> = log.iter().map(String::as_str).collect();
    let last = |flights: &common::Flights| {
        parts_of(flights, "queue")
            .and_then(|p| p.list.last().cloned())
            .expect("a list")
    };
    assert_eq!(
        last(&w.flights(&said)).mark,
        PartMark::ToCome,
        "in its check with no build session, it is not in hand"
    );
    let pushed = format!("10:12   pushed {sha} to main");
    let said = [said[0], said[1], said[2], pushed.as_str()];
    let flights = w.flights(&said);
    assert!(
        matches!(shipped_of(&flights, "queue"), InFlight::Shipped { .. }),
        "{flights:?}"
    );
    let line = last(&flights);
    assert_eq!(
        (line.mark, line.commit.as_str()),
        (PartMark::Done, s7),
        "pushed, its line is built, with the push's commit"
    );
}

#[test]
fn a_high_item_is_high_in_flight_under_its_part_title_and_as_worker_2s() {
    let mut w = Lanes::new("high", &format!("{LOOPS}  201   200     9:00 claude -p go\n  600     1    10:00 /x/board-window/target/release/prw-dev run loop\n  601   600     9:00 claude -p go\n"));
    w.panes.push(("pr-watch-refactor-2".into(), "600".into()));
    let title = "One look across the app: each section one surface.";
    w.t.item("app", "one-look", json!({"title": title, "size": "L"}));
    w.t.file("queue/items/one-look.md", "Why: x.\nBuilt in five parts. Part 1 built 2026-10-29: the head.\nNext, part 2: the main page's rows (the rows only).\n");
    w.t.item(
        "refactor",
        "second",
        json!({"title": "The second worker's item."}),
    );
    w.sessions.runner = vec![
        session("", "build", "201", 9, ""),
        session("refactor2", "build", "601", 9, ""),
    ];
    let log = [
        format!("10:20 start: {title}"),
        "10:21 [refactor 2] start: The second worker's item.".to_string(),
    ];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    let (first, second) = (
        item_of(&w.flights(&log), "queue"),
        item_of(&w.flights(&log), "refactor2"),
    );
    assert_eq!(first.item, "One look across the app");
    assert_eq!(
        (first.priority, second.priority),
        (Priority::Medium, Priority::Medium)
    );
    w.t.priority("app", "one-look", "high");
    w.t.priority("refactor", "second", "high");
    let (first, second) = (
        item_of(&w.flights(&log), "queue"),
        item_of(&w.flights(&log), "refactor2"),
    );
    assert_eq!(
        first.priority,
        Priority::High,
        "the part title is not the item's title: the id says its priority"
    );
    assert_eq!(
        second.priority,
        Priority::High,
        "worker 2's item is not in the Rust rows: its id says its priority"
    );
    w.t.priority("app", "one-look", "medium");
    w.t.priority("refactor", "second", "medium");
    w.t.item(
        "refactor",
        "third",
        json!({"title": "A third.", "needs": ["second"]}),
    );
    w.t.priority("refactor", "third", "high");
    assert_eq!(
        item_of(&w.flights(&log), "refactor2").priority,
        Priority::High,
        "what a high item needs counts as high"
    );
}

#[test]
fn what_a_build_cost_comes_from_its_own_session_or_the_finished_build_of_its_lane() {
    let mut w = Lanes::new(
        "units",
        &format!("{LOOPS}  201   200     9:00 claude -p go\n"),
    );
    let sha = the_item(&w, CHANGELOG);
    let s7 = &sha[..7];
    let ready = |lane: &str, units: f64, said: &str| Built {
        units,
        size: "M".into(),
        kind: "bug".into(),
        minutes: Some(20.0),
        lane: lane.into(),
        ready: said.into(),
        sid: format!("sid-{lane}-{units}"),
        ..Built::default()
    };
    w.sessions.runner = vec![session("", "build", "201", 9, "")];
    w.built = vec![
        ready("runner", 3.0, "abc1234 Another"),
        ready("runner", 9.0, "def5678 Third"),
    ];
    let f = item_of(&w.flights(&["10:20 start: The item."]), "queue");
    assert_eq!((f.units, f.usual), (Some(0.59), Some(6.0)));
    w.table = ps_lines(LOOPS);
    w.sessions.runner = vec![];
    let log = [format!("10:11   {s7} parses")];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    w.built = vec![
        ready("runner", 3.0, "abc1234 Another"),
        ready("runner", 7.5, &format!("{s7} The item.")),
        ready("bugs", 4.0, &format!("{s7} The item.")),
    ];
    let shipped = item_of(&w.flights(&log), "queue");
    assert_eq!(shipped.units, Some(7.5), "its commit, in its own lane");
    assert_eq!(
        stage(&shipped, StageName::Build).session,
        "sid-runner-7.5",
        "the Build stage names that build's session"
    );
    w.built = vec![ready("runner", 2.5, "zzz9999 The item.")];
    assert_eq!(item_of(&w.flights(&log), "queue").units, Some(2.5));
    w.built = vec![ready("runner", 2.5, "zzz9999 Another")];
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!((f.units, f.usual), (None, Some(2.5)));
    assert_eq!(
        stage(&f, StageName::Build).session,
        "",
        "no build found: no session to open"
    );
}

#[test]
fn a_tests_lane_push_goes_out_with_the_next_release() {
    let mut w = Lanes::new(
        "later",
        &format!("{LOOPS}  350     1    10:00 /x/board-window/target/release/prw-dev run loop\n"),
    );
    commit_files(
        &w.t,
        "First",
        &[("a.txt", "x"), ("CHANGELOG.md", CHANGELOG)],
    );
    tag_head(&w.t, "v1.2.3");
    let sha = commit_files(&w.t, "Fix a test. More", &[("b.txt", "y")]);
    w.panes.push(("pr-watch-testfix".into(), "350".into()));
    let s7 = &sha[..7];
    let log = [
        format!("10:20 [testfix]   {s7} parses"),
        format!("10:21 [testfix]   pushed {sha} to main"),
    ];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    let flights = w.flights(&log);
    let InFlight::Shipped {
        commit, release, ..
    } = shipped_of(&flights, "testfix")
    else {
        panic!("{flights:?}");
    };
    assert_eq!(
        (commit.as_str(), release.as_str()),
        (s7, "with the next release")
    );
}

#[test]
fn a_state_the_window_has_no_word_for_is_red_and_counted() {
    let w = Lanes::new("noword", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let log = [format!("10:28   {} parses", &sha[..7])];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    let mut runners = w.runners(&log);
    let ship = runners
        .iter_mut()
        .find(|(k, _)| *k == "queue")
        .and_then(|(_, r)| r.as_mut().ok())
        .and_then(|r| r.ship.as_mut())
        .unwrap();
    ship.push = StageState::Held;
    let lines = prw_dev::reader::lanes::split(
        &log.iter()
            .map(|l| format!("2026-10-30 {l}"))
            .collect::<Vec<_>>(),
    );
    let with = flight::Inputs {
        tools: w.t.path(),
        test_dir: &w.test,
        runners: &runners,
        apart: &lines,
        log: &[],
        table: &w.table,
        panes: &w.panes,
        sessions: &w.sessions,
        held: &w.held,
        built: &[],
        items: &Costs::default(),
        usual: &[],
        watchdog: &w.watchdog,
    };
    let flights = flight::read(&mut prw_dev::reader::Kept::default(), &with, w.now);
    let queue = &flights.iter().find(|(k, _)| *k == "queue").unwrap().1;
    assert_eq!(
        queue.as_ref().unwrap_err().to_string(),
        "Push: no word for held"
    );
    assert_eq!(
        flight::unread(&flights),
        ["In flight: App features: Push: no word for held"]
    );
}

#[test]
fn nothing_in_flight_is_the_last_release_or_nothing() {
    let w = Lanes::new("released", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let s7 = &sha[..7];
    let shipped = [
        format!("10:11   {s7} parses"),
        format!("10:12   pushed {sha} to main"),
    ];
    let said = [
        shipped[0].as_str(),
        shipped[1].as_str(),
        "10:20   released v1.2.3 (the release)",
    ];
    let of = |flights: &common::Flights, key: &str| {
        flights
            .iter()
            .find(|(k, _)| *k == key)
            .unwrap()
            .1
            .as_ref()
            .map(Clone::clone)
            .map_err(std::string::ToString::to_string)
    };
    assert_eq!(
        of(&w.flights(&said), "queue"),
        Ok(InFlight::Released {
            version: "v1.2.3".into(),
            at: Some("10:20".into())
        })
    );
    let flights = w.flights(&[shipped[0].as_str(), shipped[1].as_str()]);
    assert_eq!(
        of(&flights, "queue"),
        Ok(InFlight::Released {
            version: "v1.2.3".into(),
            at: None
        })
    );
    assert_eq!(
        of(&flights, "bugs"),
        Ok(InFlight::Nothing),
        "a runner that shipped nothing has nothing in flight"
    );
}

#[test]
fn a_runner_that_could_not_be_read_has_no_in_flight_of_its_own() {
    let w = Lanes::new("unread", LOOPS);
    let runners: Vec<_> = ["queue", "bugs", "testfix", "tools", "refactor"]
        .iter()
        .map(|k| (*k, Err(Error::Failed("ps: exit 1".to_string()))))
        .collect();
    let with = flight::Inputs {
        tools: w.t.path(),
        test_dir: &w.test,
        runners: &runners,
        apart: &[],
        log: &[],
        table: &[],
        panes: &[],
        sessions: &w.sessions,
        held: &w.held,
        built: &[],
        items: &Costs::default(),
        usual: &[],
        watchdog: &w.watchdog,
    };
    assert!(
        flight::read(&mut prw_dev::reader::Kept::default(), &with, w.now).is_empty(),
        "its card already says why"
    );
}

#[test]
fn a_pushed_item_waiting_for_its_release_gives_the_flight_to_the_next_item_the_lane_builds() {
    let mut w = Lanes::new("next", &format!("{LOOPS}  350     1    10:00 /x/board-window/target/release/prw-dev run loop\n  351   350  0:20 claude -p go\n"));
    commit_files(
        &w.t,
        "First",
        &[("a.txt", "x"), ("CHANGELOG.md", CHANGELOG)],
    );
    tag_head(&w.t, "v1.2.3");
    let sha = commit_files(&w.t, "Fix a test. More", &[("b.txt", "y")]);
    w.panes.push(("pr-watch-testfix".into(), "350".into()));
    w.sessions.runner = vec![session("testfix", "build", "351", 1, "")];
    let s7 = &sha[..7];
    let pushed = [
        format!("10:20 [testfix]   {s7} parses"),
        format!("10:21 [testfix]   pushed {sha} to main"),
    ];
    let waiting: Vec<&str> = pushed.iter().map(String::as_str).collect();
    w.sessions.runner = vec![];
    let flights = w.flights(&waiting);
    assert!(
        matches!(shipped_of(&flights, "testfix"), InFlight::Shipped { item, .. } if item == "Fix a test"),
        "nothing newer started: the pushed one is shipped, {flights:?}"
    );
    w.sessions.runner = vec![session("testfix", "build", "351", 1, "")];
    let next = [waiting[0], waiting[1], "10:29 [testfix] start: Next test."];
    let f = item_of(&w.flights(&next), "testfix");
    assert_eq!(
        (f.item.as_str(), f.commit.as_str()),
        ("Next test", ""),
        "the next item is in flight"
    );
}

fn the_fold(w: &Lanes) {
    w.t.item(
        "app",
        "the-item",
        json!({"title": "The item.", "size": "M", "kind": "bug"}),
    );
    w.t.file(
        "queue/items/the-item.md",
        "Why: one.\nWhat you'll see: the first words.\n\nPart 2\n\nWhy: two.\nWhat you'll see: the second words.\nTest: the_red_one.\n\nPart 3\n\nWhy: three.\nWhat you'll see: the third words, which go on and on and on past the sixty character cut.\n",
    );
}

#[test]
fn a_fold_in_flight_says_the_part_that_builds() {
    let mut w = Lanes::new(
        "fold-building",
        &format!("{LOOPS}  201   200     9:00 claude -p go\n"),
    );
    let _ = the_item(&w, CHANGELOG);
    the_fold(&w);
    w.sessions.runner = vec![session("", "build", "201", 9, "")];
    let log = [
        "10:20 start: The item.",
        "10:21   part 1 of 3 built: a",
        "10:22   part 2 of 3 built: b",
    ];
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(
        f.item,
        "The item, part 3 of 3: the third words, which go on and on and on past the sixty…"
    );
    assert_eq!(item_of(&w.flights(&log[..1]), "queue").item, "The item");
    let again = ["10:21   part 1 of 3 built: a", "10:30 start: The item."];
    assert_eq!(item_of(&w.flights(&again), "queue").item, "The item");
}

#[test]
fn a_folds_check_names_the_part_that_failed() {
    let w = Lanes::new("fold-check", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    the_fold(&w);
    let s7 = &sha[..7];
    let item = |line: &str| {
        item_of(
            &w.flights(&[
                format!("10:27   {s7} parses").as_str(),
                format!("10:28   {s7} {line}").as_str(),
            ]),
            "queue",
        )
        .item
    };
    assert_eq!(
        item("fails cargo: test: prw::testsuite a::the_red_one"),
        "The item, 2 of 3 pass · part 2 fails: a::the_red_one"
    );
    assert_eq!(
        item("fails cargo: test: prw::testsuite b::other"),
        "The item, 3 of 3 pass · fails outside the parts: b::other"
    );
    assert_eq!(
        item("passes its changed files' tests"),
        "The item, 3 of 3 pass"
    );
    assert_eq!(item("fails cargo: fmt"), "The item");
}

#[test]
fn a_check_waiting_for_the_cargo_lock_says_so() {
    let mut w = Lanes::new("lock", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let s7 = &sha[..7];
    w.table = ps_lines(&format!(
        "{LOOPS}  210   200     2:00 /x/board-window/target/release/prw-dev run ship {sha}\n"
    ));
    let head = [
        "09:40 start: The item.".to_string(),
        format!("10:10   build session: READY {s7} The item."),
        format!("10:28   {s7} parses"),
        format!("10:29   {s7} runs cargo"),
    ];
    let mut log: Vec<String> = head.to_vec();
    log.push("10:30  waits for the Refactor runner's cargo tests of 7966db8 (since 10:30), then runs cargo tests of ".to_string() + s7);
    log.push(format!("10:30   {s7} waits for the cargo lock"));
    let lines: Vec<&str> = log.iter().map(String::as_str).collect();
    let check = stage(&item_of(&w.flights(&lines), "queue"), StageName::Check);
    assert_eq!(
        (check.step.as_str(), check.detail.as_str()),
        ("lock", "waits for the cargo lock · since 10:28")
    );
    log.push(format!("10:35   {s7} runs cargo tests"));
    let lines: Vec<&str> = log.iter().map(String::as_str).collect();
    let check = stage(&item_of(&w.flights(&lines), "queue"), StageName::Check);
    assert_eq!(check.step, "cargo");
    assert!(check.detail.starts_with("cargo runs"), "{}", check.detail);
}

#[test]
fn a_third_bugs_worker_has_its_own_flight() {
    let mut w = Lanes::new("bugs3", &format!("{LOOPS}  700     1    10:00 /x/board-window/target/release/prw-dev run loop\n  701   700     9:00 claude -p go\n"));
    w.panes.push(("pr-watch-bugs-3".into(), "700".into()));
    w.t.item("bugs", "third", json!({"title": "The third worker's bug."}));
    w.sessions.runner = vec![session("bugs3", "build", "701", 9, "")];
    let flights = w.flights(&["10:21 [bugs 3] start: The third worker's bug."]);
    assert_eq!(item_of(&flights, "bugs3").item, "The third worker's bug");
    assert!(
        !matches!(
            flights.iter().find(|(k, _)| *k == "bugs").map(|(_, f)| f),
            Some(Ok(InFlight::Item(_)))
        ),
        "the lane's own has none"
    );
}

#[test]
fn a_build_since_is_when_its_part_started_not_when_its_session_did() {
    let mut w = Lanes::new("since", LOOPS);
    the_item(&w, CHANGELOG);
    w.sessions.runner = vec![session("", "build", "201", 20, "")];
    let log = ["05:00 start: The item.", "10:08   build session: Antigravity stopped partway: it goes on at once as a Claude Code session"];
    assert_eq!(item_of(&w.flights(&log), "queue").since, "05:00");
}

fn shipped_lines(sha: &str, tail: &[&str]) -> Vec<String> {
    let mut lines = vec![format!("10:11   {} parses", &sha[..7])];
    lines.extend(tail.iter().map(|l| l.replace("{s7}", &sha[..7])));
    lines
}

fn flights_of(w: &Lanes, lines: &[String]) -> common::Flights {
    w.flights(&lines.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn an_unpushed_commit_shows_no_release() {
    let w = Lanes::new("unpushed", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let lines = shipped_lines(&sha, &["10:20   released v1.2.3 (the release)"]);
    let f = item_of(&flights_of(&w, &lines), "queue");
    let release = stage(&f, StageName::Release);
    assert_eq!(
        (release.state, release.value.as_str()),
        (Waits, "–"),
        "{release:?}"
    );
}

#[test]
fn a_push_held_for_bugs_names_the_bugs() {
    let w = Lanes::new("held-bugs", LOOPS);
    let sha = the_item(&w, CHANGELOG);
    let lines = shipped_lines(&sha, &["10:12   {s7} not pushed: 2 bugs queued"]);
    let f = item_of(&flights_of(&w, &lines), "queue");
    assert_eq!(stage(&f, StageName::Push).detail, "waits for 2 bugs");
}

#[test]
fn times_not_of_today_name_their_day() {
    let mut w = Lanes::new("days", LOOPS);
    w.now = at("2026-11-15 12:53");
    let sha = the_item(&w, CHANGELOG);
    let line = format!("2026-11-14 21:43   {} parses", &sha[..7]);
    let f = item_of(&w.flights(&[line.as_str()]), "queue");
    assert_eq!(stage(&f, StageName::Check).value, "yesterday 21:43");
}

const SEVEN: [&str; 2] = [
    "03:07   {s7} not pushed: its item changed since the build began",
    "03:52 start: Part seven.",
];

fn seven(w: &Lanes, subject: &str) -> (String, Vec<String>) {
    let sha = commit_files(
        &w.t,
        subject,
        &[("a.txt", "x"), ("CHANGELOG.md", CHANGELOG)],
    );
    w.t.item("app", "seven", json!({"title": "Part seven."}));
    let s7 = sha[..7].to_string();
    let mut lines = vec![
        "02:19 start: Part seven.".to_string(),
        format!("03:01   {s7} parses"),
    ];
    lines.extend(SEVEN.iter().map(|l| l.replace("{s7}", &s7)));
    (s7, lines)
}

fn planning(name: &str) -> Lanes {
    let mut w = Lanes::new(name, &format!("{LOOPS}  201   200     9:00 claude -p go\n"));
    w.sessions.runner = vec![session("", "plan", "201", 9, "")];
    w.now = at("2026-10-30 04:02");
    w
}

#[test]
fn a_pushed_part_is_no_earlier_try() {
    let w = planning("pushed-part");
    let (s7, mut lines) = seven(&w, "Part seven, part 6: the lists. More");
    lines[2] = format!("03:07   pushed {s7} to main");
    let f = item_of(&flights_of(&w, &lines), "queue");
    assert_eq!(f.earlier, "");
}

#[test]
fn parts_already_pushed_are_not_tries() {
    let w = planning("part-tries");
    let (s7, tries) = seven(&w, "Part seven, part 7: the scripts. More");
    let mut lines = vec![
        "00:10 start: Part seven.".to_string(),
        "00:40   pushed abc1234 to main".to_string(),
        "01:00 start: Part seven.".to_string(),
        "01:30   pushed def5678 to main".to_string(),
    ];
    lines.extend(tries);
    let said = |n: u32| format!("try {n}: {s7} not pushed: its item changed since the build began");
    assert_eq!(item_of(&flights_of(&w, &lines), "queue").earlier, said(1));
    lines.insert(4, "01:40 start: Part seven.".to_string());
    assert_eq!(item_of(&flights_of(&w, &lines), "queue").earlier, said(2));
}

#[test]
fn an_item_held_for_bugs_stays_in_flight_when_the_lane_starts_another() {
    let w = Lanes::new("held-went-on", LOOPS);
    let (s7, mut lines) = seven(&w, "Part seven. More words");
    lines[2] = format!("03:07   {s7} not pushed: 2 bugs queued");
    *lines.last_mut().unwrap() = "03:52 start: Another item.".to_string();
    let f = item_of(&flights_of(&w, &lines), "queue");
    assert_eq!(f.commit, s7);
    assert_eq!(stage(&f, StageName::Push).detail, "waits for 2 bugs");
}

#[test]
fn a_new_try_resets_the_card() {
    for subject in [
        "Part seven. More words",
        "Part seven, part 2: the scripts. More",
    ] {
        let w = planning("new-try");
        let (s7, lines) = seven(&w, subject);
        let f = item_of(&flights_of(&w, &lines), "queue");
        assert_eq!(f.commit, "", "{subject}");
        assert_eq!(stage(&f, StageName::Plan).state, Running, "{subject}");
        assert_eq!(
            stage(&f, StageName::Build).detail,
            "after the plan",
            "{subject}"
        );
        assert_eq!(
            f.earlier,
            format!("try 1: {s7} not pushed: its item changed since the build began"),
            "{subject}"
        );
    }
}

#[test]
fn a_finished_item_whose_lane_went_on_leaves_in_flight() {
    let w = Lanes::new("went-on", LOOPS);
    let (s7, mut lines) = seven(&w, "Part seven. More words");
    *lines.last_mut().unwrap() = "03:52 start: Another item.".to_string();
    let flights = flights_of(&w, &lines);
    let old = flights
        .iter()
        .any(|(_, f)| matches!(f, Ok(InFlight::Item(f)) if f.commit == s7));
    assert!(!old, "{flights:?}");
}

#[test]
fn a_pushed_item_is_shipped_with_its_pushed_commit() {
    let mut w = Lanes::new("shipped", LOOPS);
    w.now = at("2026-11-23 11:20");
    let checked = the_item(&w, CHANGELOG);
    let pushed = commit_files(&w.t, "The item. Replayed", &[("c.txt", "z")]);
    let (c7, p7) = (&checked[..7], &pushed[..7]);
    let log = [
        format!("2026-11-23 11:06   {c7} parses (the tests job tests its release)"),
        format!("2026-11-23 11:15   {c7} passes cargo"),
        format!("2026-11-23 11:15   {c7} replayed over main: {p7}"),
        format!("2026-11-23 11:15   pushed {p7} to main"),
        "2026-11-23 11:16 paused by the usage gate; looking again in 30 min, or as soon as the gate changes".to_string(),
    ];
    let flights = flights_of(&w, &log);
    assert_eq!(
        shipped_of(&flights, "queue"),
        InFlight::Shipped {
            item: "The item".into(),
            commit: p7.into(),
            at: "11:15".into(),
            release: "the tests job releases it".into(),
            parts: None,
        }
    );
}

#[test]
fn a_pushed_items_release_stage_names_the_tests_job() {
    let mut w = Lanes::new("tests-job", LOOPS);
    let sha = the_item(&w, "## Unreleased\n\n**Added** a feature.\n\n## v1.2.3\n");
    let pushed = commit_files(&w.t, "The item. Again", &[("c.txt", "z")]);
    common::git(
        &w.t.path().join(".."),
        &common::ago(0),
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            w.test.to_str().unwrap(),
        ],
    );
    let suite = Suite::start(&w.test, "/bin/bash tests/run.sh", 60);
    w.table = ps_lines(LOOPS);
    w.table.push(suite.1.clone());
    let log = [
        format!("10:11   {} parses", &sha[..7]),
        format!("10:12   pushed {pushed} to main"),
    ];
    let f = item_of(&flights_of(&w, &log), "queue");
    assert_eq!(
        stage(&f, StageName::Release).detail,
        "the tests job releases it"
    );
}

fn building_the_item(name: &str, size: &str) -> (Lanes, String) {
    let mut w = Lanes::new(name, LOOPS);
    let sha = the_item(&w, CHANGELOG);
    w.t.item(
        "app",
        "the-item",
        json!({"title": "The item.", "size": size, "kind": "bug"}),
    );
    w.sessions.runner = vec![session("", "build", "201", 18, "")];
    (w, sha)
}

const REUSED: [&str; 2] = ["10:12 start: The item.", "  part 2 reuses the plan a.md"];

#[test]
fn a_lanes_ended_plan_is_done_with_its_minutes_and_build_runs() {
    let (w, _) = building_the_item("plan-ended-lane", "M");
    plan_ended(&w.t, "app", "The item.");
    let f = item_of(&w.flights(&["10:00 start: The item."]), "queue");
    let plan = stage(&f, StageName::Plan);
    assert_eq!(
        words(&plan),
        (Done, "12", "min", "10:00 – 10:12 · Opus 5.5 medium")
    );
    assert_eq!(plan.session, "sid-plan");
    assert_eq!(stage(&f, StageName::Build).state, Running);
}

#[test]
fn a_lanes_part_that_reuses_the_plan_shows_reused_and_no_session() {
    let (w, _) = building_the_item("plan-reused-lane", "M");
    let f = item_of(&w.flights(&REUSED), "queue");
    let plan = stage(&f, StageName::Plan);
    assert_eq!(words(&plan), (Done, "✓", "", "reused the plan"));
    assert_eq!(plan.session, "");
}

#[test]
fn a_lanes_item_of_size_s_has_no_plan_step() {
    let (w, _) = building_the_item("plan-none-lane", "S");
    let f = item_of(&w.flights(&REUSED), "queue");
    assert_eq!(f.stages[0].name, StageName::Build);
}

#[test]
fn a_shipped_card_keeps_plan_done_after_its_lane_went_on() {
    let (w, sha) = building_the_item("plan-shipped-lane", "M");
    plan_ended(&w.t, "app", "The item.");
    let lines = [
        "10:00 start: The item.".to_string(),
        format!("10:20   {} parses", &sha[..7]),
        format!("10:21   {} not pushed: 2 bugs queued", &sha[..7]),
        "10:25 start: Another item.".to_string(),
    ];
    let f = item_of(&flights_of(&w, &lines), "queue");
    assert_eq!(f.commit, sha[..7]);
    let plan = stage(&f, StageName::Plan);
    assert_eq!(
        (plan.state, plan.session.as_str()),
        (Done, "sid-plan"),
        "{plan:?}"
    );
}

fn lane_with_queue_row(item: &str) -> prw_dev::snapshot::Lane {
    let mut l = prw_dev::snapshot::Snapshot::lanes_of(&common::saved())
        .into_iter()
        .find(|l| l.key == "queue")
        .unwrap();
    l.queue.rows = vec![QueueRow {
        id: "sweep".into(),
        title: item.into(),
        size: Some(Size::XL),
        kind: Some(Kind::Feature),
        priority: Priority::Urgent,
        minutes: Some(67.0),
        md: "The sweep text.".into(),
        ..QueueRow::default()
    }];
    l
}

#[test]
fn the_card_shows_the_queue_row_facts() {
    let l = lane_with_queue_row("UX sweep of every egui screen, part by part: each screen");
    for item in [
        "UX sweep of every egui screen, part by part: each screen",
        "UX sweep of every egui screen, part by part, part 4 of 5: My PRs",
    ] {
        let x = FlightFacts::queue_row(&l, item).expect(item);
        assert_eq!(
            FlightFacts::of(x),
            Facts {
                priority: Priority::Urgent,
                size: "XL".into(),
                kind: "feature".into(),
                takes: "Its build takes about 67\u{a0}min.".into(),
            },
            "{item}"
        );
    }
    assert!(FlightFacts::queue_row(&l, "Another item").is_none());
}

#[test]
fn the_card_text_starts_folded() {
    let mut b = prw_dev::Board::new(common::saved());
    let key = FlightFacts::text_key("FEATURES", "sweep");
    assert_eq!(key, "FEATURES IN FLIGHT TEXT sweep");
    FlightFacts::shut_at_first_sight(&mut b, &key);
    assert!(b.folded.contains(&key));
    b.fold(&key);
    FlightFacts::shut_at_first_sight(&mut b, &key);
    assert!(
        !b.folded.contains(&key),
        "a fold the user opened stays open"
    );
}

#[test]
fn single_file_fold_reads_part_built_after_part_2_marker() {
    let mut w = Lanes::new(
        "fold-part-built",
        &format!("{LOOPS}  201   200     9:00 claude -p go\n"),
    );
    let title = "The folded bench: legs and top.";
    w.t.item("app", "folded", json!({"title": title, "size": "L"}));
    w.t.file(
        "queue/items/folded.md",
        "First body.\nBuilt in 2 parts: (1) the legs; (2) the top.\n\nPart 2\n\nSecond body.\n\nPart 1 built 2026-10-29: the legs.\n",
    );
    w.sessions.runner = vec![session("", "build", "201", 9, "")];
    let building = item_of(&w.flights(&[&format!("10:20 start: {title}")]), "queue");
    assert_eq!(building.item, "The folded bench, part 2 of 2");
    let bp = building.parts.as_ref().expect("building parts");
    assert_eq!((bp.part, bp.total, bp.list.len()), (2, Some(2), 2));
    assert_eq!(bp.list[0].mark, PartMark::Done);
    assert_eq!(bp.list[0].words, "the legs");
    assert_eq!(bp.list[1].mark, PartMark::Hand);

    let sha = commit_files(
        &w.t,
        "The folded bench, part 2: the top. More",
        &[("a.txt", "x"), ("CHANGELOG.md", CHANGELOG)],
    );
    let s7 = &sha[..7];
    w.table = ps_lines(LOOPS);
    w.sessions.runner = vec![];
    let log = [
        format!("09:40 start: {title}"),
        format!("10:10   build session: READY {s7} {title}"),
        format!("10:11   {s7} fails test_docs"),
    ];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    let flights = w.flights(&log);
    assert_eq!(
        item_of(&flights, "queue").item,
        "The folded bench, part 2 of 2: the top"
    );
    let sp = parts_of(&flights, "queue").expect("shipped parts");
    assert_eq!((sp.part, sp.total, sp.list.len()), (2, Some(2), 2));
    assert_eq!(sp.list[0].mark, PartMark::Done);
    assert_eq!(sp.list[1].mark, PartMark::ToCome);
    let passed = [log[0], log[1], &format!("10:11   {s7} parses")];
    assert_eq!(
        item_of(&w.flights(&passed), "queue").item,
        "The folded bench, 2 of 2 pass"
    );

    let mut drifted = Lanes::new(
        "fold-drifted",
        &format!("{LOOPS}  201   200     9:00 claude -p go\n"),
    );
    drifted.t.item(
        "app",
        "folded",
        json!({"title": title, "size": "L", "content": ["items/old-folded.md"]}),
    );
    std::fs::remove_file(drifted.t.path().join("queue/items/folded.md")).unwrap();
    drifted.t.file(
        "queue/items/old-folded.md",
        "First body.\nBuilt in 2 parts: (1) the legs; (2) the top.\n\nPart 2\n\nSecond body.\n\nPart 1 built 2026-10-29: the legs.\n",
    );
    drifted.sessions.runner = vec![session("", "build", "201", 9, "")];
    let df = item_of(
        &drifted.flights(&[&format!("10:20 start: {title}")]),
        "queue",
    );
    assert_eq!(
        df.parts.as_ref().map(|p| (p.part, p.total)),
        Some((2, Some(2)))
    );
}

#[test]
fn agy_flight_and_notes_skip_claude_week_unit_and_open_ended_live() {
    use prw_dev::reader::estimate::{CostUnit, Estimate};
    use prw_dev::reader::sources::{Pool, Step, Way};

    let t = common::Tools::new("flight-agy-live");
    let answer = "sessions/20261030-1000-plan.txt";
    t.file(answer, "READY x");
    t.file(&format!("{answer}.item"), "app\nThe item.\n");
    t.file(&format!("{answer}.sid"), "sid-agy-plan\n");
    t.file(&format!("{answer}.live"), "10:01:00  say   agy plan step\n");
    t.file(
        &format!("{answer}.source"),
        r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"high","out_till":0}"#,
    );
    let plan = prw_dev::reader::planstep::seen(
        &mut prw_dev::reader::Kept::default(),
        t.path(),
        &["2026-10-30 09:59:00 start: The item.".to_string()],
        "app",
        "The item.",
    )
    .expect("ended agy plan");
    let stage = prw_dev::reader::stages::plan_stage(plan, 10.0, &jiff::Zoned::now());
    assert!(stage.agy);
    assert!(stage.live.ends_with("20261030-1000-plan.txt.live"));

    let f = Flight {
        item: "The item.".into(),
        commit: String::new(),
        pushed: None,
        size: Some(Size::M),
        kind: Some(Kind::Behaviour),
        units: Some(40.0),
        usual: Some(10.0),
        stages: vec![stage],
        since: "10:00".into(),
        by: None,
        release_eta: String::new(),
        priority: Priority::Medium,
        check_logs: vec![],
        parts: None,
        step: None,
        earlier: String::new(),
        source: Some(Step::Agy(Pool::Gemini, Way::Subscription)),
        estimate: Some(Estimate {
            source: Step::Agy(Pool::Gemini, Way::Subscription),
            unit: CostUnit::QuotaPct,
            value: Some(2.5),
            has_fallback: false,
        }),
    };
    let mut board = prw_dev::Board::new(json!({
        "flights": { "queue": Ok::<InFlight, String>(InFlight::Item(Box::new(f.clone()))) },
    }));
    board.press_stage("queue", StageName::Plan, &f);
    assert!(
        board.session.is_some(),
        "ended agy stage opens session view"
    );

    let notes_read = json!({
        "flights": { "queue": Ok::<InFlight, String>(InFlight::Item(Box::new(f.clone()))) },
        "usage": { "week_unit": 1.0 },
    });
    assert_eq!(
        prw_dev::notes::unread_count(&prw_dev::Board::new(notes_read)),
        0,
        "agy flight must not emit Claude costly note"
    );
    let mut sub_f = f;
    sub_f.source = Some(Step::Subscription);
    let sub_read = json!({
        "flights": { "queue": Ok::<InFlight, String>(InFlight::Item(Box::new(sub_f))) },
        "usage": { "week_unit": 1.0 },
    });
    assert_eq!(
        prw_dev::notes::unread_count(&prw_dev::Board::new(sub_read)),
        1
    );
}

mod drawn_workers {
    use super::common::{self, saved, settle, tall, texts_and_dots, H, WIDE};
    use eframe::egui::{Rect, Shape};
    use egui_kittest::kittest::Queryable;
    use prw_dev::cards::BoxStyle;
    use prw_dev::reader::flight::{Flight, InFlight};
    use prw_dev::reader::items::Priority;
    use prw_dev::reader::runner::State;
    use prw_dev::Board;
    use prw_ui::theme::{self, SPRING_NIGHT};
    use prw_ui::themes::Scheme;
    use serde_json::json;

    fn sample_flight(title: &str) -> Flight {
        Flight {
            item: title.into(),
            commit: "abc1234".into(),
            pushed: None,
            size: None,
            kind: None,
            units: None,
            usual: None,
            stages: vec![],
            since: "10:00".into(),
            by: None,
            release_eta: String::new(),
            check_logs: vec![],
            parts: None,
            step: None,
            priority: Priority::High,
            earlier: String::new(),
            source: None,
            estimate: None,
        }
    }

    fn two_workers(title: [&str; 2]) -> H {
        let mut r = saved();
        r["runners"]["bugs2"] = r["runners"]["bugs"].clone();
        r["runners"]["bugs2"]["Ok"]["running"] = true.into();
        for (key, title) in ["bugs", "bugs2"].into_iter().zip(title) {
            r["flights"][key] = json!(Ok::<_, String>(InFlight::Item(Box::new(sample_flight(
                title
            )))));
        }
        let mut h = common::drawn_from(Board::new(r), WIDE);
        tall(&mut h);
        settle(&mut h);
        h
    }

    const CARDS: [&str; 2] = ["BUGS IN FLIGHT", "BUGS 2 IN FLIGHT"];

    #[test]
    fn a_lane_with_two_workers_has_one_pause_runner() {
        let h = two_workers(["First", "Second"]);
        let frames = CARDS.map(|key| common::card(&h, key).frame);
        let buttons = frames.map(|frame| {
            ["Pause runner", "Resume runner"]
                .into_iter()
                .flat_map(|label| h.query_all_by_label_contains(label))
                .filter(|n| frame.contains(n.rect().center()))
                .count()
        });
        assert_eq!(buttons, [1, 0], "on worker 1's In flight only");
    }

    #[test]
    fn both_workers_priority_pill_is_on_the_size_row() {
        let titles = ["First", "Second"];
        let h = two_workers(titles);
        let texts = texts_and_dots(&h).0;
        let lefts: Vec<f32> = CARDS
            .into_iter()
            .zip(titles)
            .map(|(key, title)| {
                let frame = common::card(&h, key).frame;
                let at = |words: &str| {
                    texts
                        .iter()
                        .filter(|t| t.words == words && frame.contains_rect(t.rect))
                        .map(|t| t.rect)
                        .collect::<Vec<_>>()
                };
                let (pills, size, title) = (at("High"), at("Size"), at(title));
                assert_eq!(pills.len(), 1, "one pill in {key}");
                assert!(
                    (pills[0].center().y - size[0].center().y).abs() < 3.0,
                    "{key}: the pill is not on the Size row"
                );
                assert!(
                    (pills[0].center().y - title[0].center().y).abs() > 3.0,
                    "{key}: the pill is on the title line"
                );
                pills[0].left()
            })
            .collect();
        assert!((lefts[0] - lefts[1]).abs() < 0.5, "same x: {lefts:?}");
    }

    fn box_rects(h: &H, edge: eframe::egui::Color32) -> Vec<Rect> {
        fn walk(shape: &Shape, edge: eframe::egui::Color32, out: &mut Vec<Rect>) {
            match shape {
                Shape::Rect(r) if r.stroke.color == edge && r.stroke.width >= 0.9 => {
                    out.push(r.rect);
                }
                Shape::Vec(all) => all.iter().for_each(|s| walk(s, edge, out)),
                _ => {}
            }
        }
        let mut out = vec![];
        for clipped in &h.output().shapes {
            walk(&clipped.shape, edge, &mut out);
        }
        out
    }

    #[test]
    fn two_workers_draw_two_non_overlapping_boxes() {
        let h = two_workers(["First", "Second"]);
        let [f1, f2] = CARDS.map(|key| common::card(&h, key).frame);
        assert!(
            !f1.intersects(f2),
            "worker boxes overlap: {f1:?} and {f2:?}"
        );
        let style = BoxStyle::of(&SPRING_NIGHT);
        let rects = box_rects(&h, style.edge);
        let has_box = |frame: Rect| {
            rects.iter().any(|r| {
                (r.min.x - frame.min.x).abs() < 2.0
                    && (r.max.x - frame.max.x).abs() < 2.0
                    && (r.min.y - frame.min.y).abs() < 2.0
                    && (r.max.y - frame.max.y).abs() < 2.0
            })
        };
        assert!(has_box(f1), "worker 1 has no 1 px box around {f1:?}");
        assert!(has_box(f2), "worker 2 has no 1 px box around {f2:?}");
    }

    #[test]
    fn worker_one_names_its_number_only_with_multiple_workers() {
        let h = two_workers(["First", "Second"]);
        let f1 = common::card(&h, "BUGS IN FLIGHT").frame;
        let texts = texts_and_dots(&h).0;
        assert!(
            texts
                .iter()
                .any(|t| t.words == "In flight, worker 1" && f1.contains_rect(t.rect)),
            "worker 1 header must name worker 1 when lane has 2 workers"
        );

        let mut single = saved();
        single["flights"]["bugs"] = json!(Ok::<_, String>(InFlight::Item(Box::new(
            sample_flight("Alone")
        ))));
        let mut h_one = common::drawn_from(Board::new(single), WIDE);
        tall(&mut h_one);
        settle(&mut h_one);
        let f_one = common::card(&h_one, "BUGS IN FLIGHT").frame;
        let texts_one = texts_and_dots(&h_one).0;
        assert!(
            texts_one
                .iter()
                .any(|t| t.words == "In flight" && f_one.contains_rect(t.rect)),
            "single worker header stays In flight"
        );
        assert!(
            texts_one
                .iter()
                .all(|t| !(t.words == "In flight, worker 1" && f_one.contains_rect(t.rect))),
            "single worker header must not say worker 1"
        );
    }

    #[test]
    fn flight_box_edge_holds_contrast_in_every_theme() {
        for scheme in Scheme::ALL {
            let style = BoxStyle::of(scheme.palette);
            let on_bg = theme::contrast(style.edge, scheme.palette.bg);
            let on_panel = theme::contrast(style.edge, scheme.palette.panel);
            assert!(
                on_bg >= 3.0 && on_panel >= 3.0,
                "{}: box edge contrast bg={on_bg:.2}, panel={on_panel:.2} (< 3.0)",
                scheme.name
            );
        }
    }

    #[test]
    fn an_idle_worker_shows_its_wait_chip_and_a_building_worker_shows_none() {
        let mut r = saved();
        common::runner(&mut r, "queue", |x| {
            (x.running, x.state, x.building, x.paused, x.bugs_wait) =
                (true, State::Waiting, None, None, 0);
        });
        common::flight(&mut r, "queue", |f| *f = InFlight::Nothing);
        r["runners"]["queue2"] = r["runners"]["queue"].clone();
        r["runners"]["queue2"]["Ok"]["running"] = true.into();
        r["runners"]["queue2"]["Ok"]["state"] = json!(State::Building);
        r["flights"]["queue2"] = json!(Ok::<_, String>(InFlight::Item(Box::new(sample_flight(
            "Busy item"
        )))));
        r["holds"]["waiting"] = json!({
            "app": "waits: 5 bugs queued",
            "queue2": "waits: 5 bugs queued",
        });
        let mut h = common::drawn_from(Board::new(r), WIDE);
        tall(&mut h);
        settle(&mut h);
        let texts = texts_and_dots(&h).0;
        let f1 = common::card(&h, "FEATURES IN FLIGHT").frame;
        let f2 = common::card(&h, "FEATURES 2 IN FLIGHT").frame;
        assert!(
            texts
                .iter()
                .any(|t| t.words == "Waits for 5 App bugs" && f1.contains_rect(t.rect)),
            "idle worker 1 shows its wait chip"
        );
        assert!(
            texts
                .iter()
                .all(|t| !(t.words == "Waits for 5 App bugs" && f2.contains_rect(t.rect))),
            "building worker 2 shows no wait chip"
        );
    }

    #[test]
    fn an_idle_worker_with_a_stale_gate_wait_and_no_gate_hold_shows_no_chip() {
        let mut r = saved();
        common::runner(&mut r, "queue", |x| {
            (x.running, x.state, x.building, x.paused, x.bugs_wait) =
                (true, State::Waiting, None, None, 0);
        });
        common::flight(&mut r, "queue", |f| *f = InFlight::Nothing);
        r["holds"]["waiting"] = json!({
            "app": "paused by the usage gate; looking again about 16:37",
        });
        let mut h = common::drawn_from(Board::new(r), WIDE);
        tall(&mut h);
        settle(&mut h);
        let texts = texts_and_dots(&h).0;
        let f1 = common::card(&h, "FEATURES IN FLIGHT").frame;
        assert!(
            texts
                .iter()
                .all(|t| !(t.words.contains("Waits for room") && f1.contains_rect(t.rect))),
            "stale gate wait without a gate hold draws no Waits for room chip"
        );
    }
}
