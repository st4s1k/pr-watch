// The tests runner looks at its queue before any session (it was runner/ts/testbatch.ts; the maintainer, 2026-10-24: "I wonder
// why do we get tests one by one, why can't we do multiple before release"): an item whose tests pass on main is done with no
// session; the first item and the S items after it go to one session, up to 5 items or every item of the first one's test
// file. Pure: the runner's world comes in as a `RecheckWorld` (the build loop's: builditem.rs).
use super::pick::Pick;
use crate::ship::cargo::Cargo;
use crate::ship::short;
use regex::Regex;
use std::sync::LazyLock;

pub const MOST_BATCH: usize = 5; // items in one session, unless they share the first one's test file

/// The files of the page tests: one of them is fixed alone (the maintainer, 2026-10-26: "Yes, the tests queue fixes them")
const PAGE_FILES: [&str; 7] = [
    "prw::testsuite::chrome::ui_kit::the_ui_kit_",
    "test_pages",
    "test_components",
    "test_carets",
    "test_mytickets",
    "test_jiracomments",
    "test_native.Page",
];

/// One item of a batch: its title, its size, its text on one line, its tests by name, and the ones that still fail on main
/// (none: not rechecked)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchItem {
    pub title: String,
    pub size: String,
    pub text: String,
    pub tests: Vec<String>,
    pub failing: Option<Vec<String>>,
}

/// What a recheck needs of the world
pub trait RecheckWorld {
    /// The tests that still fail on `sha`; none: no test ran
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>>;
    /// The queue folder takes the item out
    fn drop_item(&mut self, title: &str, why: &str);
    /// A queue.log line
    fn say(&mut self, line: &str);
    /// The runner's stop came
    fn came(&mut self) -> bool;
}

impl BatchItem {
    /// The names in a text's nextest filters ("package(=a) & (test(=b::c)" is a::b::c), each once, in order
    pub fn names_of(text: &str) -> Vec<String> {
        static FILTER: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"package\(=([^)\s]+)\) & \(test\(=([^)\s]+)\)").expect("a fixed pattern")
        });
        let mut names: Vec<String> = vec![];
        for name in FILTER
            .captures_iter(text)
            .map(|found| format!("{}::{}", &found[1], &found[2]))
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// A test's file: its name without its last part ("prw::testsuite::status::the_x" is prw::testsuite::status)
    pub fn file_of(test: &str) -> &str {
        test.rsplit_once("::").map_or(test, |(file, _)| file)
    }

    /// A test of a page: one of them is fixed alone
    pub fn is_page_test(test: &str) -> bool {
        PAGE_FILES.iter().any(|file| test.starts_with(file))
    }

    /// The run a flaky item came from, its sha ("failed in the run of <sha> on"); "" for any other text
    pub fn run_of(text: &str) -> &str {
        text.split_once("Flaky: it failed in the run of ")
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .unwrap_or("")
    }

    /// A flaky item passes in a rerun: a pass proves nothing
    pub fn flaky(text: &str) -> bool {
        text.contains("Flaky:")
    }

    /// An item marked "Retry alone: <why>" (its batch build made no commit for it, or its fix could not leave the batch)
    pub fn retried(text: &str) -> bool {
        static RETRY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?:^|\s)Retry alone: \S").expect("a fixed pattern"));
        RETRY.is_match(text)
    }

    /// An item built alone, never in a batch: a marked one, or one with a page test
    fn alone(&self) -> bool {
        Self::retried(&self.text) || self.tests.iter().any(|test| Self::is_page_test(test))
    }

    /// The items one session takes, from the top of the list: the first always; the S items after it while the first is S, at most
    /// 5 unless the next one has the first one's test file; never an M, L or XL one, nor one that goes alone
    pub fn pick(work: &[Pick]) -> Vec<BatchItem> {
        let item = |pick: &Pick| {
            let text = pick.text.split_whitespace().collect::<Vec<_>>().join(" "); // on one line: a mark is found anywhere in it
            BatchItem {
                title: pick.title.clone(),
                size: pick.size.clone(),
                tests: Self::names_of(&text),
                text,
                failing: None,
            }
        };
        let mut all = work.iter().map(item);
        let Some(first) = all.next() else {
            return vec![];
        };
        if first.alone() || first.size != "S" {
            return vec![first];
        }
        let file = first
            .tests
            .first()
            .map(|test| Self::file_of(test).to_string());
        let mut batch = vec![first];
        for next in all {
            let same_file = file.is_some()
                && next
                    .tests
                    .first()
                    .map(|test| Self::file_of(test).to_string())
                    == file;
            if next.size != "S" || next.alone() || (batch.len() >= MOST_BATCH && !same_file) {
                break;
            }
            batch.push(next);
        }
        batch
    }

    /// Which of `tests` a run's log says still fail; none of them when it `passed`; nothing when it failed and no test ran (no
    /// nextest Summary line). A run that failed and named none of them: all of them
    pub fn failing_of(tests: &[String], log: &str, passed: bool) -> Option<Vec<String>> {
        if passed {
            return Some(vec![]);
        }
        Cargo::ran_of(log)?;
        let failed: Vec<String> = Cargo::failed_tests(log)
            .iter()
            .map(|pair| pair.replacen(' ', "::", 1))
            .collect();
        let named: Vec<String> = tests
            .iter()
            .filter(|test| failed.contains(test))
            .cloned()
            .collect();
        Some(if named.is_empty() {
            tests.to_vec()
        } else {
            named
        })
    }

    /// The batch rechecked on `sha`: an item whose tests all pass is dropped (queue.log says it); one that still fails is kept with
    /// those tests in `failing`; a flaky one, one with no tests, or a run that ran no test, is kept as it is. The stop is looked at
    /// between two items: the items not yet run are kept as they are
    pub fn recheck(w: &mut dyn RecheckWorld, batch: Vec<BatchItem>, sha: &str) -> Vec<BatchItem> {
        let build = short(sha);
        let runs = batch
            .iter()
            .filter(|item| !item.tests.is_empty() && !Self::flaky(&item.text))
            .count();
        if runs > 3 {
            w.say(&format!("rechecking {runs} queued tests on main {build}; a STOP ends it after the test running now"));
        }
        let mut left = vec![];
        let mut stopped = false;
        for (n, mut item) in batch.into_iter().enumerate() {
            if !stopped && n > 0 && w.came() {
                w.say("STOP file: the recheck ends");
                stopped = true;
            }
            if stopped || item.tests.is_empty() || Self::flaky(&item.text) {
                left.push(item);
                continue;
            }
            let failing = w
                .recheck(sha, &item.tests)
                .unwrap_or_else(|| item.tests.clone());
            if failing.is_empty() {
                let said = format!("passes on main {build}: done, no session");
                w.drop_item(&item.title, &said);
                w.say(&format!("  {said} ({})", item.title));
            } else {
                item.failing = Some(failing);
                left.push(item);
            }
        }
        left
    }

    /// The build prompt's part for the items left: the order and the commits for 2 or more; for one, the tests that still fail
    pub fn note(items: &[BatchItem], sha: &str) -> String {
        let build = short(sha);
        if items.len() < 2 {
            let failing = items.first().and_then(|item| item.failing.as_ref());
            return failing.map_or(String::new(), |failing| {
                format!(
                    "\n\nOn main {build} only these still fail: {}.",
                    failing.join(", ")
                )
            });
        }
        let still = |item: &BatchItem| {
            item.failing.as_ref().map_or(String::new(), |failing| {
                format!(" (still failing on main {build}: {})", failing.join(", "))
            })
        };
        let listed: Vec<String> = items
            .iter()
            .enumerate()
            .map(|(n, item)| format!("{}. {}{}", n + 1, item.title, still(item)))
            .collect();
        format!(
            "\n\nYour items, in this order: {}. Fix each in its own commit, in this order. Each commit's subject is its item's title exactly. This overrides steps 1 and 5's \"one item\" and \"ONE commit\": one commit per item, titles written exactly as the queue has them. An item you cannot fix gets no commit. READY names the top commit.",
            listed.join(" ")
        )
    }

    /// The plan session's part for 2 or more items
    pub fn plan_note(items: &[BatchItem]) -> String {
        if items.len() < 2 {
            return String::new();
        }
        let titles: Vec<&str> = items.iter().map(|item| item.title.as_str()).collect();
        format!("\n\nPlan these {} items as one; name each item's cause with file:line. Items, in order: {}", items.len(), titles.join(" · "))
    }
}
