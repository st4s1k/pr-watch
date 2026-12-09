use prw_dev::cmds::refactorfind::{
    find_item, finder_pass, functions_of, lints_of, read_answer, shape_of, slow_of, spans_of,
    unused_of, worst_crates, worst_first, FinderWorld, Kind, Measure, CLIPPY_ARGS, MOST_ITEMS,
};
use prw_dev::reader::jobclock::{DAY, WEEK};
use prw_dev::session::End;
use prw_dev::ship::prw::Prw;

struct Made {
    queued: usize,
    measures: Option<Vec<Measure>>,
    added: Vec<(String, String, String)>,
    said: Vec<String>,
    refuse: usize,
    unread: Vec<String>,
    seconds: i64,
    last_read: i64,
    reply: Option<String>,
    sessions: usize,
    paused: bool,
    stamped: Option<i64>,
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
        reply: None,
        sessions: 0,
        paused: false,
        stamped: None,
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
        measure(Kind::Slow, "cargo nextest", 0),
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
    fn decisions(&mut self) -> String {
        "- **The Refactor lane makes the code better and changes no behaviour**\n".to_string()
    }
    fn places(&mut self) -> (String, String) {
        ("dev".to_string(), "repo".to_string())
    }
    fn read(&mut self, _task: &str) -> Option<String> {
        self.sessions += 1;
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

    assert!(find_item(&measure(Kind::Slow, "cargo nextest", 0), "2026-11-08 04:12").is_none());
    let (_, title, text) = find_item(
        &measure(Kind::Slow, "cargo nextest", 40),
        "2026-11-08 04:12",
    )
    .unwrap();
    assert_eq!(title, "Make the check cargo nextest faster.");
    assert!(text.contains("Gain: 40 s saved;"), "{text}");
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
fn the_slowest_tests_are_read_from_nextest_s_pass_lines() {
    let log = "        PASS [   1.459s] (   1/2057) prw::testsuite a::b\n        PASS [   9.600s] (   2/2057) prw::testsuite c::d\n\
               SETUP PASS [   0.342s] fakes: cargo build\n        PASS [   3.200s] (   3/2057) prw::testsuite e::f\n        PASS [   0.100s] (   4/2057) prw::testsuite g::h\n";
    let got: Vec<(String, u64)> = slow_of(log)
        .into_iter()
        .map(|m| (m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            ("prw::testsuite c::d".to_string(), 10),
            ("prw::testsuite e::f".to_string(), 3),
            ("prw::testsuite a::b".to_string(), 1)
        ]
    );
    assert_eq!(slow_of("nothing here"), []);
}

#[test]
fn each_crate_s_strays_come_from_the_shape_counts() {
    let json = r#"{"a": {"x": 1, "y": 2}, "b": {"x": 0, "y": 0}, "c": {"x": 5}, "d": {"x": 1}, "e": {"x": 1, "y": 1}}"#;
    let got: Vec<(Kind, String, u64)> = shape_of(json)
        .into_iter()
        .map(|m| (m.kind, m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            (Kind::Shape, "c".to_string(), 5),
            (Kind::Shape, "a".to_string(), 3),
            (Kind::Shape, "e".to_string(), 2)
        ]
    );
    assert_eq!(shape_of("not json"), []);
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
        vec![measure(Kind::Shape, "s1", 1)],
        vec![
            measure(Kind::Slow, "t1", 4),
            measure(Kind::Slow, "t2", 3),
            measure(Kind::Slow, "t3", 2),
        ],
    ]);
    let names: Vec<&str> = got.iter().map(|m| m.what.as_str()).collect();
    assert_eq!(names, ["f1", "s1", "t1", "f2", "t2", "t3"]);
}

fn kept_day() -> serde_json::Value {
    serde_json::json!({
        "day": "2026-12-08",
        "spans": [
            {"span": "check.round", "p95_ms": 175900.0, "budget_ms": 120000.0},
            {"span": "github.call", "p95_ms": 900.0, "budget_ms": 10000.0},
            {"span": "window.lag", "p95_ms": 3000.0, "budget_ms": null},
            {"span": "queue.step", "p95_ms": 9000.0, "budget_ms": 5000.0}
        ],
        "slowest": []
    })
}

#[test]
fn spans_of_gives_the_ms_over_budget_at_p95() {
    let got: Vec<(String, u64)> = spans_of(&kept_day(), "2026-12-07")
        .into_iter()
        .map(|m| (m.what, m.number))
        .collect();
    assert_eq!(
        got,
        [
            ("check.round".to_string(), 55900),
            ("queue.step".to_string(), 4000)
        ],
        "a span under its budget and a span with none give nothing"
    );
}

#[test]
fn spans_of_skips_a_day_already_read() {
    assert_eq!(spans_of(&kept_day(), "2026-12-08"), []);
    let none = serde_json::json!({"day": null, "spans": [], "slowest": []});
    assert_eq!(spans_of(&none, ""), []);
}

#[test]
fn a_span_item_names_its_ms() {
    let found = measure(Kind::Span, "check.round", 55900);
    let (name, title, text) = find_item(&found, "2026-12-09").unwrap();
    assert_eq!(name, "refactor-find-span-check-round");
    assert_eq!(title, "Make the span check.round faster.");
    assert!(text.contains("55900 ms saved at p95"), "{text}");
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
fn an_item_with_no_number_is_not_queued() {
    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.reply = Some(format!(
        "{}{}",
        block("refactor", "vague", "fewer lines"),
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
            .any(|s| s == "finder: vague not queued: no gain as a number"),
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
fn a_found_bug_lands_in_bugs() {
    let mut w = made(0, Some(fixture()));
    w.last_read = 0;
    w.reply =
        Some(block("bugs", "wrong-owner", "1 bug fixed") + &block("tools", "elsewhere", "2 lines"));
    finder_pass(&mut w);
    let read = from_read(&w);
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].0.as_str(), read[0].2.as_str()),
        ("wrong-owner", "bugs")
    );
    assert!(w
        .said
        .iter()
        .any(|s| s == "finder: elsewhere not queued: lane tools"));
}

#[test]
fn the_worst_crates_are_the_ones_the_measures_name_most() {
    let all = vec![
        measure(Kind::File, "crates/a/src/x.rs", 100),
        measure(Kind::Function, "crates/b/src/y.rs::f", 20),
        measure(Kind::Function, "crates/a/src/z.rs::g", 10),
        measure(Kind::Shape, "c", 5),
        measure(Kind::Unused, "prw-d", 0),
        measure(Kind::Slow, "cargo nextest", 30),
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
fn what_prw_logs_spans_prints_is_read_by_the_finder() {
    let printed = r#"{"version":1,"day":"2026-12-08","spans":[{"span":"check.round","count":268,"p95_ms":175900.0,"max_ms":1883000.0,"over":200,"budget_ms":120000.0}],"slowest":[]}"#;
    let day = Prw::read_of("prw logs spans --json", Some(0), &[0], printed, "").expect("read");
    let got: Vec<(String, u64)> = spans_of(&day, "2026-12-07")
        .into_iter()
        .map(|m| (m.what, m.number))
        .collect();
    assert_eq!(got, [("check.round".to_string(), 55900)]);

    let bare = printed.replacen("\"version\":1,", "", 1);
    assert!(Prw::read_of("prw logs spans --json", Some(0), &[0], &bare, "").is_err());
}
