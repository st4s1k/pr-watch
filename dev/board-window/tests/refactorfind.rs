// The Refactor lane's finder pass (src/cmds/refactorfind.rs) on a made-up world: an empty Refactor queue gets items from a fixed
// list of measures, in their order and at most three; a measure with no number is not queued; a queue with an item gets none.
// Clippy's lines are counted by lint name, most first.
// No test runs cargo. They were runner/ts/tests/finder.test.mjs.
use prw_dev::cmds::refactorfind::{find_item, finder_pass, lints_of, FinderWorld, Kind, Measure, MOST_ITEMS};

struct Made {
    queued: usize,
    measures: Option<Vec<Measure>>, // none: reading them fails the test
    added: Vec<(String, String)>,
    said: Vec<String>,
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
    fn add(&mut self, name: &str, text: &str) -> (bool, String) {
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
fn an_empty_queue_gets_the_first_three_measures_with_a_number() {
    let mut w = Made { queued: 0, measures: Some(fixture()), added: vec![], said: vec![] };
    finder_pass(&mut w);
    assert_eq!(w.added.len(), MOST_ITEMS);
    let names: Vec<&str> = w.added.iter().map(|a| a.0.as_str()).collect();
    assert_eq!(names, ["refactor-find-lint-clippy-too-many-lines", "refactor-find-file-crates-core-src-big-rs", "refactor-find-function-run-all"]);
    let lint = "**Clear the clippy pedantic lint clippy::too_many_lines (14).** *(S · behaviour)* Found by the finder pass (2026-11-08 04:12), \
                measure: lint clippy::too_many_lines, 14. Gain: 14 lints cleared; say the new number in the commit. It changes no behaviour: the tests pass unchanged.\n";
    assert_eq!(w.added[0].1, lint);
    assert!(w.added[1].1.starts_with("**Split crates/core/src/big.rs (1800 lines).** *(S · behaviour)* ") && w.added[1].1.contains("Gain: 1800 lines in the biggest file go down;"));
    assert!(w.added[2].1.starts_with("**Cut run_all into smaller functions (210 lines).** ") && w.added[2].1.contains("Gain: 210 lines in the biggest function go down;"));
    assert_eq!(w.said[0], "finder: Clear the clippy pedantic lint clippy::too_many_lines (14). refactor place 1 of 1");
    assert_eq!(w.said.len(), 3);

    assert!(find_item(&measure(Kind::Slow, "cargo nextest", 0), "2026-11-08 04:12").is_none());
    let (_, title, text) = find_item(&measure(Kind::Slow, "cargo nextest", 40), "2026-11-08 04:12").unwrap();
    assert_eq!(title, "Make the check cargo nextest faster (40 s).");
    assert!(text.contains("Gain: 40 s saved;"), "{text}");
}

#[test]
fn a_queue_with_an_item_gets_nothing_and_reads_no_measure() {
    let mut w = Made { queued: 1, measures: None, added: vec![], said: vec![] };
    finder_pass(&mut w);
    assert!(w.added.is_empty() && w.said.is_empty());
}

#[test]
fn no_measure_with_a_number_is_one_line_and_no_item() {
    let mut w = Made { queued: 0, measures: Some(vec![measure(Kind::File, "a.rs", 0)]), added: vec![], said: vec![] };
    finder_pass(&mut w);
    assert!(w.added.is_empty());
    assert_eq!(w.said, ["finder: the Refactor queue is empty and the measures show nothing to queue"]);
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
