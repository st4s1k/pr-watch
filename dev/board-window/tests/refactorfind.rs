use crate::queueworld::{files, ready};
use prw_dev::cmds::queueadd::add_job;
use prw_dev::cmds::refactorfind::{
    counted_files, find_item, finder_pass, finder_pass_now, functions_of, lints_of, read_answer,
    repaired_of, start, unused_of, worst_crates, worst_first, FinderWorld, Kind, Measure,
    RefactorAudit, SilentDrops, CLIPPY_ARGS, MOST_ITEMS,
};
use prw_dev::control::SessionHost;
use prw_dev::reader::jobclock::{DAY, WEEK};
use prw_dev::session::End;
use prw_dev::watchdog::daily::FINDER;
use std::cell::RefCell;
use std::fs;
use std::path::Path;

struct Made {
    queued: usize,
    measures: Option<Vec<Measure>>,
    added: Vec<(String, String, String)>,
    said: Vec<String>,
    refuse: usize,
    unread: Vec<String>,
    seconds: i64,
    last_read: i64,
    last_diff_read: i64,
    recent_diff: String,
    reply: Option<String>,
    sessions: usize,
    prompts: Vec<String>,
    paused: bool,
    stamped: Option<i64>,
    diff_stamped: Option<i64>,
    needs_let_underscore_lint: bool,
}

fn made(queued: usize, measures: Option<Vec<Measure>>) -> Made {
    Made {
        queued,
        measures,
        added: vec![],
        said: vec![],
        refuse: 0,
        unread: vec![],
        seconds: 1_000_000,
        last_read: 1_000_000,
        last_diff_read: 1_000_000,
        recent_diff: String::new(),
        reply: None,
        sessions: 0,
        prompts: vec![],
        paused: false,
        stamped: None,
        diff_stamped: None,
        needs_let_underscore_lint: false,
    }
}

fn measure(kind: Kind, what: &str, number: u64) -> Measure {
    Measure {
        kind,
        what: what.to_string(),
        number,
    }
}

fn fixture() -> Vec<Measure> {
    vec![
        measure(Kind::Lint, "clippy::too_many_lines", 14),
        measure(Kind::File, "crates/core/src/big.rs", 1800),
        measure(Kind::Unused, "prw-unused", 0),
        measure(Kind::Function, "run_all", 210),
        measure(Kind::Lint, "clippy::must_use_candidate", 9),
    ]
}

impl FinderWorld for Made {
    fn queued(&mut self) -> usize {
        self.queued
    }
    fn measures(&mut self) -> Vec<Measure> {
        self.measures.take().expect("read the measures")
    }
    fn unread(&mut self) -> Vec<String> {
        self.unread.clone()
    }
    fn paused(&mut self) -> bool {
        self.paused
    }
    fn seconds(&mut self) -> i64 {
        self.seconds
    }
    fn last_read(&mut self) -> i64 {
        self.last_read
    }
    fn read_done(&mut self, at: i64) {
        (self.last_read, self.stamped) = (at, Some(at));
    }
    fn last_diff_read(&mut self) -> i64 {
        self.last_diff_read
    }
    fn diff_read_done(&mut self, at: i64) {
        (self.last_diff_read, self.diff_stamped) = (at, Some(at));
    }
    fn recent_diff(&mut self) -> String {
        self.recent_diff.clone()
    }
    fn decisions(&mut self) -> String {
        "- **The Refactor lane makes the code better and changes no behaviour**\n\
         - **New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).**\n"
            .to_string()
    }
    fn places(&mut self) -> (String, String) {
        ("dev".to_string(), "repo".to_string())
    }
    fn read(&mut self, task: &str) -> Option<String> {
        self.sessions += 1;
        self.prompts.push(task.to_string());
        self.reply.clone()
    }
    fn add(&mut self, name: &str, text: &str, lane: &str) -> (bool, String) {
        if self.refuse > 0 {
            self.refuse -= 1;
            return (false, "not queued: already queued".to_string());
        }
        self.added
            .push((name.to_string(), text.to_string(), lane.to_string()));
        (true, "refactor place 1 of 1".to_string())
    }
    fn now(&mut self) -> String {
        "2026-11-08 04:12".to_string()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn needs_let_underscore_lint(&mut self) -> bool {
        self.needs_let_underscore_lint
    }
}

#[test]
fn an_empty_lane_gets_the_first_three_measures_with_a_number() {
    let mut w = made(0, Some(fixture()));
    finder_pass(&mut w);
    assert_eq!(w.added.len(), MOST_ITEMS);
    let names: Vec<&str> = w.added.iter().map(|a| a.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "refactor-find-lint-clippy-too-many-lines",
            "refactor-find-file-crates-core-src-big-rs",
            "refactor-find-function-run-all"
        ]
    );
    let lint = "**Clear the clippy pedantic lint clippy::too_many_lines.** *(S · refactor)* Found by the finder pass (2026-11-08 04:12), \
                measure: lint clippy::too_many_lines, 14. It changes no behaviour: the tests pass unchanged.\nGain: 14 lints cleared; say the new number in the commit.\n\
                Follows: DECISIONS \"The Refactor lane makes the code better and changes no behaviour\"\n";
    assert_eq!(w.added[0].1, lint);
    assert!(
        w.added[1]
            .1
            .starts_with("**Split crates/core/src/big.rs.** *(S · refactor)* ")
            && w.added[1]
                .1
                .contains("Gain: 1800 lines in the biggest file go down;")
    );
    assert!(
        w.added[2]
            .1
            .starts_with("**Cut run_all into smaller functions.** ")
            && w.added[2]
                .1
                .contains("Gain: 210 lines in the biggest function go down;")
    );
    assert_eq!(
        w.said[0],
        "finder: Clear the clippy pedantic lint clippy::too_many_lines. refactor place 1 of 1"
    );
    assert_eq!(w.said.len(), 3);

    assert!(find_item(&measure(Kind::Unused, "prw-unused", 0), "2026-11-08 04:12").is_none());
    let (_, title, text) =
        find_item(&measure(Kind::Unused, "prw-unused", 4), "2026-11-08 04:12").unwrap();
    assert_eq!(title, "Remove the unused dependencies of prw-unused.");
    assert!(
        text.contains("Gain: 4 unused dependencies removed;"),
        "{text}"
    );
}

#[test]
fn a_full_lane_gets_nothing_and_reads_no_measure() {
    let mut w = made(3, None);
    finder_pass(&mut w);
    assert!(w.added.is_empty() && w.said.is_empty());
}

#[test]
fn no_measure_with_a_number_is_one_line_and_no_item() {
    let mut w = made(0, Some(vec![measure(Kind::File, "a.rs", 0)]));
    finder_pass(&mut w);
    assert_eq!(w.added, []);
    assert_eq!(
        w.said,
        ["finder: the Refactor lane holds 0 of 3 and the measures show nothing to queue"]
    );
}

#[test]
fn a_reader_that_failed_is_named_and_the_lane_is_not_called_clean() {
    let mut w = made(1, Some(vec![]));
    w.unread = vec!["cargo machete ended with 101: no such command".to_string()];
    finder_pass(&mut w);
    assert_eq!(w.said, ["finder: the Refactor lane holds 1 of 3; could not read: cargo machete ended with 101: no such command"]);
    let mut w = made(1, Some(vec![measure(Kind::File, "a.rs", 40)]));
    w.unread = vec!["clippy ran past 600 s".to_string()];
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 1);
    assert!(w.said[0].contains("could not read: clippy ran past 600 s"));
}

#[test]
fn clippy_s_lints_are_counted_by_name_most_first_and_other_lines_skipped() {
    let line = |code: &str| {
        format!(
            "{{\"reason\":\"compiler-message\",\"message\":{{\"code\":{{\"code\":\"{code}\"}}}}}}"
        )
    };
    let names = [
        "clippy::a",
        "clippy::b",
        "clippy::b",
        "dead_code",
        "clippy::c",
        "clippy::d",
        "clippy::c",
        "clippy::b",
    ];
    let printed = format!(
        "    Checking prw v1.0.0\n{}\n{{\"reason\":\"build-finished\"}}\n",
        names.map(line).join("\n")
    );
    let got: Vec<(String, u64)> = lints_of(&printed)
        .into_iter()
        .map(|m| (m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            ("clippy::b".to_string(), 3),
            ("clippy::c".to_string(), 2),
            ("clippy::a".to_string(), 1)
        ]
    );
    assert_eq!(lints_of("warning: no json here\n"), []);
}

#[test]
fn a_lane_with_2_items_gets_one_item_and_a_lane_with_3_gets_none() {
    let mut w = made(2, Some(fixture()));
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 1);
    let mut w = made(3, None);
    finder_pass(&mut w);
    assert!(w.added.is_empty() && w.said.is_empty());
}

#[test]
fn a_refused_add_leaves_its_room_to_the_next_measure() {
    let more = [
        fixture(),
        vec![
            measure(Kind::File, "crates/core/src/b.rs", 900),
            measure(Kind::File, "crates/core/src/c.rs", 800),
        ],
    ]
    .concat();
    let mut w = made(0, Some(more));
    w.refuse = 1;
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 3, "{:?}", w.said);
    assert_eq!(w.added[0].0, "refactor-find-file-crates-core-src-big-rs");
}

#[test]
fn a_file_in_a_tests_folder_is_not_counted() {
    let listed = "crates/a/src/big.rs\ncrates/a/tests/all.rs\ncrates/a/tests/testsuite/x.rs\ncrates/features/pr/src/read/tests/probe.rs\n";
    assert_eq!(counted_files(listed), ["crates/a/src/big.rs"]);
}

#[test]
fn a_file_whose_name_only_holds_the_word_tests_is_counted() {
    let listed = "crates/a/src/tests.rs\ncrates/a/src/latests/x.rs\n";
    assert_eq!(
        counted_files(listed),
        ["crates/a/src/tests.rs", "crates/a/src/latests/x.rs"]
    );
}

#[test]
fn long_and_complex_functions_are_read_from_clippy_s_lines() {
    let line = |code: &str, file: &str, at: u32, source: &str, text: &str| {
        format!("{{\"reason\":\"compiler-message\",\"message\":{{\"code\":{{\"code\":\"{code}\"}},\"message\":\"{text}\",\"spans\":[{{\"file_name\":\"{file}\",\"line_start\":{at},\"is_primary\":true,\"text\":[{{\"text\":\"{source}\"}}]}}]}}}}")
    };
    let printed = [
        line(
            "clippy::too_many_lines",
            "crates/a/src/x.rs",
            10,
            "pub fn big(a: u8) {",
            "this function has too many lines (210/100)",
        ),
        line(
            "clippy::too_many_lines",
            "crates/a/src/y.rs",
            5,
            "    fn medium() -> u8 {",
            "this function has too many lines (130/100)",
        ),
        line(
            "clippy::cognitive_complexity",
            "crates/a/src/z.rs",
            7,
            "fn tangled() {",
            "the function has a cognitive complexity of (40/25)",
        ),
        line(
            "clippy::too_many_lines",
            "crates/a/src/w.rs",
            3,
            "no name here",
            "this function has too many lines (120/100)",
        ),
        line(
            "clippy::pedantic",
            "crates/a/src/z.rs",
            7,
            "fn tangled() {",
            "no",
        ),
    ]
    .join("\n");
    let got: Vec<(Kind, String, u64)> = functions_of(&printed)
        .into_iter()
        .map(|m| (m.kind, m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            (Kind::Function, "crates/a/src/x.rs::big".to_string(), 210),
            (Kind::Function, "crates/a/src/y.rs::medium".to_string(), 130),
            (Kind::Function, "crates/a/src/w.rs:3".to_string(), 120),
            (Kind::Complex, "crates/a/src/z.rs::tangled".to_string(), 40)
        ]
    );
    assert!(lints_of(&printed)
        .iter()
        .all(|m| m.what != "clippy::too_many_lines" && m.what != "clippy::cognitive_complexity"));
    let moved = line(
        "clippy::too_many_lines",
        "crates/a/src/x.rs",
        14,
        "pub fn big(a: u8) {",
        "this function has too many lines (210/100)",
    );
    assert_eq!(functions_of(&moved)[0].what, "crates/a/src/x.rs::big");
}

#[test]
fn unused_dependencies_are_counted_by_crate() {
    let printed = "Analyzing dependencies of crates in this directory...\ncargo-machete found the following unused dependencies in this directory:\n\
                   prw -- ./crates/prw/Cargo.toml:\n\tserde\n\tregex\ncore -- ./crates/core/Cargo.toml:\n\tlibc\nDone!\n";
    let got: Vec<(Kind, String, u64)> = unused_of(printed)
        .into_iter()
        .map(|m| (m.kind, m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            (Kind::Unused, "prw".to_string(), 2),
            (Kind::Unused, "core".to_string(), 1)
        ]
    );
    assert_eq!(unused_of("didn't find any unused dependencies\n"), []);
}

#[test]
fn the_measures_take_turns_by_kind() {
    let got = worst_first(vec![
        vec![
            measure(Kind::Function, "f1", 3),
            measure(Kind::Function, "f2", 2),
        ],
        vec![],
        vec![measure(Kind::Complex, "s1", 1)],
        vec![
            measure(Kind::Unused, "t1", 4),
            measure(Kind::Unused, "t2", 3),
            measure(Kind::Unused, "t3", 2),
        ],
    ]);
    let names: Vec<&str> = got.iter().map(|m| m.what.as_str()).collect();
    assert_eq!(names, ["f1", "s1", "t1", "f2", "t2", "t3"]);
}

fn block(lane: &str, name: &str, gain: &str) -> String {
    format!(
        "ITEM {lane} {name}\n**Cut {name}.** *(S · refactor)* In crates/core/src/big.rs:10.\nGain: {gain}\n\
         Follows: DECISIONS \"The Refactor lane makes the code better and changes no behaviour\"\nEND ITEM\n"
    )
}

fn from_read(w: &Made) -> Vec<&(String, String, String)> {
    w.added
        .iter()
        .filter(|a| !a.0.starts_with("refactor-find-"))
        .collect()
}

#[test]
fn a_second_pass_inside_one_week_starts_no_session() {
    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.reply = Some(block("refactor", "split-big", "40 lines cut"));
    finder_pass(&mut w);
    assert_eq!((w.sessions, w.stamped), (1, Some(w.seconds)));
    assert_eq!(from_read(&w).len(), 1);
    assert!(
        w.said
            .iter()
            .any(|s| s.starts_with("finder: the model read of core starts")),
        "{:?}",
        w.said
    );
    let stamped = w.seconds;
    w.measures = Some(fixture());
    w.seconds = stamped + WEEK - DAY;
    finder_pass(&mut w);
    assert_eq!(w.sessions, 1);
    w.measures = Some(fixture());
    w.seconds = stamped + WEEK;
    finder_pass(&mut w);
    assert_eq!(w.sessions, 2);

    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    finder_pass(&mut w);
    assert_eq!((w.sessions, w.stamped), (1, None));
    assert!(w
        .said
        .iter()
        .any(|s| s == "finder: the model read was cut; the next pass tries again"));
}

#[test]
fn an_item_without_gain_or_file_line_is_not_queued() {
    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.reply = Some(format!(
        "ITEM refactor vague\n**Cut vague.** *(S · refactor)* No location given.\nGain: fewer lines\n\
         Follows: DECISIONS \"The Refactor lane makes the code better and changes no behaviour\"\nEND ITEM\n{}",
        block("refactor", "sharp", "40 lines cut")
    ));
    finder_pass(&mut w);
    let read = from_read(&w);
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].0.as_str(), read[0].2.as_str()),
        ("sharp", "refactor")
    );
    assert!(
        w.said
            .iter()
            .any(|s| s == "finder: vague not queued: no gain as a number or file:line evidence"),
        "{:?}",
        w.said
    );
    w.last_read = 0;
    w.measures = Some(fixture());
    w.reply = Some(
        "ITEM refactor no-rule\n**Cut it.** *(S · refactor)*\nGain: 3 lines\nEND ITEM\n"
            .to_string(),
    );
    finder_pass(&mut w);
    assert!(w
        .said
        .iter()
        .any(|s| s == "finder: no-rule not queued: no DECISIONS line"));
    w.last_read = 0;
    w.measures = Some(fixture());
    w.reply = Some("ITEM refactor made-up\n**Cut it.** *(S · refactor)*\nGain: 3 lines\nFollows: DECISIONS \"A rule nobody wrote\"\nEND ITEM\n".to_string());
    finder_pass(&mut w);
    assert!(
        w.said
            .iter()
            .any(|s| s == "finder: made-up not queued: DECISIONS has no such entry"),
        "{:?}",
        w.said
    );
}

#[test]
fn bugs_refactor_and_tools_findings_route_to_their_lanes_and_unknown_lanes_are_refused() {
    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.reply = Some(
        "ITEM app elsewhere\n**Wrong lane.** *(S · bug)* In crates/core/src/big.rs:10.\nEND ITEM\n\
         ITEM bugs dropped-err\n**Stop dropping store read error.** *(S · bug)* In crates/core/src/big.rs:42.\nEND ITEM\n\
         ITEM tools dev-crutch\n**Remove caller workaround in finder.** *(M · bug)* In dev/board-window/src/cmds/refactorfind.rs:90.\nEND ITEM\n\
         ITEM refactor rewrite-mod\n**Rewrite tangled state module.** *(L · refactor)* In crates/core/src/state.rs:12.\n\
         Follows: DECISIONS \"New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).\"\nEND ITEM\n\
         ITEM bugs fourth-capped\n**Capped fourth item.** *(S · bug)* In crates/core/src/big.rs:99.\nEND ITEM\n"
            .to_string(),
    );
    finder_pass(&mut w);
    let read = from_read(&w);
    let routed: Vec<(&str, &str)> = read.iter().map(|a| (a.0.as_str(), a.2.as_str())).collect();
    assert_eq!(
        routed,
        [
            ("dropped-err", "bugs"),
            ("dev-crutch", "tools"),
            ("rewrite-mod", "refactor"),
        ]
    );
    assert!(
        w.said
            .iter()
            .any(|s| s == "finder: elsewhere not queued: lane app"),
        "{:?}",
        w.said
    );

    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.reply = Some(
        "ITEM bugs has-follows\n**Bug with follows.** *(S · bug)* In crates/core/src/big.rs:10.\n\
         Follows: DECISIONS \"The Refactor lane makes the code better and changes no behaviour\"\nEND ITEM\n\
         ITEM tools dev-rewrite\n**Rewrite finder helper cleanly.** *(L · refactor)* In dev/board-window/src/cmds/refactorfind.rs:20.\n\
         Follows: DECISIONS \"New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).\"\nEND ITEM\n"
            .to_string(),
    );
    finder_pass(&mut w);
    let read = from_read(&w);
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].0.as_str(), read[0].2.as_str()),
        ("dev-rewrite", "tools")
    );
    assert!(
        w.said
            .iter()
            .any(|s| s == "finder: has-follows not queued: bug item takes no DECISIONS line"),
        "{:?}",
        w.said
    );
}

#[test]
fn the_worst_crates_are_the_ones_the_measures_name_most() {
    let all = vec![
        measure(Kind::File, "crates/a/src/x.rs", 100),
        measure(Kind::Function, "crates/b/src/y.rs::f", 20),
        measure(Kind::Function, "crates/a/src/z.rs::g", 10),
        measure(Kind::Unused, "prw-c", 5),
        measure(Kind::Unused, "prw-d", 0),
        measure(Kind::Lint, "clippy::pedantic", 30),
        measure(Kind::Complex, "crates/c/src/w.rs::h", 7),
        measure(Kind::Unused, "prw-b", 1),
    ];
    let worst = worst_crates(&all);
    let names: Vec<&str> = worst.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["a", "b", "c"]);
    assert_eq!(worst[0].1.len(), 2);
    let deep = measure(
        Kind::Function,
        "crates/features/ticketboard/src/subtask.rs::read",
        90,
    );
    assert_eq!(worst_crates(&[deep])[0].0, "ticketboard");
}

#[test]
fn a_read_gives_the_answer_files_text_and_a_cut_one_gives_none() {
    let dir = std::env::temp_dir().join(format!("finder-read-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("answer.md");
    std::fs::write(&file, "ITEM refactor x\nEND ITEM\n").unwrap();
    let end = End {
        answer: file.display().to_string(),
        ..End::default()
    };
    assert_eq!(
        read_answer(&end).as_deref(),
        Some("ITEM refactor x\nEND ITEM\n")
    );
    for cut in [
        End {
            cutoff: prw_dev::session::end::Cutoff {
                credit: true,
                ..Default::default()
            },
            ..end.clone()
        },
        End {
            stopped: true,
            ..end.clone()
        },
        End {
            limited: true,
            ..end.clone()
        },
        End {
            answer: String::new(),
            ..end.clone()
        },
    ] {
        assert_eq!(read_answer(&cut), None);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_pause_pressed_during_the_measures_holds_the_read() {
    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.paused = true;
    w.reply = Some(block("refactor", "split-big", "40 lines cut"));
    finder_pass(&mut w);
    assert_eq!((w.sessions, w.stamped), (0, None));
    assert_eq!(w.added.len(), MOST_ITEMS);
}

#[test]
fn an_unwrap_the_gate_allows_under_a_tests_folder_is_not_counted() {
    let line = |file: &str| {
        serde_json::json!({"reason": "compiler-message", "message": {
            "code": {"code": "clippy::unwrap_used"},
            "spans": [{"is_primary": true, "file_name": file}],
        }})
        .to_string()
    };
    let printed = format!("{}\n{}\n", line("tests/a.rs"), line("src/a.rs"));
    let got: Vec<u64> = lints_of(&printed).into_iter().map(|m| m.number).collect();
    assert_eq!(got, [1]);
}

#[test]
fn the_finder_turns_on_each_function_lint_it_measures() {
    for lint in ["clippy::too_many_lines", "clippy::cognitive_complexity"] {
        assert!(
            CLIPPY_ARGS.windows(2).any(|pair| pair == ["-W", lint]),
            "{lint} is not turned on: {CLIPPY_ARGS:?}"
        );
    }
}

#[test]
fn repaired_files_are_counted_per_crate_top_three_for_app_and_dev_without_tests() {
    let commits = vec![
        vec![
            "crates/a/src/b.rs".to_string(),
            "crates/a/src/a.rs".to_string(),
            "crates/a/src/c.rs".to_string(),
            "crates/a/src/d.rs".to_string(),
            "crates/a/tests/it.rs".to_string(),
            "crates/a/src/tests.rs".to_string(),
            "dev/board-window/src/main.rs".to_string(),
            "dev/ticketboard/crates/ticketboard/src/lib.rs".to_string(),
            "dev/cargo-slot/src/main.rs".to_string(),
            "dev/board-window/tests/all.rs".to_string(),
            "crates/a/Cargo.toml".to_string(),
        ],
        vec![
            "crates/a/src/d.rs".to_string(),
            "crates/a/src/c.rs".to_string(),
            "crates/features/guard/src/roweval.rs".to_string(),
            "dev/board-window/src/main.rs".to_string(),
        ],
        vec!["crates/a/src/d.rs".to_string()],
    ];
    let got: Vec<(Kind, String, u64)> = repaired_of(&commits)
        .into_iter()
        .map(|m| (m.kind, m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            (Kind::Repaired, "crates/a/src/d.rs".to_string(), 3),
            (Kind::Repaired, "crates/a/src/c.rs".to_string(), 2),
            (Kind::Repaired, "crates/a/src/a.rs".to_string(), 1),
            (Kind::Repaired, "dev/cargo-slot/src/main.rs".to_string(), 1),
            (
                Kind::Repaired,
                "crates/features/guard/src/roweval.rs".to_string(),
                1
            ),
            (
                Kind::Repaired,
                "dev/board-window/src/main.rs".to_string(),
                2
            ),
            (
                Kind::Repaired,
                "dev/ticketboard/crates/ticketboard/src/lib.rs".to_string(),
                1
            ),
        ]
    );
    let dev_measures = vec![
        measure(Kind::File, "dev/board-window/src/a.rs", 500),
        measure(Kind::Function, "dev/board-window/src/b.rs::f", 120),
        measure(Kind::Repaired, "dev/cargo-slot/src/main.rs", 2),
        measure(
            Kind::File,
            "dev/ticketboard/crates/ticketboard/src/lib.rs",
            300,
        ),
    ];
    let worst = worst_crates(&dev_measures);
    let names: Vec<&str> = worst.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["prw-dev", "cargo-slot", "ticketboard"]);
}

#[test]
fn repaired_measures_never_queue_an_item_by_themselves() {
    let m = measure(Kind::Repaired, "crates/features/guard/src/roweval.rs", 9);
    assert!(find_item(&m, "2026-12-17 01:00").is_none());
    let mut w = made(0, Some(vec![m]));
    finder_pass(&mut w);
    assert_eq!(w.added, []);
}

#[test]
fn repaired_measures_rank_crates_like_other_measures() {
    let all = vec![
        measure(Kind::File, "crates/other/src/a.rs", 500),
        measure(Kind::Function, "crates/other/src/a.rs::big", 120),
        measure(Kind::Repaired, "crates/features/guard/src/a.rs", 6),
        measure(Kind::Repaired, "crates/features/guard/src/b.rs", 4),
        measure(Kind::Repaired, "crates/features/guard/src/c.rs", 2),
    ];
    let worst = worst_crates(&all);
    let names: Vec<&str> = worst.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["guard", "other"]);
}

#[test]
fn read_prompt_lists_the_decisions_as_titles_from_the_repo_it_reads() {
    let crates = vec![(
        "guard".to_string(),
        vec![measure(Kind::File, "crates/features/guard/src/big.rs", 400)],
    )];
    let prompt = RefactorAudit::read_prompt("/t", "/r", &crates);
    for words in [
        "](decisions.*/\\1/p' /r/DECISIONS.md`",
        "grep -lF \"<some words of the title>\" /r/decisions/*.md`",
    ] {
        assert!(prompt.contains(words), "{words}: {prompt}");
    }
}

#[test]
fn read_prompt_names_repaired_files_and_tells_the_read_to_start_with_them() {
    let crates = vec![
        (
            "guard".to_string(),
            vec![
                measure(Kind::Repaired, "crates/features/guard/src/roweval.rs", 6),
                measure(Kind::File, "crates/features/guard/src/big.rs", 400),
            ],
        ),
        (
            "other".to_string(),
            vec![measure(Kind::File, "crates/other/src/a.rs", 500)],
        ),
    ];
    let prompt = RefactorAudit::read_prompt("dev", "repo", &crates);
    assert!(
        prompt.contains("repaired crates/features/guard/src/roweval.rs: 6 fix commits in 30 days"),
        "{prompt}"
    );
    assert!(
        prompt.contains("Read the repaired files first, in that order."),
        "{prompt}"
    );
    let guard_section = prompt.split("- other:").next().expect("guard before other");
    let other_section = prompt.split("- other:").nth(1).expect("other section");
    assert!(guard_section.contains("Read the repaired files first, in that order."));
    assert!(!other_section.contains("Read the repaired files first, in that order."));
}

#[test]
fn a_found_item_is_queued_once_even_when_its_number_moved() {
    let w = ready("refactorfind-add");
    std::fs::write(
        w.clone.join("DECISIONS.md"),
        "- **[The Refactor lane makes the code better and changes no behaviour (2026-11-08).](decisions/the-refactor-lane-makes-the-code-better-and.md)** — 2026-11-08\n",
    )
    .unwrap();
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
fn daily_diff_audit_runs_when_full_respects_day_pause_and_empty_diff() {
    assert_eq!(RefactorAudit::DIFF_READ_STAMP, ".finder-diff-read");
    let diff =
        "abc1234 2026-12-24 10:00:00 +0000 Fix state\n crates/core/src/state.rs | 12 ++++++\n";

    let mut w = made(MOST_ITEMS, None);
    w.last_diff_read = 0;
    w.recent_diff = diff.to_string();
    w.reply = Some(
        "ITEM bugs state-err\n**Handle error in state reader.** *(S · bug)* In crates/core/src/state.rs:12.\nEND ITEM\n"
            .to_string(),
    );
    finder_pass(&mut w);
    assert_eq!((w.sessions, w.diff_stamped), (1, Some(w.seconds)));
    assert_eq!(w.added.len(), 1);
    assert_eq!(
        (w.added[0].0.as_str(), w.added[0].2.as_str()),
        ("state-err", "bugs")
    );

    let stamped = w.seconds;
    w.seconds = stamped + DAY - 60;
    finder_pass(&mut w);
    assert_eq!(w.sessions, 1, "inside DAY skips diff audit");

    w.seconds = stamped + DAY;
    finder_pass(&mut w);
    assert_eq!(w.sessions, 2, "at DAY runs diff audit again");

    let mut paused = made(MOST_ITEMS, None);
    paused.last_diff_read = 0;
    paused.paused = true;
    paused.recent_diff = diff.to_string();
    finder_pass(&mut paused);
    assert_eq!((paused.sessions, paused.diff_stamped), (0, None));

    let mut empty = made(MOST_ITEMS, None);
    empty.last_diff_read = 0;
    empty.recent_diff = "   \n".to_string();
    finder_pass(&mut empty);
    assert_eq!((empty.sessions, empty.diff_stamped), (0, None));

    let mut cut = made(MOST_ITEMS, None);
    cut.last_diff_read = 0;
    cut.recent_diff = diff.to_string();
    cut.reply = None;
    finder_pass(&mut cut);
    assert_eq!((cut.sessions, cut.diff_stamped), (1, None));
    assert!(cut
        .said
        .iter()
        .any(|s| s == "finder: the daily diff audit was cut; the next pass tries again"));
}

#[test]
fn read_and_diff_prompts_cover_dev_crates_all_five_quality_checks_and_large_rewrites() {
    let crates = vec![(
        "prw-dev".to_string(),
        vec![measure(
            Kind::File,
            "dev/board-window/src/cmds/refactorfind.rs",
            600,
        )],
    )];
    let weekly = RefactorAudit::read_prompt("/t", "/r", &crates);
    assert!(
        !weekly.contains("Leave the dev tools"),
        "weekly prompt must not exclude dev tools: {weekly}"
    );
    let daily = RefactorAudit::diff_prompt(
        "/r",
        "abc1234 2026-12-24 10:00 +0000 Fix\n dev/board-window/src/cmds/refactorfind.rs | 4 ++--\n",
    );
    for prompt in [&weekly, &daily] {
        for needle in [
            "copied faulty",
            "workaround",
            "Result",
            "missing tests",
            "rewrite",
            "ITEM <refactor|bugs|tools>",
            "L · refactor",
        ] {
            assert!(
                prompt.to_lowercase().contains(&needle.to_lowercase()),
                "missing '{needle}' in prompt:\n{prompt}"
            );
        }
    }
    assert!(weekly.contains("prw-dev"), "{weekly}");
    assert!(daily.contains("abc1234"), "{daily}");
}

#[test]
fn add_job_accepts_finder_rewrite_and_dev_findings_with_file_line_and_no_numeric_gain() {
    let w = ready("refactorfind-rewrite-add");
    std::fs::write(
        w.clone.join("DECISIONS.md"),
        "- **[New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).](decisions/new-code-is-written-clean.md)** — 2026-12-24\n",
    )
    .unwrap();
    let rewrite = "**Rewrite tangled state module cleanly.** *(L · refactor)* In crates/core/src/state.rs:12 the parser mixes IO and state transitions.\n\
                   Follows: DECISIONS \"New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).\"\n";
    let (ok, said) = add_job(&w.q, rewrite, "refactor", false);
    assert!(ok, "rewrite bounced by add_job: {said}");

    let app_bug = "**Handle dropped store error in state reader.** *(S · bug)* In crates/core/src/state.rs:42 `let _ =` hides read failure.\n";
    let (ok, said) = add_job(&w.q, app_bug, "bugs", false);
    assert!(ok, "bug bounced by add_job: {said}");

    let dev_bug = "**Fix dropped error in finder.** *(S · bug)* In dev/board-window/src/cmds/refactorfind.rs:90.\n";
    let (ok, said) = add_job(&w.q, dev_bug, "tools", false);
    assert!(ok, "dev bug bounced by add_job: {said}");

    let dev_rewrite = "**Rewrite finder loop cleanly.** *(L · refactor)* In dev/board-window/src/cmds/refactorfind.rs:20.\n\
                       Follows: DECISIONS \"New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).\"\n";
    let (ok, said) = add_job(&w.q, dev_rewrite, "tools", false);
    assert!(ok, "dev rewrite bounced by add_job: {said}");
}

struct FakeHost {
    running: RefCell<bool>,
    starts_ok: bool,
    started: RefCell<Vec<(String, String)>>,
}

impl SessionHost for FakeHost {
    fn has(&self, name: &str) -> bool {
        name == FINDER && *self.running.borrow()
    }
    fn start(&self, name: &str, command: &str) {
        self.started
            .borrow_mut()
            .push((name.to_string(), command.to_string()));
        if self.starts_ok && name == FINDER {
            *self.running.borrow_mut() = true;
        }
    }
    fn kill(&self, _name: &str) {}
    fn list(&self) -> Vec<String> {
        if *self.running.borrow() {
            vec![FINDER.to_string()]
        } else {
            vec![]
        }
    }
}

#[test]
fn start_spawns_finder_with_now_refuses_duplicate_and_errors_on_host_failure() {
    let tools = Path::new("/tmp/tools");
    let host = FakeHost {
        running: RefCell::new(false),
        starts_ok: true,
        started: RefCell::new(vec![]),
    };
    let said = start(tools, &host).expect("start idle finder");
    assert!(said.contains(FINDER), "{said}");
    let started = host.started.borrow();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].0, FINDER);
    assert!(
        started[0].1.starts_with("LANE=refactor ")
            && started[0].1.ends_with(" refactor-find --now"),
        "{}",
        started[0].1
    );
    drop(started);

    let again = start(tools, &host).expect("already running returns ok");
    assert!(again.contains("already runs"), "{again}");
    assert_eq!(host.started.borrow().len(), 1);

    let broken = FakeHost {
        running: RefCell::new(false),
        starts_ok: false,
        started: RefCell::new(vec![]),
    };
    assert!(start(tools, &broken).is_err());
}

#[test]
fn finder_pass_now_bypasses_daily_diff_cooldown() {
    let mut w = made(MOST_ITEMS, None);
    w.last_diff_read = w.seconds - 60;
    w.recent_diff =
        "abc1234 2026-12-24 10:00 +0000 Fix\n crates/core/src/state.rs | 4 ++--\n".to_string();
    w.reply = Some(
        "ITEM bugs state-err\n**Handle error in state reader.** *(S · bug)* In crates/core/src/state.rs:12.\nEND ITEM\n"
            .to_string(),
    );
    finder_pass(&mut w);
    assert_eq!(w.sessions, 0, "regular pass honors 24h cooldown");

    finder_pass_now(&mut w, true);
    assert_eq!((w.sessions, w.diff_stamped), (1, Some(w.seconds)));
    assert_eq!(w.added.len(), 1);
}

fn write_file(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn silent_drop_counter_scans_app_and_dev_src_ignoring_tests_and_literals() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("refactorfind-drops-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write_file(
        &dir,
        "crates/core/src/a.rs",
        "fn a() {\n    let _ = f();\n    g().ok();\n    let x = h().ok();\n    let s = \"let _ = x; y().ok();\";\n    let r = r#\"let _ = z; w().ok();\"#;\n}\n#[cfg(test)]\nmod tests {\n    fn t() { let _ = ignored(); ignored().ok(); }\n}\n",
    );
    write_file(
        &dir,
        "crates/core/src/tests.rs",
        "fn t() { let _ = ignored(); ignored().ok(); }\n",
    );
    write_file(
        &dir,
        "crates/core/src/tests/sub.rs",
        "fn t() { let _ = ignored(); ignored().ok(); }\n",
    );
    write_file(
        &dir,
        "crates/core/tests/it.rs",
        "fn t() { let _ = ignored(); ignored().ok(); }\n",
    );
    write_file(
        &dir,
        "dev/board-window/src/a.rs",
        "fn b() { let _ = one(); let _ = two(); three().ok(); }\n",
    );
    write_file(
        &dir,
        "dev/ticketboard/crates/ticketboard/src/lib.rs",
        "fn c() { let _ = one(); }\n",
    );
    write_file(
        &dir,
        "dev/cargo-slot/src/main.rs",
        "fn d() -> Option<i32> { let _ = one(); let _ = two(); let _ = three(); let _ = four(); return x().ok(); }\n",
    );

    let scan = SilentDrops::scan(&dir);
    assert_eq!(scan.let_underscores, 8);
    let got: Vec<(Kind, String, u64)> = scan
        .measures
        .iter()
        .map(|m| (m.kind, m.what.clone(), m.number))
        .collect();
    assert_eq!(
        got,
        [
            (Kind::SilentDrop, "cargo-slot".to_string(), 4),
            (Kind::SilentDrop, "prw-dev".to_string(), 3),
            (Kind::SilentDrop, "core".to_string(), 2),
        ]
    );
    assert_eq!(worst_crates(&scan.measures)[0].0, "cargo-slot");

    let mut w = made(0, Some(scan.measures));
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 3);
    assert_eq!(w.added[0].2, "tools");
    assert_eq!(w.added[1].2, "tools");
    assert_eq!(w.added[2].2, "refactor");
    assert!(
        w.added[0]
            .1
            .contains("Gain: 4 silent drops removed in cargo-slot"),
        "{}",
        w.added[0].1
    );
    assert!(
        w.added[0].1.to_lowercase().contains("propagate")
            && w.added[0].1.to_lowercase().contains("crutches"),
        "{}",
        w.added[0].1
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dev_measures_route_to_tools_and_app_measures_route_to_refactor() {
    let measures = vec![
        measure(Kind::SilentDrop, "prw-dev", 5),
        measure(Kind::File, "dev/board-window/src/cmds/refactorfind.rs", 900),
        measure(Kind::File, "crates/core/src/big.rs", 800),
    ];
    let mut w = made(0, Some(measures));
    finder_pass(&mut w);
    let routed: Vec<(&str, &str)> = w
        .added
        .iter()
        .map(|a| (a.0.as_str(), a.2.as_str()))
        .collect();
    assert_eq!(
        routed,
        [
            ("refactor-find-silent-drop-prw-dev", "tools"),
            (
                "refactor-find-file-dev-board-window-src-cmds-refactorfind-r",
                "tools"
            ),
            ("refactor-find-file-crates-core-src-big-rs", "refactor"),
        ]
    );

    let more = vec![
        measure(
            Kind::Function,
            "dev/board-window/src/cmds/refactorfind.rs::finder_pass_now",
            120,
        ),
        measure(Kind::Unused, "cargo-slot", 2),
        measure(Kind::SilentDrop, "ticketboard", 3),
    ];
    let mut w = made(0, Some(more));
    finder_pass(&mut w);
    assert_eq!(
        w.added.iter().map(|a| a.2.as_str()).collect::<Vec<_>>(),
        ["tools", "tools", "tools"]
    );
}

#[test]
fn silent_drop_counter_keeps_scanning_after_mid_file_cfg_test() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("refactorfind-mid-cfg-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write_file(
        &dir,
        "crates/core/src/mid.rs",
        "#[cfg(test)]\nuse std::cell::RefCell;\n\n#[cfg(test)]\nstatic FLAG: bool = false;\n\nfn shipped_one() {\n    let _ = first();\n    second().ok();\n}\n\n#[cfg(test)]\n#[allow(dead_code)]\nfn test_helper() {\n    let _ = ignored_helper();\n    ignored_helper().ok();\n}\n\nfn shipped_two() {\n    let _ = third();\n}\n\n#[cfg(test)]\nmod tests {\n    fn t() {\n        let _ = ignored_mod();\n        ignored_mod().ok();\n    }\n}\n",
    );

    let scan = SilentDrops::scan(&dir);
    assert_eq!(scan.let_underscores, 2);
    assert_eq!(scan.measures, vec![measure(Kind::SilentDrop, "core", 3)]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn let_underscore_enable_item_queues_only_at_zero_hits_and_missing_lint() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("refactorfind-lint-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tables = [
        "Cargo.toml",
        "dev/board-window/Cargo.toml",
        "dev/ticketboard/crates/ticketboard/Cargo.toml",
        "dev/cargo-slot/Cargo.toml",
    ];
    for t in tables {
        write_file(&dir, t, "[lints.clippy]\nunwrap_used = \"warn\"\n");
    }
    write_file(&dir, "crates/core/src/a.rs", "fn a() { let _ = f(); }\n");
    assert!(!SilentDrops::lint_enabled(&dir));
    assert_eq!(SilentDrops::scan(&dir).let_underscores, 1);

    write_file(
        &dir,
        "crates/core/src/a.rs",
        "fn a() -> Option<()> { f().ok() }\n",
    );
    assert_eq!(SilentDrops::scan(&dir).let_underscores, 0);
    assert!(!SilentDrops::lint_enabled(&dir));

    for t in tables {
        write_file(
            &dir,
            t,
            "[lints.clippy]\nlet_underscore_must_use = \"warn\"\n",
        );
    }
    assert!(SilentDrops::lint_enabled(&dir));

    let mut w = made(MOST_ITEMS, None);
    w.needs_let_underscore_lint = true;
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 1);
    assert_eq!(w.added[0].2, "tools");
    let text = &w.added[0].1;
    assert!(text.contains("*(S · refactor)*"), "{text}");
    assert!(
        text.contains("Gain: 4 lint tables enforce let_underscore_must_use"),
        "{text}"
    );
    assert!(
        text.contains("New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24)."),
        "{text}"
    );

    let q = ready("refactorfind-enable-lint");
    fs::write(
        q.clone.join("DECISIONS.md"),
        "- **[New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).](decisions/new-code-is-written-clean.md)** — 2026-12-24\n",
    )
    .unwrap();
    let (ok, said) = add_job(&q.q, text, "tools", false);
    assert!(ok, "enable item bounced by add_job: {said}");

    let mut w_off = made(MOST_ITEMS, None);
    w_off.needs_let_underscore_lint = false;
    finder_pass(&mut w_off);
    assert_eq!(w_off.added, []);

    let _ = fs::remove_dir_all(&dir);
}
