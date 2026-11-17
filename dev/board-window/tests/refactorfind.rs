// The Refactor lane's finder pass (src/cmds/refactorfind.rs) on a made-up world: a Refactor lane under 3 items is filled to 3 from
// a fixed list of measures, in their order; a measure with no number is not queued; a refused add leaves its room to the next;
// a lane with 3 gets none. Each reader turns a made-up string into measures. No test runs cargo, machete or a session.
use prw_dev::cmds::refactorfind::{find_item, finder_pass, functions_of, lints_of, shape_of, slow_of, unused_of, worst_first, FinderWorld, Kind, Measure, MOST_ITEMS};

struct Made {
    queued: usize,
    measures: Option<Vec<Measure>>, // none: reading them fails the test
    added: Vec<(String, String)>,
    said: Vec<String>,
    refuse: usize, // the first adds that are refused
    unread: Vec<String>, // the readers that failed
}

fn made(queued: usize, measures: Option<Vec<Measure>>) -> Made {
    Made { queued, measures, added: vec![], said: vec![], refuse: 0, unread: vec![] }
}

fn measure(kind: Kind, what: &str, number: u64) -> Measure {
    Measure { kind, what: what.to_string(), number }
}

fn fixture() -> Vec<Measure> {
    vec![
        measure(Kind::Lint, "clippy::too_many_lines", 14),
        measure(Kind::File, "crates/core/src/big.rs", 1800),
        measure(Kind::Slow, "cargo nextest", 0), // no number: no item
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
    fn add(&mut self, name: &str, text: &str) -> (bool, String) {
        if self.refuse > 0 {
            self.refuse -= 1;
            return (false, "not queued: already queued".to_string());
        }
        self.added.push((name.to_string(), text.to_string()));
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
    assert_eq!(names, ["refactor-find-lint-clippy-too-many-lines", "refactor-find-file-crates-core-src-big-rs", "refactor-find-function-run-all"]);
    let lint = "**Clear the clippy pedantic lint clippy::too_many_lines.** *(S · refactor)* Found by the finder pass (2026-11-08 04:12), \
                measure: lint clippy::too_many_lines, 14. It changes no behaviour: the tests pass unchanged.\nGain: 14 lints cleared; say the new number in the commit.\n\
                Follows: DECISIONS \"The Refactor lane makes the code better and changes no behaviour\"\n";
    assert_eq!(w.added[0].1, lint);
    assert!(w.added[1].1.starts_with("**Split crates/core/src/big.rs.** *(S · refactor)* ") && w.added[1].1.contains("Gain: 1800 lines in the biggest file go down;"));
    assert!(w.added[2].1.starts_with("**Cut run_all into smaller functions.** ") && w.added[2].1.contains("Gain: 210 lines in the biggest function go down;"));
    assert_eq!(w.said[0], "finder: Clear the clippy pedantic lint clippy::too_many_lines. refactor place 1 of 1");
    assert_eq!(w.said.len(), 3);

    assert!(find_item(&measure(Kind::Slow, "cargo nextest", 0), "2026-11-08 04:12").is_none());
    let (_, title, text) = find_item(&measure(Kind::Slow, "cargo nextest", 40), "2026-11-08 04:12").unwrap();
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
    assert!(w.added.is_empty());
    assert_eq!(w.said, ["finder: the Refactor lane holds 0 of 3 and the measures show nothing to queue"]);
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
    assert_eq!(w.added.len(), 1); // what could be read is still queued
    assert!(w.said[0].contains("could not read: clippy ran past 600 s"));
}

#[test]
fn clippy_s_lints_are_counted_by_name_most_first_and_other_lines_skipped() {
    let line = |code: &str| format!("{{\"reason\":\"compiler-message\",\"message\":{{\"code\":{{\"code\":\"{code}\"}}}}}}");
    let names = ["clippy::a", "clippy::b", "clippy::b", "dead_code", "clippy::c", "clippy::d", "clippy::c", "clippy::b"];
    let printed = format!("    Checking prw v1.0.0\n{}\n{{\"reason\":\"build-finished\"}}\n", names.map(line).join("\n"));
    let got: Vec<(String, u64)> = lints_of(&printed).into_iter().map(|m| (m.what, m.number)).collect();
    assert_eq!(got, [("clippy::b".to_string(), 3), ("clippy::c".to_string(), 2), ("clippy::a".to_string(), 1)]); // the top 3; the same count: the one seen first
    assert!(lints_of("warning: no json here\n").is_empty());
}

#[test]
fn a_lane_with_2_items_gets_one_item_and_a_lane_with_3_gets_none() {
    let mut w = made(2, Some(fixture()));
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 1);
    let mut w = made(3, None); // reads no measure
    finder_pass(&mut w);
    assert!(w.added.is_empty() && w.said.is_empty());
}

#[test]
fn a_refused_add_leaves_its_room_to_the_next_measure() {
    let more = [fixture(), vec![measure(Kind::File, "crates/core/src/b.rs", 900), measure(Kind::File, "crates/core/src/c.rs", 800)]].concat();
    let mut w = made(0, Some(more));
    w.refuse = 1;
    finder_pass(&mut w);
    assert_eq!(w.added.len(), 3, "{:?}", w.said);
    assert_eq!(w.added[0].0, "refactor-find-file-crates-core-src-big-rs"); // the first was refused, the next 3 tried
}

#[test]
fn long_and_complex_functions_are_read_from_clippy_s_lines() {
    let line = |code: &str, file: &str, at: u32, source: &str, text: &str| {
        format!("{{\"reason\":\"compiler-message\",\"message\":{{\"code\":{{\"code\":\"{code}\"}},\"message\":\"{text}\",\"spans\":[{{\"file_name\":\"{file}\",\"line_start\":{at},\"is_primary\":true,\"text\":[{{\"text\":\"{source}\"}}]}}]}}}}")
    };
    let printed = [
        line("clippy::too_many_lines", "crates/a/src/x.rs", 10, "pub fn big(a: u8) {", "this function has too many lines (210/100)"),
        line("clippy::too_many_lines", "crates/a/src/y.rs", 5, "    fn medium() -> u8 {", "this function has too many lines (130/100)"),
        line("clippy::cognitive_complexity", "crates/a/src/z.rs", 7, "fn tangled() {", "the function has a cognitive complexity of (40/25)"),
        line("clippy::too_many_lines", "crates/a/src/w.rs", 3, "no name here", "this function has too many lines (120/100)"),
        line("clippy::pedantic", "crates/a/src/z.rs", 7, "fn tangled() {", "no"),
    ]
    .join("\n");
    let got: Vec<(Kind, String, u64)> = functions_of(&printed).into_iter().map(|m| (m.kind, m.what, m.number)).collect();
    assert_eq!(
        got,
        [
            (Kind::Function, "crates/a/src/x.rs::big".to_string(), 210),
            (Kind::Function, "crates/a/src/y.rs::medium".to_string(), 130),
            (Kind::Function, "crates/a/src/w.rs:3".to_string(), 120), // no name in the source line: the line
            (Kind::Complex, "crates/a/src/z.rs::tangled".to_string(), 40)
        ]
    );
    assert!(lints_of(&printed).iter().all(|m| m.what != "clippy::too_many_lines" && m.what != "clippy::cognitive_complexity"));
    // code above it moves the function: its name, and so its item, stays
    let moved = line("clippy::too_many_lines", "crates/a/src/x.rs", 14, "pub fn big(a: u8) {", "this function has too many lines (210/100)");
    assert_eq!(functions_of(&moved)[0].what, "crates/a/src/x.rs::big");
}

#[test]
fn the_slowest_tests_are_read_from_nextest_s_pass_lines() {
    let log = "        PASS [   1.459s] (   1/2057) prw::testsuite a::b\n        PASS [   9.600s] (   2/2057) prw::testsuite c::d\n\
               SETUP PASS [   0.342s] fakes: cargo build\n        PASS [   3.200s] (   3/2057) prw::testsuite e::f\n        PASS [   0.100s] (   4/2057) prw::testsuite g::h\n";
    let got: Vec<(String, u64)> = slow_of(log).into_iter().map(|m| (m.what, m.number)).collect();
    assert_eq!(got, [("prw::testsuite c::d".to_string(), 10), ("prw::testsuite e::f".to_string(), 3), ("prw::testsuite a::b".to_string(), 1)]);
    assert!(slow_of("nothing here").is_empty());
}

#[test]
fn each_crate_s_strays_come_from_the_shape_counts() {
    let json = r#"{"a": {"x": 1, "y": 2}, "b": {"x": 0, "y": 0}, "c": {"x": 5}, "d": {"x": 1}, "e": {"x": 1, "y": 1}}"#;
    let got: Vec<(Kind, String, u64)> = shape_of(json).into_iter().map(|m| (m.kind, m.what, m.number)).collect();
    assert_eq!(got, [(Kind::Shape, "c".to_string(), 5), (Kind::Shape, "a".to_string(), 3), (Kind::Shape, "e".to_string(), 2)]);
    assert!(shape_of("not json").is_empty());
}

#[test]
fn unused_dependencies_are_counted_by_crate() {
    let printed = "Analyzing dependencies of crates in this directory...\ncargo-machete found the following unused dependencies in this directory:\n\
                   prw -- ./crates/prw/Cargo.toml:\n\tserde\n\tregex\ncore -- ./crates/core/Cargo.toml:\n\tlibc\nDone!\n";
    let got: Vec<(Kind, String, u64)> = unused_of(printed).into_iter().map(|m| (m.kind, m.what, m.number)).collect();
    assert_eq!(got, [(Kind::Unused, "prw".to_string(), 2), (Kind::Unused, "core".to_string(), 1)]);
    assert!(unused_of("didn't find any unused dependencies\n").is_empty());
}

#[test]
fn the_measures_take_turns_by_kind() {
    let got = worst_first(vec![
        vec![measure(Kind::Function, "f1", 3), measure(Kind::Function, "f2", 2)],
        vec![],
        vec![measure(Kind::Shape, "s1", 1)],
        vec![measure(Kind::Slow, "t1", 4), measure(Kind::Slow, "t2", 3), measure(Kind::Slow, "t3", 2)],
    ]);
    let names: Vec<&str> = got.iter().map(|m| m.what.as_str()).collect();
    assert_eq!(names, ["f1", "s1", "t1", "f2", "t2", "t3"]);
}
