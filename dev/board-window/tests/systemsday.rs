use crate::queueworld;
use prw_dev::cmds::brokentests::Broken;
use prw_dev::cmds::queueadd::add_job;
use prw_dev::cmds::refactorfind::{find_item, Kind, Measure};
use prw_dev::cmds::systemsday::{
    add_broken, duplicate_bug, duplicate_tests, fix_item, say_error, system_of, systems_check,
    systems_day, tests_item, DayWorld, ExistingBug, Real, MOST_ITEM_TESTS, QUEUE_FIX_ITEMS,
};
use prw_dev::reader::systems;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use queueworld::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;

const HEAD: &str = "a1b2c3d4e5f6a7b8";
const LOG: &str = "/t/sessions/systems-a1b2c3d.log";
const TOOK: &str = "bugs place 1 of 2: after (top), before (end)";
const REFUSED: &str = "not queued: already queued as x";

struct Made {
    head: String,
    kept: String,
    files: Vec<String>,
    answer: BTreeMap<String, String>,
    errors: BTreeMap<String, String>,
    tests: BTreeMap<String, Broken>,
    lists: BTreeMap<String, Vec<String>>,
    topics: BTreeSet<String>,
    opened: Vec<(String, String, String)>,
    open: Vec<ExistingBug>,
    refuse: bool,
    ran: Vec<(String, String)>,
    added: Vec<(String, String, String)>,
    said: Vec<String>,
    calls: Vec<&'static str>,
}

fn answer(of: [&str; 3]) -> BTreeMap<String, String> {
    ["windows", "linux", "macos"]
        .iter()
        .zip(of)
        .map(|(s, a)| (s.to_string(), a.to_string()))
        .collect()
}

fn made(of: [&str; 3]) -> Made {
    let files = vec!["crates/prw/src/main.rs".to_string()];
    Made {
        head: HEAD.to_string(),
        kept: String::new(),
        files,
        answer: answer(of),
        errors: BTreeMap::new(),
        tests: BTreeMap::new(),
        lists: BTreeMap::new(),
        topics: BTreeSet::new(),
        opened: vec![],
        open: vec![],
        refuse: false,
        ran: vec![],
        added: vec![],
        said: vec![],
        calls: vec![],
    }
}

const GREEN: [&str; 3] = ["success", "success", "success"];

impl DayWorld for Made {
    fn head(&mut self) -> String {
        self.head.clone()
    }
    fn seen(&mut self) -> String {
        self.kept.clone()
    }
    fn see(&mut self, sha: &str) {
        self.calls.push("see");
        self.kept = sha.to_string();
    }
    fn changed(&mut self, _sha: &str) -> Vec<String> {
        self.files.clone()
    }
    fn systems(&mut self, sha: &str, log: &str) -> BTreeMap<String, String> {
        self.calls.push("systems");
        self.ran.push((sha.to_string(), log.to_string()));
        self.answer.clone()
    }
    fn system_error(&mut self, system: &str) -> String {
        self.errors.get(system).cloned().unwrap_or_default()
    }
    fn system_tests(&mut self, system: &str) -> Option<Broken> {
        self.tests.get(system).cloned()
    }
    fn listed(&mut self, system: &str) -> Vec<String> {
        self.lists.get(system).cloned().unwrap_or_default()
    }
    fn list(&mut self, system: &str, names: &[String]) {
        self.lists.insert(system.to_string(), names.to_vec());
    }
    fn list_path(&mut self, system: &str) -> String {
        format!("/t/state/systems-{system}-tests.txt")
    }
    fn topic_open(&mut self, topic: &str) -> bool {
        self.topics.contains(topic)
    }
    fn open_topic(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String) {
        self.topics.insert(topic.to_string());
        self.opened
            .push((topic.to_string(), text.to_string(), brief.to_string()));
        (true, "opened".to_string())
    }
    fn systems_log(&mut self, sha: &str) -> String {
        format!("/t/sessions/systems-{}.log", &sha[..7])
    }
    fn open_bugs(&mut self) -> Vec<ExistingBug> {
        self.open
            .iter()
            .map(|b| ExistingBug {
                title: b.title.clone(),
                body: b.body.clone(),
            })
            .collect()
    }
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String) {
        self.calls.push("add");
        self.added
            .push((name.to_string(), text.to_string(), lane.to_string()));
        if self.refuse {
            (false, REFUSED.to_string())
        } else {
            (true, TOOK.to_string())
        }
    }
    fn now(&mut self) -> String {
        "2026-10-30 04:12".to_string()
    }
    fn say(&mut self, line: &str) {
        self.calls.push("say");
        self.said.push(line.to_string());
    }
}

fn checked(of: [&str; 3]) -> (Vec<String>, Vec<String>, String, Vec<String>) {
    let mut w = made(of);
    let found = systems_check(&mut w, HEAD);
    assert_eq!(w.said[0], "systems a1b2c3d: runs on windows, linux, macos");
    assert_eq!(w.ran, [(HEAD.to_string(), LOG.to_string())]);
    (found.bad, found.quiet, found.log, w.said[1..].to_vec())
}

#[test]
fn no_rust_file_changed_starts_no_run_and_keeps_the_head() {
    let mut w = made(GREEN);
    w.kept = "b0b0b0b0b0b0b0b0".to_string();
    w.files = [
        "bin/x.py",
        "dev/README.md",
        "tests/test_x.py",
        "dev/board-window/src/ship/cargo.rs",
    ]
    .map(String::from)
    .to_vec();
    let found = systems_check(&mut w, HEAD);
    assert!(found.bad.is_empty() && found.quiet.is_empty() && found.log.is_empty());
    systems_day(&mut w, true);
    assert!(
        w.ran.is_empty() && w.added.is_empty() && w.said.is_empty(),
        "{:?}",
        w.said
    );
    assert_eq!(w.kept, HEAD);
}

#[test]
fn a_changed_nextest_file_of_the_app_starts_a_run() {
    let mut w = made(["failure", "success", "success"]);
    w.files = vec![".config/nextest.toml".to_string()];
    let found = systems_check(&mut w, HEAD);
    assert_eq!(w.ran, [(HEAD.to_string(), LOG.to_string())]);
    assert_eq!(found.bad, ["windows"]);
}

#[test]
fn each_answer_is_said_and_the_board_reads_the_red_line() {
    let none: Vec<String> = vec![];
    let line = |words: &str| vec![format!("systems a1b2c3d: {words}")];
    assert_eq!(
        checked(GREEN),
        (
            none.clone(),
            none.clone(),
            String::new(),
            line("windows, linux, macos green")
        )
    );
    assert_eq!(
        checked(["failure", "success", "success"]),
        (
            vec!["windows".to_string()],
            none.clone(),
            LOG.to_string(),
            line("fails on windows")
        )
    );
    let silent = (
        none.clone(),
        vec!["linux".to_string()],
        LOG.to_string(),
        line(&format!("no answer from linux (log {LOG})")),
    );
    assert_eq!(checked(["success", "", "success"]), silent);
    let cut = checked(["cancelled", "success", "success"]);
    assert_eq!((cut.0, cut.1), (none.clone(), vec!["windows".to_string()]));
    let mut left_out = made(GREEN);
    left_out.answer.remove("linux");
    assert_eq!(systems_check(&mut left_out, HEAD).quiet, ["linux"]);

    let mut both = made(["failure", "", "success"]);
    let found = systems_check(&mut both, HEAD);
    assert_eq!(
        (found.bad, found.quiet),
        (vec!["windows".to_string()], vec!["linux".to_string()])
    );
    assert_eq!(
        both.said[1..],
        [
            "systems a1b2c3d: fails on windows".to_string(),
            format!("systems a1b2c3d: no answer from linux (log {LOG})")
        ]
    );
    let stamped: Vec<String> = both
        .said
        .iter()
        .map(|l| format!("{} [refactor] {l}", prw_dev::queue::Queue::now()))
        .collect();
    let red = systems::read(&stamped, &jiff::Zoned::now());
    assert_eq!(
        red.iter()
            .map(|r| (r.system.as_str(), r.sha.as_str()))
            .collect::<Vec<_>>(),
        [("windows", "a1b2c3d")]
    );
}

#[test]
fn the_same_head_or_no_head_asks_nothing() {
    let mut same = made(["failure", "success", "success"]);
    same.kept = HEAD.to_string();
    systems_day(&mut same, true);
    assert!(same.ran.is_empty() && same.added.is_empty() && same.said.is_empty());

    let mut no_head = made(GREEN);
    no_head.head = String::new();
    systems_day(&mut no_head, true);
    assert!(no_head.ran.is_empty() && no_head.said.is_empty() && no_head.kept.is_empty());

    let mut twice = made(["failure", "success", "success"]);
    systems_day(&mut twice, true);
    let said = twice.said.len();
    systems_day(&mut twice, true);
    assert_eq!(
        (twice.added.len(), twice.ran.len(), twice.said.len()),
        (1, 1, said)
    );
}

#[test]
fn the_head_is_kept_only_after_the_run() {
    let mut w = made(["failure", "success", "success"]);
    systems_day(&mut w, true);
    assert_eq!(w.calls.last(), Some(&"see"), "{:?}", w.calls);
    assert_eq!(w.calls.iter().filter(|c| **c == "see").count(), 1);
    assert!(w.calls.contains(&"systems") && w.calls.contains(&"add"));
    assert_eq!(w.kept, HEAD);
}

#[test]
fn the_switch_on_queues_one_bugs_item_for_each_red_system() {
    const { assert!(QUEUE_FIX_ITEMS) };
    let mut off = made(["failure", "failure", "success"]);
    systems_day(&mut off, false);
    assert_eq!(off.added, []);
    assert_eq!(
        off.said
            .iter()
            .filter(|l| l.contains("fails on"))
            .collect::<Vec<_>>(),
        ["systems a1b2c3d: fails on windows, linux"]
    );
    assert_eq!(off.kept, HEAD);

    let mut on = made(["failure", "failure", ""]);
    on.errors.insert(
        "windows".to_string(),
        "Test: assertion failed, crates/prw/src/lib.rs:42".to_string(),
    );
    systems_day(&mut on, QUEUE_FIX_ITEMS);
    assert_eq!(
        on.added
            .iter()
            .map(|a| (a.0.as_str(), a.2.as_str()))
            .collect::<Vec<_>>(),
        [
            ("systems-windows-a1b2c3d", "bugs"),
            ("systems-linux-a1b2c3d", "bugs")
        ]
    );
    let (name, title, text) = fix_item(
        "windows",
        HEAD,
        LOG,
        "2026-10-30 04:12",
        "Test: assertion failed, crates/prw/src/lib.rs:42",
    );
    assert_eq!(
        (name.as_str(), title.as_str()),
        ("systems-windows-a1b2c3d", "windows fails on a1b2c3d.")
    );
    assert_eq!(on.added[0].1, text);
    assert!(text.starts_with("**windows fails on a1b2c3d.** *(S · bug)* Found by the check of the three systems on main's head a1b2c3d (2026-10-30 04:12): "), "{text}");
    assert!(
        text.contains("Error: Test: assertion failed, crates/prw/src/lib.rs:42."),
        "{text}"
    );
    assert!(
        text.contains("{DEV_HOME}/sessions/systems-a1b2c3d.log") && !text.contains("/t/"),
        "{text}"
    );
    assert!(
        text.contains("core adapter")
            && text.ends_with(
                "The next check runs after the next release and checks windows again.\n"
            ),
        "{text}"
    );
    assert!(
        on.said.contains(&format!("  windows: {TOOK}"))
            && on.said.contains(&format!("  linux: {TOOK}")),
        "{:?}",
        on.said
    );

    let mut refused = made(["failure", "success", "success"]);
    refused.refuse = true;
    systems_day(&mut refused, true);
    assert!(
        refused.said.contains(&format!("  windows: {REFUSED}")),
        "{:?}",
        refused.said
    );
    assert_eq!(refused.kept, HEAD);
}

#[test]
fn deduplicates_bugs_for_same_system_and_error() {
    let err_a = "Build: mismatched types, crates/prw/src/x.rs:10";
    let err_b = "Test: panic in foo, crates/prw/src/y.rs:20";
    let (_, title_win, body_win) = fix_item(
        "windows",
        "1111111111111111",
        LOG,
        "2026-12-10 04:00",
        err_a,
    );
    let existing = vec![ExistingBug {
        title: title_win.clone(),
        body: body_win.clone(),
    }];
    assert_eq!(
        duplicate_bug(&existing, "windows", err_a),
        Some(title_win.as_str())
    );
    assert_eq!(duplicate_bug(&existing, "windows", err_b), None);
    assert_eq!(duplicate_bug(&existing, "linux", err_a), None);
    assert_eq!(
        duplicate_bug(&existing, "windows", ""),
        Some(title_win.as_str())
    );

    let mut w = made(["failure", "failure", "failure"]);
    w.open = existing;
    w.errors.insert("windows".to_string(), err_a.to_string());
    w.errors.insert("linux".to_string(), err_a.to_string());
    w.errors.insert("macos".to_string(), err_b.to_string());
    systems_day(&mut w, true);
    assert_eq!(
        w.added.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(),
        ["systems-linux-a1b2c3d", "systems-macos-a1b2c3d"]
    );
    assert!(
        w.said
            .contains(&format!("  windows: skipped, already open ({title_win})")),
        "{:?}",
        w.said
    );
}

fn commit(w: &World, files: &[(&str, &str)]) -> String {
    for (path, text) in files {
        fs::create_dir_all(w.clone.join(path).parent().unwrap()).unwrap();
        fs::write(w.clone.join(path), text).unwrap();
    }
    git(&w.clone, &["add", "-A"]);
    git(&w.clone, &["commit", "-q", "-m", "x"]);
    git(&w.clone, &["rev-parse", "HEAD"])
}

fn real(q: prw_dev::queue::Queue) -> Real {
    Real {
        w: Ship::on(q, Lane::of("refactor", "", "", "")),
        errors: BTreeMap::new(),
        broken: BTreeMap::new(),
    }
}

#[test]
fn the_real_world_reads_head_seen_and_changed_on_a_real_git() {
    let w = world("systemsday-real");
    let mut day = real(queue_of(&w.clone));
    assert_eq!(day.head(), git(&w.clone, &["rev-parse", "HEAD"]));
    let other = second(&w);
    fs::write(other.branch.repo.join("b.txt"), "2").unwrap();
    git(&other.branch.repo, &["add", "-A"]);
    git(&other.branch.repo, &["commit", "-q", "-m", "y"]);
    git(&other.branch.repo, &["push", "-q", "origin", "HEAD:main"]);
    assert_eq!(day.head(), git(&other.branch.repo, &["rev-parse", "HEAD"]));

    let lonely = w.tmp.join("lonely");
    git(&w.tmp, &["init", "-q", "--bare", "-b", "main", "none.git"]);
    git(&w.tmp, &["init", "-q", "-b", "main", "lonely"]);
    git(
        &lonely,
        &[
            "remote",
            "add",
            "origin",
            w.tmp.join("none.git").to_str().unwrap(),
        ],
    );
    assert_eq!(real(queue_of(&lonely)).head(), "");

    assert_eq!(day.seen(), "");
    day.see("a1b2c3d4e5f6");
    assert_eq!(
        fs::read_to_string(w.q.tools.join("state/.systems-day")).unwrap(),
        "a1b2c3d4e5f6\n"
    );
    assert_eq!(real(queue_of(&w.clone)).seen(), "a1b2c3d4e5f6");
    fs::remove_file(w.q.tools.join("state/.systems-day")).unwrap();

    let first = commit(&w, &[("crates/a.rs", "1"), ("bin/x.py", "x")]);
    let head = commit(&w, &[("crates/prw/b.rs", "2"), ("dev/y.ts", "y")]);
    assert_eq!(day.changed(&head), ["crates/a.rs", "crates/prw/b.rs"]);
    day.see(&first);
    assert_eq!(day.changed(&head), ["crates/prw/b.rs", "dev/y.ts"]);
    day.see(&head);
    assert_eq!(day.changed(&head), Vec::<String>::new());
    day.see("0123456789abcdef0123456789abcdef01234567");
    assert_eq!(day.changed(&head), ["crates/a.rs", "crates/prw/b.rs"]);
    assert_eq!(
        day.systems_log(&head),
        w.q.tools
            .join(format!("sessions/systems-{}.log", &head[..7]))
            .display()
            .to_string()
    );

    day.w.loud = false;
    day.say("hello systems");
    assert_eq!(day.w.said.borrow().as_slice(), ["hello systems"]);
}

#[test]
fn a_job_s_item_is_queued_with_force_in_its_lane_and_the_add_s_first_line_comes_back() {
    let w = ready("systemsday-add");
    fs::write(
        w.clone.join("DECISIONS.md"),
        "- **[The Refactor lane makes the code better and changes no behaviour (2026-11-08).](decisions/the-refactor-lane-makes-the-code-better-and.md)** — 2026-11-08\n",
    )
    .unwrap();
    let (_, _, text) = fix_item("windows", HEAD, LOG, "2026-10-30 04:12", "");
    let (ok, said) = add_job(&w.q, &text, "bugs", true);
    assert!(ok && said.starts_with("bugs place 1 of 1"), "{said}");
    assert_eq!(
        fs::read_to_string(w.q.tools.join("sessions/windows-fails-on-a1b2c3d.item")).unwrap(),
        text
    );
    assert_eq!(files(&w.q, "bugs"), ["windows-fails-on-a1b2c3d.json"]);

    let lint = Measure {
        kind: Kind::Lint,
        what: "clippy::too_many_lines".to_string(),
        number: 14,
    };
    let (_, _, text) = find_item(&lint, "2026-11-08 04:12").unwrap();
    let (ok, said) = add_job(&w.q, &text, "refactor", false);
    assert!(ok && said.starts_with("refactor place 1 of 1"), "{said}");
    assert_eq!(
        files(&w.q, "refactor"),
        ["clear-the-clippy-pedantic-lint-clippy-to.json"]
    );
    let (ok, said) = add_job(&w.q, &text, "refactor", false);
    assert!(!ok && said.starts_with("not queued:"), "{said}");
    let moved = Measure { number: 15, ..lint };
    let (_, _, text) = find_item(&moved, "2026-11-09 04:12").unwrap();
    let (ok, said) = add_job(&w.q, &text, "refactor", false);
    assert!(!ok && said.contains("already queued"), "{said}");
}

#[test]
fn real_open_bugs_reads_queued_and_parked_bugs() {
    let w = ready("systemsday-open-bugs");
    let err_win = "Build: mismatched types, crates/prw/src/x.rs:10";
    let err_lin = "Test: panic in bar, crates/prw/src/z.rs:5";
    let (_, _, text_win) = fix_item("windows", HEAD, LOG, "2026-12-10 04:00", err_win);
    let (_, _, text_lin) = fix_item("linux", HEAD, LOG, "2026-12-10 04:01", err_lin);
    assert!(add_job(&w.q, &text_win, "bugs", true).0);
    assert!(add_job(&w.q, &text_lin, "bugs", true).0);
    w.q.pairs
        .move_to("bugs/linux-fails-on-a1b2c3d.json", "parked", |item| item)
        .unwrap();

    let mut day = real(w.q.clone());
    let open = day.open_bugs();
    assert_eq!(open.len(), 2);
    assert!(duplicate_bug(&open, "windows", err_win).is_some());
    assert!(duplicate_bug(&open, "linux", err_lin).is_some());
    assert!(duplicate_bug(&open, "macos", err_win).is_none());
}

fn failing(count: usize, hung: usize) -> Broken {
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
    Broken::of(&log)
}

fn broken_windows(count: usize) -> Made {
    let mut w = made(["failure", "success", "success"]);
    w.tests.insert("windows".to_string(), failing(count, 1));
    w
}

fn named(count: usize) -> Vec<String> {
    let mut names: Vec<String> = (0..count)
        .map(|n| format!("prw-app::all::test_{n:02}"))
        .collect();
    names.sort();
    names
}

#[test]
fn one_to_ten_new_failed_tests_open_one_bug_that_names_them_and_the_list_is_kept() {
    assert_eq!(MOST_ITEM_TESTS, 10);
    let mut w = broken_windows(3);
    systems_day(&mut w, true);
    assert!(
        w.said.contains(&format!(
            "systems a1b2c3d: windows: 2 fail, 1 hang, 5 never ran (cut at 45 min), log {LOG}"
        )),
        "{:?}",
        w.said
    );
    assert_eq!(w.added.len(), 1, "{:?}", w.said);
    let (name, title, text) = tests_item("windows", HEAD, LOG, "2026-10-30 04:12", &named(3));
    assert_eq!(
        (w.added[0].0.as_str(), w.added[0].2.as_str()),
        (name.as_str(), "bugs")
    );
    assert_eq!(w.added[0].1, text);
    assert_eq!(title, "windows fails on a1b2c3d.");
    assert!(
        text.starts_with("**windows fails on a1b2c3d.** *(S · bug)*"),
        "{text}"
    );
    for test in named(3) {
        assert!(text.contains(&test), "{text}");
    }
    assert!(
        text.contains("{DEV_HOME}/sessions/systems-a1b2c3d.log"),
        "{text}"
    );
    assert_eq!(w.opened, []);
    assert_eq!(w.lists["windows"], named(3));
}

#[test]
fn no_new_failed_test_says_the_line_and_opens_nothing() {
    let mut w = broken_windows(3);
    w.lists.insert("windows".to_string(), named(3));
    systems_day(&mut w, true);
    assert!(
        w.said.iter().any(|l| l.contains("windows: 2 fail, 1 hang")),
        "{:?}",
        w.said
    );
    assert!(w.added.is_empty() && w.opened.is_empty(), "{:?}", w.said);
}

#[test]
fn more_than_ten_new_failed_tests_open_a_waiting_topic_with_the_list_and_no_item() {
    let mut w = broken_windows(MOST_ITEM_TESTS + 1);
    systems_day(&mut w, true);
    assert!(w.added.is_empty(), "{:?}", w.added);
    assert_eq!(w.opened.len(), 1);
    let (topic, text, brief) = &w.opened[0];
    assert_eq!(topic, "systems-windows");
    assert!(text.starts_with("# systems-windows\n"), "{text}");
    assert!(text.contains("State: open. Opened: 2026-10-30"), "{text}");
    assert!(
        text.contains("/t/state/systems-windows-tests.txt"),
        "{text}"
    );
    assert!(
        brief.contains("/t/state/systems-windows-tests.txt"),
        "{brief}"
    );
    assert!(brief.contains("queued item"), "{brief}");
    assert_eq!(w.lists["windows"].len(), MOST_ITEM_TESTS + 1);

    let mut open = broken_windows(MOST_ITEM_TESTS + 1);
    open.topics.insert("systems-windows".to_string());
    systems_day(&mut open, true);
    assert!(open.opened.is_empty() && open.added.is_empty());
    assert!(
        open.said.contains(&format!(
            "  windows: {} new, topic systems-windows is open",
            MOST_ITEM_TESTS + 1
        )),
        "{:?}",
        open.said
    );
}

#[test]
fn an_open_system_topic_opens_no_bug_even_with_ten_or_fewer_new_tests() {
    let mut w = broken_windows(2);
    w.topics.insert("systems-windows".to_string());
    systems_day(&mut w, true);
    assert!(w.added.is_empty(), "{:?}", w.added);
    assert!(w.opened.is_empty(), "{:?}", w.opened);
    assert_eq!(w.lists["windows"], named(2));
    assert!(
        w.said
            .contains(&"  windows: 2 new, topic systems-windows is open".to_string()),
        "{:?}",
        w.said
    );
}

#[test]
fn the_same_list_at_the_next_head_opens_nothing_again() {
    let mut w = broken_windows(MOST_ITEM_TESTS + 1);
    systems_day(&mut w, true);
    w.head = "b1b2c3d4e5f6a7b8".to_string();
    w.topics.clear();
    systems_day(&mut w, true);
    assert_eq!((w.opened.len(), w.added.len()), (1, 0));
}

#[test]
fn a_test_already_named_by_an_open_bug_opens_no_second_one_whatever_the_error_text() {
    let (_, title, text) = tests_item(
        "windows",
        "1111111111111111",
        LOG,
        "2026-12-10 04:00",
        &named(1),
    );
    let open = vec![ExistingBug {
        title: title.clone(),
        body: text,
    }];
    assert_eq!(
        duplicate_tests(&open, "windows", &named(1)),
        Some(title.as_str())
    );
    assert_eq!(duplicate_tests(&open, "linux", &named(1)), None);
    assert_eq!(duplicate_tests(&open, "windows", &named(2)), None);

    let mut w = broken_windows(1);
    w.tests.insert("windows".to_string(), failing(1, 0));
    w.open = open;
    systems_day(&mut w, true);
    assert!(w.added.is_empty(), "{:?}", w.added);
    assert!(
        w.said
            .contains(&format!("  windows: skipped, already open ({title})")),
        "{:?}",
        w.said
    );
}

#[test]
fn a_bad_test_that_never_ran_in_a_cut_run_stays_listed_and_is_not_new_when_it_is_bad_again() {
    let mut w = broken_windows(2);
    systems_day(&mut w, true);
    assert_eq!(w.added.len(), 1);
    w.head = "b1b2c3d4e5f6a7b8".to_string();
    w.answer = answer(["cancelled", "success", "success"]);
    w.tests.clear();
    systems_day(&mut w, true);
    assert_eq!(w.lists["windows"], named(2));
    assert_eq!(w.added.len(), 1);
    w.head = "c1b2c3d4e5f6a7b8".to_string();
    w.answer = answer(["failure", "success", "success"]);
    w.tests.insert("windows".to_string(), failing(2, 1));
    systems_day(&mut w, true);
    assert_eq!(w.added.len(), 1, "{:?}", w.said);
}

#[test]
fn a_failure_with_no_failed_test_in_its_log_is_today_s_item_and_the_list_stays() {
    let mut w = made(["failure", "success", "success"]);
    w.lists.insert("windows".to_string(), named(2));
    w.errors.insert(
        "windows".to_string(),
        "Clippy: unused, crates/a.rs:1".to_string(),
    );
    systems_day(&mut w, true);
    let (_, _, text) = fix_item(
        "windows",
        HEAD,
        LOG,
        "2026-10-30 04:12",
        "Clippy: unused, crates/a.rs:1",
    );
    assert_eq!(w.added.len(), 1);
    assert_eq!(w.added[0].1, text);
    assert_eq!(w.lists["windows"], named(2));
}

#[test]
fn a_green_system_empties_its_list_and_a_silent_one_keeps_it() {
    let mut w = made(["success", "", "success"]);
    w.lists.insert("windows".to_string(), named(2));
    w.lists.insert("linux".to_string(), named(1));
    systems_day(&mut w, true);
    assert_eq!(w.lists["windows"], Vec::<String>::new());
    assert_eq!(w.lists["linux"], named(1));
}

#[test]
fn a_job_is_a_job_of_the_system_its_name_starts_with() {
    assert_eq!(system_of("windows"), "windows");
    assert_eq!(system_of("macos-1"), "macos");
    assert_eq!(system_of("macos-2"), "macos");
}

#[test]
fn the_errors_of_both_halves_of_a_system_are_kept_together_and_never_twice() {
    let mut errors = BTreeMap::new();
    say_error(&mut errors, "macos", "Clippy: unused, a.rs:1");
    say_error(&mut errors, "macos", "Test: boom");
    say_error(&mut errors, "macos", "Test: boom");
    say_error(&mut errors, "linux", "Test: other");
    assert_eq!(errors["macos"], "Clippy: unused, a.rs:1; Test: boom");
    assert_eq!(errors["linux"], "Test: other");
}

#[test]
fn the_broken_tests_of_both_halves_of_a_system_are_one_list() {
    let line = |name: &str| {
        format!("2026-12-17T06:00:00.1234567Z         FAIL [   0.280s] (  1/2) prw-app::all {name}\n2026-12-17T06:00:01.1234567Z     Summary [   1.000s] 2 tests run: 1 passed, 1 failed, 0 skipped\n2026-12-17T06:00:02.1234567Z         FAIL [   0.280s] (  1/2) prw-app::all {name}\n")
    };
    let mut all = BTreeMap::new();
    add_broken(&mut all, "macos", Broken::of(&line("one")));
    add_broken(&mut all, "macos", Broken::of(&line("two")));
    assert_eq!(
        all["macos"].names(),
        ["prw-app::all::one", "prw-app::all::two"]
    );
}
