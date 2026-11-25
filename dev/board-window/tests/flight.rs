// The In flight of the Features, Bugs, Tests and Refactor lanes, read by the window from made-up files: a queue.log, a ps sample,
// the tmux panes given, real item, session and sleep-note files, and a temp git repo with commits and a tag. Four stages, each
// waiting, running, done, failed or held; a stage that is stuck; the title of a part; what a build cost; the last release. No
// tmux, no real state.
mod common;
use common::{at, commit_files, item_of, session, tag_head, Lanes, LOOPS};
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::flight::{self, Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::parts::PartMark;
use prw_dev::reader::procs::ps_lines;
use prw_dev::reader::shipping::StageState::{self, Done, Failed, Running, Waits};
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Error;
use serde_json::json;

const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\n**Fixed** a thing.\n\n## v1.2.3\n";

/// The world with the item's commit (tagged v1.2.3, with this CHANGELOG) and its file; the commit's hash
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
    // the changed files' tests passed and no ship runs: the check is done, with the time of its parse line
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
    // another lane's fix session is not this lane's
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
    // pushed at 10:29 and bin/release.sh runs for 30 s under no other runner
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
    // the watchdog gave up, then is not running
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
    // its session wrote a step 5 min ago: alive
    w.sessions.runner = vec![session("", "build", "201", 330, "10:25")];
    let build = stage(&item_of(&w.flights(&log), "queue"), StageName::Build);
    assert_eq!((build.state, build.stuck), (Running, false));
    assert_eq!(
        words(&build),
        (Running, "330", "of ~30 min", "ready ~10:30"),
        "past its time and still building"
    );
    // a pause is a wait on purpose
    w.sessions.runner = vec![session("", "build", "201", 330, "")];
    w.held.pause = Some(prw_dev::reader::holds::Pause {
        by: prw_dev::reader::holds::By::You,
        since: Ok("09:00".into()),
        waiting_for: vec![],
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
    let (a, b, c) = (
        at("2026-10-30 05:00").as_second(),
        at("2026-10-30 10:00").as_second(),
        at("2026-10-30 10:30").as_second(),
    );
    w.t.file(
        "state/.mac-sleep",
        &format!("{a} 0\n{b} 18000\n{c} 18000\nnot a note\n"),
    );
    let log = ["05:00 start: The item."];
    assert!(
        !stage(&item_of(&w.flights(&log), "queue"), StageName::Build).stuck,
        "5 h of 5 h 30 min asleep: 30 min awake"
    );
    w.t.file("state/.mac-sleep", &format!("{a} 0\n{b} 3600\n{c} 3600\n"));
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
    assert_eq!(
        building.item,
        "One look across the app, part 2 of 5: the main page's rows"
    );
    assert_eq!(
        building
            .parts
            .as_ref()
            .map(|p| (p.part, p.total, p.list.len())),
        Some((2, Some(5), 5))
    );
    // the part built and handed to its check says its own words, from its commit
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
    // a commit of another title keeps its own words and takes no total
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

/// The last part writes no new item text (the item moves to done/ as it is): once pushed, its line reads built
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
    let last = |f: &Flight| {
        f.parts
            .as_ref()
            .and_then(|p| p.list.last().cloned())
            .expect("a list")
    };
    assert_eq!(
        last(&item_of(&w.flights(&said), "queue")).mark,
        PartMark::Hand,
        "in its check, it is in hand"
    );
    let pushed = format!("10:12   pushed {sha} to main");
    let said = [said[0], said[1], said[2], pushed.as_str()];
    let line = last(&item_of(&w.flights(&said), "queue"));
    assert_eq!(
        (line.mark, line.commit.as_str()),
        (PartMark::Done, s7),
        "pushed, its line is built, with the push's commit"
    );
}

/// A VIP mark on the item in flight (found by its id, not its title) makes its flight VIP: under its part title, and for builder 2
#[test]
fn an_item_marked_vip_is_vip_in_flight_under_its_part_title_and_as_builder_2s() {
    let mut w = Lanes::new("vip", &format!("{LOOPS}  201   200     9:00 claude -p go\n  600     1    10:00 /x/board-window/target/release/prw-dev run loop\n  601   600     9:00 claude -p go\n"));
    w.panes.push(("pr-watch-refactor-2".into(), "600".into()));
    let title = "One look across the app: each section one surface.";
    w.t.item("app", "one-look", json!({"title": title, "size": "L"}));
    w.t.file("queue/items/one-look.md", "Why: x.\nBuilt in five parts. Part 1 built 2026-10-29: the head.\nNext, part 2: the main page's rows (the rows only).\n");
    w.t.item(
        "refactor",
        "second",
        json!({"title": "The second builder's item."}),
    );
    w.sessions.runner = vec![
        session("", "build", "201", 9, ""),
        session("refactor2", "build", "601", 9, ""),
    ];
    let log = [
        format!("10:20 start: {title}"),
        "10:21 [refactor 2] start: The second builder's item.".to_string(),
    ];
    let log: Vec<&str> = log.iter().map(String::as_str).collect();
    let (first, second) = (
        item_of(&w.flights(&log), "queue"),
        item_of(&w.flights(&log), "refactor2"),
    );
    assert_eq!(
        first.item,
        "One look across the app, part 2 of 5: the main page's rows"
    );
    assert!(!first.vip && !second.vip, "no mark, no VIP");
    w.t.file(
        "state/vip-queue.json",
        &json!([{"title": title}]).to_string(),
    );
    w.t.file(
        "state/vip-refactor.json",
        &json!([{"title": "The second builder's item."}]).to_string(),
    );
    let (first, second) = (
        item_of(&w.flights(&log), "queue"),
        item_of(&w.flights(&log), "refactor2"),
    );
    assert!(
        first.vip,
        "the part title is not the item's title: the id says it is marked"
    );
    assert!(
        second.vip,
        "builder 2's item is not in the Rust rows: its id says it is marked"
    );
    // an item that a VIP needs is VIP too
    w.t.file("state/vip-queue.json", "[]");
    w.t.item(
        "refactor",
        "third",
        json!({"title": "A third.", "needs": ["second"]}),
    );
    w.t.file(
        "state/vip-refactor.json",
        &json!([{"title": "A third."}]).to_string(),
    );
    assert!(
        item_of(&w.flights(&log), "refactor2").vip,
        "what the VIP needs counts as VIP"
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
    };
    // building: its session's cost so far; a build like it usually costs the middle of those that finished
    w.sessions.runner = vec![session("", "build", "201", 9, "")];
    w.built = vec![
        ready("runner", 3.0, "abc1234 Another"),
        ready("runner", 9.0, "def5678 Third"),
    ];
    let f = item_of(&w.flights(&["10:20 start: The item."]), "queue");
    assert_eq!((f.units, f.usual), (Some(0.59), Some(6.0)));
    // shipped: the build of its lane whose result starts with its commit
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
    // else the one that names its title
    w.built = vec![ready("runner", 2.5, "zzz9999 The item.")];
    assert_eq!(item_of(&w.flights(&log), "queue").units, Some(2.5));
    // none found: not known, never 0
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
    let f = item_of(&w.flights(&log), "testfix");
    assert_eq!(
        words(&stage(&f, StageName::Release)),
        (Waits, "–", "", "with the next release")
    );
    assert_eq!(stage(&f, StageName::Push).state, Done);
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
        usual: &[],
        watchdog: &w.watchdog,
    };
    let flights = flight::read(&mut Default::default(), &with, w.now);
    let queue = &flights.iter().find(|(k, _)| *k == "queue").unwrap().1;
    assert_eq!(
        queue.as_ref().unwrap_err().to_string(),
        "Push: no word for held"
    );
    assert_eq!(
        flight::unread(&flights),
        ["In flight: Features: Push: no word for held"]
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
            .map_err(|why| why.to_string())
    };
    assert_eq!(
        of(&w.flights(&said), "queue"),
        Ok(InFlight::Released {
            version: "v1.2.3".into(),
            at: Some("10:20".into())
        })
    );
    // the tag holds the commit but no line says when it was cut: no time, never a guess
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
        usual: &[],
        watchdog: &w.watchdog,
    };
    assert!(
        flight::read(&mut Default::default(), &with, w.now).is_empty(),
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
    assert_eq!(
        item_of(&w.flights(&waiting), "testfix").item,
        "Fix a test",
        "nothing newer started: the pushed one"
    );
    let next = [waiting[0], waiting[1], "10:29 [testfix] start: Next test."];
    let f = item_of(&w.flights(&next), "testfix");
    assert_eq!(
        (f.item.as_str(), f.commit.as_str()),
        ("Next test", ""),
        "the next item is in flight"
    );
}

/// The fold of three parts: its JSON names three part files, each with its "What you'll see:" line (part 2's names a test)
fn the_fold(w: &Lanes) {
    let parts = ["items/fold-1.md", "items/fold-2.md", "items/fold-3.md"];
    w.t.item(
        "app",
        "the-item",
        json!({"title": "The item.", "size": "M", "kind": "bug", "content": parts}),
    );
    w.t.file(
        "queue/items/fold-1.md",
        "Why: one.\nWhat you'll see: the first words.\n",
    );
    w.t.file(
        "queue/items/fold-2.md",
        "Why: two.\nWhat you'll see: the second words.\nTest: the_red_one.\n",
    );
    w.t.file("queue/items/fold-3.md", "Why: three.\nWhat you'll see: the third words, which go on and on and on past the sixty character cut.\n");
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
    // no part line yet, or one of an older start: the fold's own title, as before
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
        item("fails cargo: test prw::testsuite a::the_red_one"),
        "The item, 2 of 3 pass · part 2 fails: a::the_red_one"
    );
    assert_eq!(
        item("fails cargo: test prw::testsuite b::other"),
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
fn a_third_bugs_builder_has_its_own_flight() {
    let mut w = Lanes::new("bugs3", &format!("{LOOPS}  700     1    10:00 /x/board-window/target/release/prw-dev run loop\n  701   700     9:00 claude -p go\n"));
    w.panes.push(("pr-watch-bugs-3".into(), "700".into()));
    w.t.item(
        "bugs",
        "third",
        json!({"title": "The third builder's bug."}),
    );
    w.sessions.runner = vec![session("bugs3", "build", "701", 9, "")];
    let flights = w.flights(&["10:21 [bugs 3] start: The third builder's bug."]);
    assert_eq!(item_of(&flights, "bugs3").item, "The third builder's bug");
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
    // the part started at 05:00; its session is 20 minutes old: a fall over to another source began a new one
    w.sessions.runner = vec![session("", "build", "201", 20, "")];
    let log = ["05:00 start: The item.", "10:08   build session: Antigravity stopped partway: it goes on at once as a Claude Code session"];
    assert_eq!(item_of(&w.flights(&log), "queue").since, "05:00");
}
