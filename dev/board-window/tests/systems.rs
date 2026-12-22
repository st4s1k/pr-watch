use crate::queueworld;
use jiff::civil::{date, Date};
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::githubrun::Step;
use prw_dev::reader::systems as board;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use prw_dev::testsjob::actions::{ActionsJob, ActionsRun};
use prw_dev::testsjob::item::Item;
use prw_dev::testsjob::systems::{
    Answer, BrokenList, OpenBug, System, SystemAnswer, SystemsReport, SystemsWorld, MOST_ITEM_TESTS,
};
use prw_dev::testsjob::world::Real;
use prw_dev::testsjob::JobWorld;
use prw_dev::Error;
use queueworld::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;

const HEAD: &str = "a1b2c3d4e5f6a7b8";
const NEXT: &str = "b1b2c3d4e5f6a7b8";
const NIGHT: Date = date(2026, 10, 30);
const SUITE_LOG: &str = "/t/sessions/suite-a1b2c3d.log";
const LOG: &str = "/t/sessions/systems-a1b2c3d-2026-10-30.log";
const REFUSED: &str = "not queued: already queued as 7";
const TOOK: &str = "bugs place 1 of 2: after (top), before (end)";
const CLIPPY: &str = "2026-11-07T18:43:09.1Z error: method `options` is never used\n\
2026-11-07T18:43:09.1Z   --> crates/core/src/notify.rs:27:5\n";
const CLIPPY_SAID: &str = "Clippy: method `options` is never used, crates/core/src/notify.rs:27";

#[derive(Default)]
struct Made {
    lists: BTreeMap<&'static str, Vec<String>>,
    list_unread: bool,
    refuses: bool,
    topics: BTreeSet<String>,
    opened: Vec<(String, String, String)>,
    open: Vec<(String, String)>,
    added: Vec<(Item, String)>,
    said: Vec<String>,
}

impl JobWorld for Made {
    fn now(&mut self) -> Zoned {
        date(2026, 10, 30)
            .at(4, 12, 0, 0)
            .to_zoned(TimeZone::system())
            .unwrap()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn add(&mut self, item: &Item, lane: &str) -> (bool, String) {
        self.added.push((item.clone(), lane.to_string()));
        if self.refuses {
            return (false, REFUSED.to_string());
        }
        (true, TOOK.to_string())
    }
}

impl SystemsWorld for Made {
    fn listed(&mut self, system: System) -> Result<Vec<String>, Error> {
        if self.list_unread {
            return Err(Error::Unread("the list cannot be read".into()));
        }
        Ok(self.lists.get(system.name()).cloned().unwrap_or_default())
    }
    fn list(&mut self, system: System, names: &[String]) {
        self.lists.insert(system.name(), names.to_vec());
    }
    fn list_path(&mut self, system: System) -> String {
        format!("/t/state/systems-{}-tests.txt", system.name())
    }
    fn topic_open(&mut self, topic: &str) -> bool {
        self.topics.contains(topic)
    }
    fn open_topic(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String) {
        if self.refuses {
            return (false, REFUSED.to_string());
        }
        self.topics.insert(topic.to_string());
        self.opened
            .push((topic.to_string(), text.to_string(), brief.to_string()));
        (true, "opened".to_string())
    }
    fn open_bugs(&mut self) -> Vec<OpenBug> {
        self.open
            .iter()
            .map(|(title, body)| OpenBug {
                title: title.clone(),
                body: body.clone(),
            })
            .collect()
    }
}

fn job(name: &str, conclusion: &str, failed_step: &str, log: &str) -> ActionsJob {
    ActionsJob {
        name: name.into(),
        conclusion: conclusion.into(),
        steps: vec![Step {
            name: failed_step.into(),
            conclusion: "failure".into(),
        }],
        log: log.into(),
    }
}

fn green(name: &str) -> ActionsJob {
    ActionsJob {
        name: name.into(),
        conclusion: "success".into(),
        steps: vec![],
        log: "2026-12-17T06:00:00.1Z     Summary [ 1.0s] 9 tests run: 9 passed\n".into(),
    }
}

fn night(sha: &str, windows: ActionsJob, linux: ActionsJob) -> ActionsRun {
    run_of(
        sha,
        &[windows, linux, green("macos-1"), green("macos-2")],
        vec![],
    )
}

fn run_of(sha: &str, jobs: &[ActionsJob], failed: Vec<String>) -> ActionsRun {
    ActionsRun {
        id: "9001".into(),
        night: NIGHT,
        sha: sha.into(),
        passed: failed.is_empty(),
        incomplete: false,
        tests: None,
        failed,
        systems: SystemAnswer::all_of(jobs),
        log: SUITE_LOG.into(),
        systems_log: LOG.into(),
    }
}

fn cut_log(failed: usize, hung: usize) -> String {
    let count = failed + hung;
    let mut log = format!(
        "2026-12-17T06:00:00.1Z     Starting {} tests across 1 binaries\n",
        count + 5
    );
    for n in 0..count {
        let kind = if n < hung { "TIMEOUT" } else { "FAIL" };
        let _ = writeln!(
            log,
            "2026-12-17T06:00:01.1Z {kind:>12} [   1.0s] ({:>3}/{}) prw-app::all test_{n:02}",
            n + 1,
            count + 5
        );
    }
    log.push_str("2026-12-17T06:45:00.1Z ##[error]The operation was canceled.\n");
    log
}

fn cut_windows(sha: &str, failed: usize, hung: usize) -> ActionsRun {
    night(
        sha,
        job("windows", "cancelled", "", &cut_log(failed, hung)),
        green("linux"),
    )
}

fn named(count: usize) -> Vec<String> {
    (0..count)
        .map(|n| format!("prw-app::all::test_{n:02}"))
        .collect()
}

#[test]
fn a_night_that_cut_only_windows_queues_one_item_with_its_new_tests_and_the_next_night_none() {
    let mut w = Made::default();
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 2, 1));
    assert_eq!(
        w.said,
        [
            "systems a1b2c3d: fails on windows".to_string(),
            format!(
                "systems a1b2c3d: windows: 2 fail, 1 hang, 5 never ran (cut at 45 min), log {LOG}"
            ),
            format!("  windows: {TOOK}"),
        ]
    );
    let [(item, lane)] = &w.added[..] else {
        panic!("{:?}", w.added);
    };
    assert_eq!(lane, "bugs");
    assert_eq!(item.title, "windows fails on a1b2c3d (2026-10-30).");
    assert!(
        item.text.starts_with("**windows fails on a1b2c3d (2026-10-30).** *(S · bug)* Found by the check of the three systems on main's head a1b2c3d (2026-10-30 04:12): 3 tests fail or hang on windows"),
        "{}",
        item.text
    );
    for part in named(3).iter().map(String::as_str).chain([
        "{DEV_HOME}/sessions/systems-a1b2c3d-2026-10-30.log",
        "core adapter",
        "The next nightly run checks windows again.",
    ]) {
        assert!(item.text.contains(part), "no {part} in {}", item.text);
    }
    assert_eq!(w.lists["windows"], named(3));

    SystemsReport::tell(&mut w, &cut_windows(NEXT, 2, 1));
    assert_eq!((w.added.len(), w.opened.len()), (1, 0));
}

#[test]
fn tests_whose_item_or_topic_is_refused_are_queued_the_next_night() {
    for count in [2, 11] {
        let mut w = Made {
            refuses: true,
            ..Made::default()
        };
        SystemsReport::tell(&mut w, &cut_windows(HEAD, count, 0));
        assert_eq!(w.said.last().unwrap(), &format!("  windows: {REFUSED}"));
        assert!(
            !w.lists.contains_key("windows"),
            "refused tests are not known"
        );

        w.refuses = false;
        w.added.clear();
        SystemsReport::tell(&mut w, &cut_windows(HEAD, count, 0));
        assert_eq!(w.added.len() + w.opened.len(), 1, "{:?}", w.said);
        assert_eq!(w.lists["windows"], named(count));
    }
}

#[test]
fn a_list_that_cannot_be_read_queues_nothing_and_is_not_written_over() {
    let mut w = Made {
        list_unread: true,
        ..Made::default()
    };
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 11, 0));
    assert!(w.added.is_empty() && w.opened.is_empty() && !w.lists.contains_key("windows"));
    assert_eq!(
        w.said.last().unwrap(),
        "  windows: no item, its list was not read: the list cannot be read"
    );
}

#[test]
fn more_than_ten_new_tests_open_the_topic_once_and_no_item() {
    let mut w = Made::default();
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 11, 0));
    assert_eq!(MOST_ITEM_TESTS, 10);
    let [(topic, text, brief)] = &w.opened[..] else {
        panic!("{:?}", w.opened);
    };
    assert_eq!(topic, "systems-windows");
    assert!(
        text.starts_with("# systems-windows\n\nState: open. Opened: 2026-10-30\n"),
        "{text}"
    );
    let list = "/t/state/systems-windows-tests.txt";
    assert!(text.contains(list) && brief.contains(list), "{text}{brief}");
    assert_eq!(w.lists["windows"], named(11));

    SystemsReport::tell(&mut w, &cut_windows(NEXT, 12, 0));
    assert_eq!(w.opened.len(), 1);
    assert!(
        w.said
            .contains(&"  windows: 1 new, topic systems-windows is open".to_string()),
        "{:?}",
        w.said
    );
    w.topics.clear();
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 12, 0));
    assert_eq!((w.opened.len(), w.added.len()), (1, 0));
}

#[test]
fn a_linux_job_that_fails_in_clippy_queues_an_item_with_its_error_and_its_list_stays() {
    let mut w = Made::default();
    w.lists.insert("linux", named(2));
    let run = night(
        HEAD,
        green("windows"),
        job("linux", "failure", "Clippy", CLIPPY),
    );
    SystemsReport::tell(&mut w, &run);
    assert_eq!(w.added.len(), 1, "{:?}", w.said);
    let (item, lane) = &w.added[0];
    assert_eq!(
        (item.title.as_str(), lane.as_str()),
        ("linux fails on a1b2c3d (2026-10-30).", "bugs")
    );
    assert!(
        item.text.contains(&format!("Error: {CLIPPY_SAID}.")),
        "{}",
        item.text
    );
    assert_eq!(
        w.said[..2],
        [
            "systems a1b2c3d: fails on linux".to_string(),
            format!("systems a1b2c3d: linux: {CLIPPY_SAID}"),
        ]
    );
    assert_eq!(w.lists["linux"], named(2));
}

#[test]
fn an_open_bug_with_the_same_cause_on_the_same_system_is_not_queued_again() {
    let clippy = |windows: bool| {
        let red = |name: &str| job(name, "failure", "Clippy", CLIPPY);
        if windows {
            night(NEXT, red("windows"), green("linux"))
        } else {
            night(NEXT, green("windows"), red("linux"))
        }
    };
    let open = |w: &Made| vec![(w.added[0].0.title.clone(), w.added[0].0.text.clone())];
    let mut first = Made::default();
    SystemsReport::tell(&mut first, &clippy(true));
    let mut w = Made {
        open: open(&first),
        ..Made::default()
    };
    SystemsReport::tell(&mut w, &clippy(true));
    assert_eq!(w.added.len(), 0);
    assert!(
        w.said.contains(
            &"  windows: skipped, already open (windows fails on b1b2c3d (2026-10-30).)"
                .to_string()
        ),
        "{:?}",
        w.said
    );
    SystemsReport::tell(&mut w, &clippy(false));
    assert_eq!(w.added.len(), 1, "another system is another bug");
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 1, 0));
    assert_eq!(w.added.len(), 2, "another cause is another bug");

    let mut first = Made::default();
    SystemsReport::tell(&mut first, &cut_windows(HEAD, 1, 0));
    let mut w = Made {
        open: open(&first),
        ..Made::default()
    };
    SystemsReport::tell(&mut w, &cut_windows(NEXT, 1, 0));
    assert_eq!(w.added.len(), 0, "the open bug names the test");
    let mut w = Made {
        open: open(&first),
        ..Made::default()
    };
    SystemsReport::tell(&mut w, &cut_windows(NEXT, 2, 0));
    assert_eq!(w.added.len(), 1, "one of the two tests is in no bug");
}

#[test]
fn a_green_system_empties_its_list_and_a_silent_one_keeps_it() {
    let mut w = Made::default();
    w.lists.insert("windows", named(2));
    w.lists.insert("linux", named(1));
    let silent = job(
        "linux",
        "cancelled",
        "",
        "2026-12-17T06:43:25.1Z ##[error]The operation was canceled.",
    );
    SystemsReport::tell(&mut w, &night(HEAD, green("windows"), silent));
    assert_eq!(w.lists["windows"], Vec::<String>::new());
    assert_eq!(w.lists["linux"], named(1));
    assert_eq!(
        w.said,
        [format!("systems a1b2c3d: no answer from linux (log {LOG})")]
    );
}

#[test]
fn a_bad_test_that_never_ran_in_a_cut_run_stays_listed_and_is_not_new_when_it_is_bad_again() {
    let mut w = Made::default();
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 2, 0));
    SystemsReport::tell(&mut w, &cut_windows(NEXT, 1, 0));
    assert_eq!(w.lists["windows"], named(2));
    SystemsReport::tell(&mut w, &cut_windows(HEAD, 2, 0));
    assert_eq!(w.added.len(), 1, "{:?}", w.said);
}

#[test]
fn a_mac_failure_the_tests_job_queues_itself_is_said_and_gets_no_second_item() {
    let mut w = Made::default();
    w.lists.insert("macos", named(1));
    let jobs = [
        green("windows"),
        green("linux"),
        green("macos-1"),
        job("macos-2", "failure", "Test", &cut_log(1, 0)),
    ];
    let failed = vec!["FAIL prw-app::all::test_00: boom".to_string()];
    SystemsReport::tell(&mut w, &run_of(HEAD, &jobs, failed));
    assert_eq!(w.said, ["systems a1b2c3d: fails on macos"]);
    assert!(w.added.is_empty() && w.opened.is_empty());
    assert_eq!(w.lists["macos"], named(1));
}

#[test]
fn a_cut_mac_half_with_failed_tests_which_the_tests_job_skips_gets_its_item_here() {
    let mut w = Made::default();
    let jobs = [
        green("windows"),
        green("linux"),
        green("macos-1"),
        job("macos-2", "cancelled", "", &cut_log(1, 0)),
    ];
    SystemsReport::tell(&mut w, &run_of(HEAD, &jobs, vec![]));
    assert_eq!(w.added.len(), 1);
    assert_eq!(w.added[0].0.title, "macos fails on a1b2c3d (2026-10-30).");
}

#[test]
fn the_board_reads_the_red_line_and_a_green_night_is_one_line() {
    let mut w = Made::default();
    SystemsReport::tell(&mut w, &night(HEAD, green("windows"), green("linux")));
    assert_eq!(w.said, ["systems a1b2c3d: windows, linux, macos green"]);

    SystemsReport::tell(&mut w, &cut_windows(HEAD, 1, 0));
    let stamped: Vec<String> = w
        .said
        .iter()
        .map(|line| format!("{} [tests] {line}", prw_dev::queue::Queue::now()))
        .collect();
    let red: Vec<(String, String)> = board::read(&stamped, &Zoned::now())
        .into_iter()
        .map(|red| (red.system, red.sha))
        .collect();
    assert_eq!(red, [("windows".to_string(), "a1b2c3d".to_string())]);
}

fn mac_of(one: ActionsJob, two: ActionsJob) -> Answer {
    let [_, _, mac] = &SystemAnswer::all_of(&[one, two])[..] else {
        panic!("three systems");
    };
    assert_eq!(mac.system, System::Macos);
    mac.answer.clone()
}

#[test]
fn the_answers_of_both_halves_of_a_system_are_one() {
    let clippy = |name: &str| job(name, "failure", "Clippy", CLIPPY);
    let no_log = |name: &str| job(name, "failure", "Test", "");
    assert_eq!(mac_of(green("macos-1"), green("macos-2")), Answer::Green);
    assert_eq!(
        mac_of(green("macos-1"), job("macos-2", "cancelled", "", "")),
        Answer::Silent
    );
    assert_eq!(
        mac_of(clippy("macos-1"), clippy("macos-2")),
        Answer::Error(CLIPPY_SAID.to_string()),
        "the same error once"
    );
    assert_eq!(
        mac_of(clippy("macos-1"), no_log("macos-2")),
        Answer::Error(format!("{CLIPPY_SAID}; no log for macos-2"))
    );
    let half = |name: &str, test: &str| {
        let log = cut_log(1, 0).replace("test_00", test);
        job(name, "timed_out", "", &log)
    };
    let Answer::Broken(broken) = mac_of(half("macos-1", "one"), half("macos-2", "two")) else {
        panic!("broken tests are the answer");
    };
    assert_eq!(broken.names(), ["prw-app::all::one", "prw-app::all::two"]);
}

#[test]
fn a_system_with_no_job_in_the_run_has_no_answer() {
    let answers: Vec<Answer> = SystemAnswer::all_of(&[green("windows")])
        .into_iter()
        .map(|one| one.answer)
        .collect();
    assert_eq!(answers, [Answer::Green, Answer::Silent, Answer::Silent]);
}

#[test]
fn the_list_of_a_system_is_one_file_written_whole_and_read_back() {
    let dir = std::env::temp_dir().join(format!("brokenlist-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let list = BrokenList::of(&dir);
    assert_eq!(list.read(System::Windows).unwrap(), Vec::<String>::new());
    list.write(System::Windows, &named(2));
    list.write(System::Linux, &named(1));
    assert_eq!(list.read(System::Windows).unwrap(), named(2));
    assert_eq!(list.read(System::Linux).unwrap(), named(1));
    assert_eq!(
        fs::read_to_string(dir.join("state/systems-windows-tests.txt")).unwrap(),
        "prw-app::all::test_00\nprw-app::all::test_01\n"
    );
    assert_eq!(fs::read_dir(dir.join("state")).unwrap().count(), 2);
    list.write(System::Windows, &[]);
    fs::create_dir(list.path(System::Macos)).unwrap();
    assert!(
        list.read(System::Macos).is_err(),
        "a list that cannot be read is not an empty one"
    );
    assert_eq!(list.read(System::Windows).unwrap(), Vec::<String>::new());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_real_world_queues_the_items_and_reads_the_queued_and_parked_ones() {
    let w = ready("systems-real");
    let mut ship = Ship::on(w.q.clone(), Lane::of("", "", "", ""));
    ship.loud = false;
    let mut real = Real::on(ship);
    let red = |name: &str| job(name, "failure", "Clippy", CLIPPY);
    let run = night(HEAD, red("windows"), red("linux"));
    SystemsReport::tell(&mut real, &run);
    assert_eq!(
        files(&w.q, "bugs"),
        [
            "linux-fails-on-a1b2c3d-2026-10-30.json",
            "windows-fails-on-a1b2c3d-2026-10-30.json"
        ]
    );
    w.q.pairs
        .move_to(
            "bugs/linux-fails-on-a1b2c3d-2026-10-30.json",
            "parked",
            |item| item,
        )
        .unwrap();
    assert_eq!(real.open_bugs().len(), 2);

    SystemsReport::tell(
        &mut real,
        &ActionsRun {
            sha: NEXT.into(),
            ..run
        },
    );
    assert_eq!(
        files(&w.q, "bugs"),
        ["windows-fails-on-a1b2c3d-2026-10-30.json"]
    );
}

#[test]
fn a_second_night_on_the_same_head_queues_its_own_item() {
    let w = ready("systems-same-head");
    let mut ship = Ship::on(w.q.clone(), Lane::of("", "", "", ""));
    ship.loud = false;
    let mut real = Real::on(ship);
    SystemsReport::tell(&mut real, &cut_windows(HEAD, 1, 0));
    let next = ActionsRun {
        night: date(2026, 10, 31),
        ..cut_windows(HEAD, 2, 0)
    };
    SystemsReport::tell(&mut real, &next);
    assert_eq!(
        files(&w.q, "bugs"),
        [
            "windows-fails-on-a1b2c3d-2026-10-30.json",
            "windows-fails-on-a1b2c3d-2026-10-31.json"
        ]
    );
    assert_eq!(real.listed(System::Windows).unwrap(), named(2));
}

#[test]
fn a_topic_whose_dig_is_refused_is_left_as_it_was() {
    let w = ready("systems-topic-refused");
    let mut ship = Ship::on(w.q.clone(), Lane::of("", "", "", ""));
    ship.loud = false;
    let mut real = Real::on(ship);
    let topic = "systems-windows";
    let run = cut_windows(HEAD, 11, 0);
    SystemsReport::tell(&mut real, &run);
    assert!(real.topic_open(topic));
    let file = w.q.tools.join("topics/systems-windows.md");
    let closed = fs::read_to_string(&file)
        .unwrap()
        .replace("State: open", "State: closed");
    BrokenList::of(&w.q.tools).write(System::Windows, &[]);

    for before in [None, Some(closed.as_str())] {
        match before {
            Some(text) => fs::write(&file, text).unwrap(),
            None => fs::remove_file(&file).unwrap(),
        }
        SystemsReport::tell(&mut real, &run);
        assert_eq!(fs::read_to_string(&file).ok().as_deref(), before);
        assert!(!real.topic_open(topic), "its dig is there already");
        assert_eq!(real.listed(System::Windows).unwrap(), Vec::<String>::new());
    }
}
