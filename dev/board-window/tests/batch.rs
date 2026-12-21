use prw_dev::loops::batch::{BatchItem, RecheckWorld};
use prw_dev::loops::pick::Pick;
use prw_dev::ship::cargo::Cargo;
use prw_dev::testsjob::bugs::{ONE_RUN, RERAN_RED};

const SHA: &str = "abcdef0123";

fn x(n: u32) -> String {
    format!("prw-core::x::test_{n}")
}

fn item(n: u32, size: &str, tests: &[String], extra: &str) -> Pick {
    let alone: Vec<String> = tests
        .iter()
        .map(|test| format!("`cargo nextest run -E '{}'`", Cargo::nextest_filter(test)))
        .collect();
    let title = format!("Item {n}.");
    Pick {
        name: format!("item-{n}.json"),
        text: format!(
            "**{title}** *({size} · bug)* Found. {} {extra}\nQueued: 2026-10-24 10:00",
            alone.join("; ")
        ),
        title,
        size: size.into(),
        ..Pick::default()
    }
}

fn small(n: u32) -> Pick {
    item(n, "S", &[x(n)], "")
}

fn titles(batch: &[BatchItem]) -> Vec<&str> {
    batch.iter().map(|item| item.title.as_str()).collect()
}

#[derive(Default)]
struct World {
    answers: Vec<Option<Vec<String>>>,
    calls: Vec<(String, Vec<String>)>,
    dropped: Vec<(String, String)>,
    said: Vec<String>,
    stop: bool,
    stopping: bool,
}

impl RecheckWorld for World {
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
        self.calls.push((sha.into(), tests.to_vec()));
        self.stopping = self.stop;
        if self.answers.is_empty() {
            Some(vec![])
        } else {
            self.answers.remove(0)
        }
    }
    fn drop_item(&mut self, title: &str, why: &str) {
        self.dropped.push((title.into(), why.into()));
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
    fn came(&mut self) -> bool {
        self.stopping
    }
}

#[test]
fn small_items_of_one_file_go_to_one_session_and_an_m_item_never() {
    assert_eq!(BatchItem::names_of("Alone: `package(=a-b) & (test(=c))`; `package(=p) & (test(=t::m::d) | test(=m::d))`; `package(=a-b) & (test(=c))`."), ["a-b::c", "p::t::m::d"]);
    assert_eq!(
        titles(&BatchItem::pick(&[
            small(1),
            small(2),
            small(3),
            item(4, "M", &[x(4)], "")
        ])),
        ["Item 1.", "Item 2.", "Item 3."]
    );
    assert_eq!(
        BatchItem::pick(&[item(1, "M", &[x(1)], ""), small(2)]).len(),
        1
    );
    assert_eq!(
        titles(&BatchItem::pick(&[
            small(1),
            item(2, "M", &[x(2)], ""),
            small(3)
        ])),
        ["Item 1."]
    );
}

#[test]
fn five_items_at_most_unless_the_next_ones_have_the_first_ones_test_file() {
    let other: Vec<Pick> = (1..=6)
        .map(|n| item(n, "S", &[format!("t{n}::a::test_a")], ""))
        .collect();
    assert_eq!(BatchItem::pick(&other).len(), 5);
    let same: Vec<Pick> = (1..=7).map(small).collect();
    assert_eq!(BatchItem::pick(&same).len(), 7);
    assert_eq!(BatchItem::pick(&[]), []);
}

#[test]
fn a_retry_alone_item_goes_alone() {
    let marked = |n: u32| {
        item(
            n,
            "S",
            &[x(n)],
            "\nRetry alone: its batch build made no commit for it",
        )
    };
    assert_eq!(
        titles(&BatchItem::pick(&[marked(1), small(2)])),
        ["Item 1."]
    );
    assert_eq!(
        titles(&BatchItem::pick(&[small(1), marked(2), small(3)])),
        ["Item 1."]
    );
    assert!(BatchItem::retried(&marked(1).text) && !BatchItem::retried(&small(1).text));
}

#[test]
fn an_item_whose_tests_pass_on_main_is_done_with_no_session() {
    let mut w = World::default();
    assert_eq!(
        BatchItem::recheck(&mut w, BatchItem::pick(&[small(1)]), SHA),
        []
    );
    assert_eq!(w.calls, [(SHA.to_string(), vec![x(1)])]);
    assert_eq!(
        w.dropped,
        [(
            "Item 1.".to_string(),
            "passes on main abcdef0: done, no session".to_string()
        )]
    );
    assert_eq!(
        w.said,
        ["  passes on main abcdef0: done, no session (Item 1.)"]
    );
}

#[test]
fn an_item_that_still_fails_is_kept_with_only_the_tests_that_fail() {
    let mut w = World {
        answers: vec![Some(vec![x(2)])],
        ..World::default()
    };
    let left = BatchItem::recheck(
        &mut w,
        BatchItem::pick(&[item(1, "S", &[x(1), x(2)], "")]),
        SHA,
    );
    assert_eq!(left[0].failing, Some(vec![x(2)]));
    assert_eq!(w.dropped, []);
}

#[test]
fn a_flaky_item_is_never_rechecked() {
    let mut w = World::default();
    let left = BatchItem::recheck(
        &mut w,
        BatchItem::pick(&[item(1, "S", &[x(1)], "Flaky: passes in the rerun.")]),
        SHA,
    );
    assert_eq!(left.len(), 1);
    assert_eq!(w.calls, []);
    assert!(BatchItem::flaky("Flaky: x") && !BatchItem::flaky("plain"));
}

#[test]
fn a_run_with_no_test_counts_as_failing() {
    let mut w = World {
        answers: vec![None],
        ..World::default()
    };
    let left = BatchItem::recheck(&mut w, BatchItem::pick(&[small(1)]), SHA);
    assert_eq!(left[0].failing, Some(vec![x(1)]));
    assert_eq!(w.dropped, []);
}

#[test]
fn the_failing_tests_are_the_ones_the_nextest_log_names() {
    let sum = "     Summary [   2.0s] 2 tests run: 1 passed, 1 failed, 0 skipped";
    let (a, b) = ("prw-core::a".to_string(), "prw-core::b".to_string());
    let log = format!("        FAIL [   1.0s] (1/2) prw-core b\n{sum}");
    assert_eq!(
        BatchItem::failing_of(&[a.clone(), b.clone()], &log, false),
        Some(vec![b])
    );
    let one = std::slice::from_ref(&a);
    assert_eq!(
        BatchItem::failing_of(one, "     Summary [   2.0s] 1 test run: 1 passed", true),
        Some(vec![])
    );
    assert_eq!(BatchItem::failing_of(one, "no such file", false), None);
    assert_eq!(
        BatchItem::failing_of(one, sum, false),
        Some(vec![a.clone()])
    );
}

#[test]
fn the_build_prompt_names_a_batch_and_the_tests_that_still_fail() {
    let mut items = BatchItem::pick(&[small(1), small(2)]);
    for item in &mut items {
        item.failing = Some(item.tests.clone());
    }
    let note = BatchItem::note(&items, SHA);
    assert!(note.contains("Your items, in this order: 1. Item 1. (still failing on main abcdef0: prw-core::x::test_1) 2. Item 2."), "{note}");
    assert!(note.contains("Each commit's subject is its item's title exactly"));
    assert!(BatchItem::note(&items[..1], SHA)
        .starts_with("\n\nOn main abcdef0 only these still fail: prw-core::x::test_1"));
    assert_eq!(
        BatchItem::note(
            &[BatchItem {
                failing: None,
                ..items[0].clone()
            }],
            SHA
        ),
        ""
    );
    assert!(BatchItem::plan_note(&items)
        .contains("Plan these 2 items as one; name each item's cause with file:line"));
    assert_eq!(BatchItem::plan_note(&items[..1]), "");
}

#[test]
fn its_stop_ends_a_recheck_after_the_test_running_now() {
    let mut w = World {
        stop: true,
        ..World::default()
    };
    let left = BatchItem::recheck(
        &mut w,
        BatchItem::pick(&(1..=4).map(small).collect::<Vec<_>>()),
        SHA,
    );
    assert_eq!((w.calls.len(), left.len()), (1, 3));
    assert!(
        w.said[0].starts_with("rechecking 4 queued tests on main abcdef0; a STOP ends it"),
        "{:?}",
        w.said
    );
    assert!(w.said.contains(&"STOP file: the recheck ends".to_string()));
}

#[test]
fn a_runner_rerun_item_that_passes_here_is_kept_with_a_hint() {
    let mut w = World::default();
    let rerun = format!("and it {RERAN_RED}.");
    let left = BatchItem::recheck(
        &mut w,
        BatchItem::pick(&[item(1, "S", &[x(1)], &rerun)]),
        SHA,
    );
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].failing, None);
    assert!(left[0].passes_here);
    assert_eq!(w.dropped, []);
    assert_eq!(
        w.said,
        ["  passes on main abcdef0 but failed twice on the runner: kept (Item 1.)"]
    );
    assert!(!w.said.iter().any(|line| line.contains("done, no session")));
    let single = BatchItem::note(&left, SHA);
    assert!(
        single.contains("passes on this Mac at abcdef0, failed twice on the runner"),
        "{single}"
    );
    let mut both = left;
    both.push(BatchItem::pick(&[small(2)]).remove(0));
    let multi = BatchItem::note(&both, SHA);
    assert!(
        multi.contains("1. Item 1. (passes on this Mac at abcdef0, failed twice on the runner"),
        "{multi}"
    );
}

#[test]
fn a_one_github_run_item_that_passes_here_is_kept_with_its_own_hint() {
    let mut w = World::default();
    let one = format!("and it {ONE_RUN}.");
    let left = BatchItem::recheck(&mut w, BatchItem::pick(&[item(1, "S", &[x(1)], &one)]), SHA);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].failing, None);
    assert!(left[0].passes_here);
    assert_eq!(w.dropped, []);
    assert_eq!(
        w.said,
        ["  passes on main abcdef0 but failed in a GitHub Actions run: kept (Item 1.)"]
    );
    let single = BatchItem::note(&left, SHA);
    assert!(
        single.contains("passes on this Mac at abcdef0, failed in one GitHub Actions run: look for what differs there (system settings, paths, timing, shard neighbours)"),
        "{single}"
    );
    assert!(!single.contains("failed twice"), "{single}");
    let mut both = left;
    both.push(BatchItem::pick(&[small(2)]).remove(0));
    let multi = BatchItem::note(&both, SHA);
    assert!(
        multi.contains(
            "1. Item 1. (passes on this Mac at abcdef0, failed in one GitHub Actions run"
        ),
        "{multi}"
    );
    assert!(!multi.contains("failed twice"), "{multi}");
}

#[test]
fn a_flaky_item_with_the_rerun_marker_is_not_rechecked_and_gets_no_hint() {
    let mut w = World::default();
    let text = format!("Flaky: it {RERAN_RED}.");
    let left = BatchItem::recheck(
        &mut w,
        BatchItem::pick(&[item(1, "S", &[x(1)], &text)]),
        SHA,
    );
    assert_eq!(left.len(), 1);
    assert_eq!(w.calls, []);
    assert!(!left[0].passes_here);
    assert_eq!(BatchItem::note(&left, SHA), "");
}

#[test]
fn a_runner_rerun_item_that_still_fails_gets_the_failing_list_not_the_hint() {
    let mut w = World {
        answers: vec![Some(vec![x(1)])],
        ..World::default()
    };
    let rerun = format!("and it {RERAN_RED}.");
    let left = BatchItem::recheck(
        &mut w,
        BatchItem::pick(&[item(1, "S", &[x(1)], &rerun)]),
        SHA,
    );
    assert_eq!(left[0].failing, Some(vec![x(1)]));
    assert!(!left[0].passes_here);
    let note = BatchItem::note(&left, SHA);
    assert!(
        note.contains("On main abcdef0 only these still fail"),
        "{note}"
    );
    assert!(!note.contains("passes on this Mac"), "{note}");
}
