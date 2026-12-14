use crate::queueworld;
use prw_dev::cmds::queueadd::add_job;
use prw_dev::cmds::refactorfind::{find_item, Kind, Measure};
use prw_dev::cmds::systemsday::{
    duplicate_bug, fix_item, systems_check, systems_day, DayWorld, ExistingBug, Real,
    QUEUE_FIX_ITEMS,
};
use prw_dev::reader::systems;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use queueworld::*;
use std::collections::BTreeMap;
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
