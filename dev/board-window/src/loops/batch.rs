use super::pick::Pick;
use crate::ship::cargo::Cargo;
use crate::ship::short;
use crate::testsjob::bugs::{ONE_RUN, RERAN_RED};
use regex::Regex;
use std::sync::LazyLock;

pub const MOST_BATCH: usize = 5;

const PAGE_FILES: [&str; 7] = [
    "ticket-workflow::testsuite::chrome::ui_kit::the_ui_kit_",
    "test_pages",
    "test_components",
    "test_carets",
    "test_mytickets",
    "test_jiracomments",
    "test_native.Page",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchItem {
    pub title: String,
    pub size: String,
    pub text: String,
    pub tests: Vec<String>,
    pub failing: Option<Vec<String>>,
    pub passes_here: bool,
}

pub trait RecheckWorld {
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>>;
    fn drop_item(&mut self, title: &str, why: &str);
    fn say(&mut self, line: &str);
    fn came(&mut self) -> bool;
}

impl BatchItem {
    pub fn names_of(text: &str) -> Vec<String> {
        static FILTER: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"package\(=([^)\s]+)\) & \(test\(=([^)\s]+)\)"));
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

    pub fn file_of(test: &str) -> &str {
        test.rsplit_once("::").map_or(test, |(file, _)| file)
    }

    pub fn is_page_test(test: &str) -> bool {
        PAGE_FILES.iter().any(|file| test.starts_with(file))
    }

    pub fn run_of(text: &str) -> &str {
        text.split_once("Flaky: it failed in the run of ")
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .unwrap_or("")
    }

    pub fn flaky(text: &str) -> bool {
        text.contains("Flaky:")
    }

    pub fn reran_red(text: &str) -> bool {
        text.contains(RERAN_RED)
    }

    pub fn one_run(text: &str) -> bool {
        text.contains(ONE_RUN)
    }

    fn red_there(text: &str) -> &'static str {
        if Self::one_run(text) {
            "failed in one GitHub Actions run"
        } else {
            "failed twice on the runner"
        }
    }

    pub fn retried(text: &str) -> bool {
        static RETRY: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"(?:^|\s)Retry alone: \S"));
        RETRY.is_match(text)
    }

    fn alone(&self) -> bool {
        Self::retried(&self.text) || self.tests.iter().any(|test| Self::is_page_test(test))
    }

    pub fn pick(work: &[Pick]) -> Vec<BatchItem> {
        let item = |pick: &Pick| {
            let text = pick.text.split_whitespace().collect::<Vec<_>>().join(" ");
            BatchItem {
                title: pick.title.clone(),
                size: pick.size.clone(),
                tests: Self::names_of(&text),
                text,
                failing: None,
                passes_here: false,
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
                if Self::reran_red(&item.text) || Self::one_run(&item.text) {
                    item.passes_here = true;
                    let there = if Self::one_run(&item.text) {
                        "failed in a GitHub Actions run"
                    } else {
                        "failed twice on the runner"
                    };
                    w.say(&format!(
                        "  passes on main {build} but {there}: kept ({})",
                        item.title
                    ));
                    left.push(item);
                } else {
                    let said = format!("passes on main {build}: done, no session");
                    w.drop_item(&item.title, &said);
                    w.say(&format!("  {said} ({})", item.title));
                }
            } else {
                item.failing = Some(failing);
                left.push(item);
            }
        }
        left
    }

    pub fn note(items: &[BatchItem], sha: &str) -> String {
        let build = short(sha);
        let hint = |item: &BatchItem| {
            format!(
                "passes on this Mac at {build}, {}: look for what differs there (system settings, paths, timing, shard neighbours)",
                Self::red_there(&item.text)
            )
        };
        if items.len() < 2 {
            let Some(item) = items.first() else {
                return String::new();
            };
            if let Some(failing) = &item.failing {
                return format!(
                    "\n\nOn main {build} only these still fail: {}.",
                    failing.join(", ")
                );
            }
            if item.passes_here {
                return format!("\n\n{}.", hint(item));
            }
            return String::new();
        }
        let still = |item: &BatchItem| {
            if let Some(failing) = &item.failing {
                format!(" (still failing on main {build}: {})", failing.join(", "))
            } else if item.passes_here {
                format!(" ({})", hint(item))
            } else {
                String::new()
            }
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

    pub fn plan_note(items: &[BatchItem]) -> String {
        if items.len() < 2 {
            return String::new();
        }
        let titles: Vec<&str> = items.iter().map(|item| item.title.as_str()).collect();
        format!("\n\nPlan these {} items as one; name each item's cause with file:line. Items, in order: {}", items.len(), titles.join(" · "))
    }
}
