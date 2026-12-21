use super::item::Item;
use super::state::Step;
use super::JobWorld;
use crate::loops::batch::BatchItem;
use crate::progress::jobwords::JobWords;
use crate::ship::cargo::Cargo;
use crate::ship::short;
use prw_types::outside::{Outside, RULE};
use regex::Regex;
use std::sync::LazyLock;

pub const MOST_BUGS: usize = 8;
pub const RERAN_RED: &str = "fails in the rerun too";
pub const ONE_RUN: &str = "failed in one GitHub Actions run, with no rerun";
const LANE: &str = "tests";
const FIRST_TESTS: usize = 5;
const KIND_CHARS: usize = 80;

static SPACES: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"\s+"));
static QUOTED: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r"`[^`]*`"));
static A_TEST: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^[\w-]+(::[\w/-]+)+$"));

#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    pub test: String,
    pub error: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    RerunRed,
    OneRun,
}

impl Found {
    pub fn words(self) -> &'static str {
        match self {
            Self::RerunRed => RERAN_RED,
            Self::OneRun => ONE_RUN,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueuedBugs {
    pub fresh: usize,
    pub skipped: Vec<String>,
}

pub trait BugWorld: JobWorld {
    fn queue(&mut self) -> String;
    fn tests_job(&mut self, step: Step, tag: &str, test: &str);
    fn flaky_log(&mut self) -> String;
    fn flaky(&mut self, line: &str);
    fn fixed_after(&mut self, test: &str, run: &str) -> Option<String>;
}

impl Failed {
    pub fn of(line: &str) -> Failed {
        let test = line.split_whitespace().nth(1).unwrap_or("");
        let error = line.split_once(": ").map_or(line, |(_, error)| error);
        Failed {
            test: test.strip_suffix(':').unwrap_or(test).to_string(),
            error: error.to_string(),
        }
    }

    pub fn names_a_test(test: &str) -> bool {
        A_TEST.is_match(test)
    }

    pub fn bug_item(&self, tag: &str, at: &str, found: Found) -> Item {
        let title = format!("{} fails on {tag}.", self.test);
        let text = format!(
            "**{title}** *(S · bug)* Found by the tests job on release {tag} ({at}), and it {}. First error: {}. \
             Alone: {}. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the \
             code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose. {RULE}\n",
            found.words(),
            Outside::wrap("test error", None, &self.error),
            Self::alone(&self.test)
        );
        Item {
            name: Item::name_of("bug", &self.test),
            title,
            text,
        }
    }

    pub fn file_item(file: &str, fs: &[Failed], tag: &str, at: &str, found: Found) -> Item {
        let title = format!("{file} fails on {tag}: {} tests.", fs.len());
        let tests: Vec<String> = fs
            .iter()
            .map(|f| {
                format!(
                    "{} ({})",
                    Self::alone(&f.test),
                    Outside::wrap("test error", None, &f.error)
                )
            })
            .collect();
        let text = format!(
            "**{title}** *({} · bug)* Found by the tests job on release {tag} ({at}), and each {}. One build for \
             the file (the maintainer, 2026-10-13: fast development): run each test alone, find why (the item that \
             brought it: its release notes, a test written but never run, or a real break), and fix the code or the test so it passes \
             for the right reason; its assertions stay unless the feature changed them on purpose. The tests: {}. {RULE}\n",
            if fs.len() > 3 { "M" } else { "S" },
            found.words(),
            tests.join("; ")
        );
        Item {
            name: Item::name_of("bug", file),
            title,
            text,
        }
    }

    pub fn flaky_days(flaky_log: &str, test: &str) -> Vec<String> {
        let mut days: Vec<String> = vec![];
        for words in flaky_log
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
        {
            if words.iter().skip(3).any(|word| *word == test)
                && !days.iter().any(|day| day == words[0])
            {
                days.push(words[0].to_string());
            }
        }
        days.sort();
        days
    }

    pub fn flaky_item(&self, sha: &str, at: &str, before: &[String]) -> Item {
        let name = JobWords::short_test(&self.test);
        let title = format!("{name} passes every time.");
        let again = if before.is_empty() {
            String::new()
        } else {
            format!(
                " Flaky before ({}): rewrite it or delete it, never retry around it.",
                before.join(" ")
            )
        };
        let text = format!(
            "**{title}** *(S · bug)* Flaky: it failed in the run of {} on {at} and passed in the rerun. First error: {}. DECISIONS \"A \
             flaky test is a bug\": find why it fails under load (state shared with another test, a wait on time, a read the test \
             does not wait for) and fix the test or the code; its assertions stay. Alone: {}.{again} {RULE}\n",
            short(sha),
            Outside::wrap("test error", None, &self.error),
            Self::alone(&self.test)
        );
        Item {
            name: Item::name_of("flaky", name),
            title,
            text,
        }
    }

    pub fn family_item(sha: &str, at: &str, all: &[Failed]) -> Item {
        let (n, run) = (all.len(), short(sha));
        let title = format!("{n} flaky tests in the run of {run} pass every time.");
        let mut kinds: Vec<(String, usize)> = vec![];
        for kind in all.iter().map(|f| error_kind(&f.error)) {
            match kinds.iter_mut().find(|known| known.0 == kind) {
                Some(known) => known.1 += 1,
                None => kinds.push((kind, 1)),
            }
        }
        kinds.sort_by_key(|kind| std::cmp::Reverse(kind.1));
        let kinds: Vec<String> = kinds
            .iter()
            .map(|(kind, count)| format!("{count} × {}", Outside::wrap("test error", None, kind)))
            .collect();
        let first: Vec<String> = all
            .iter()
            .take(FIRST_TESTS)
            .map(|f| format!("{}: {}", f.test, Self::alone(&f.test)))
            .collect();
        let text = format!(
            "**{title}** *(M · bug)* Flaky: {n} tests failed in the run of {run} on {at} and passed in the rerun. Errors: {}. First \
             tests, alone: {}. DECISIONS \"A flaky test is a bug\": find the shared cause, fix it or delete the tests; assertions \
             stay. {RULE}\n",
            kinds.join(", "),
            first.join("; ")
        );
        Item {
            name: Item::name_of("flaky-run", &run),
            title,
            text,
        }
    }

    pub fn queue_bugs(
        w: &mut dyn BugWorld,
        tag: &str,
        run: &str,
        log: &str,
        failed_all: &[String],
        found: Found,
    ) -> QueuedBugs {
        let (pages, fs): (Vec<Failed>, Vec<Failed>) = failed_all
            .iter()
            .map(|line| Failed::of(line))
            .partition(|f| BatchItem::is_page_test(&f.test));
        if !pages.is_empty() {
            let names: Vec<&str> = pages.iter().map(|f| f.test.as_str()).collect();
            w.say(&format!(
                "  tests {tag}: page tests not queued: {}",
                names.join(", ")
            ));
        }
        let mut fixed: Vec<Option<String>> = Vec::with_capacity(fs.len());
        let mut fresh: Vec<(&str, Vec<usize>)> = vec![];
        for (n, f) in fs.iter().enumerate() {
            let fix = w.fixed_after(&f.test, run);
            if fix.is_none() && !Self::queued(w, &f.test) {
                let file = BatchItem::file_of(&f.test);
                match fresh.iter_mut().find(|group| group.0 == file) {
                    Some(group) => group.1.push(n),
                    None => fresh.push((file, vec![n])),
                }
            }
            fixed.push(fix);
        }
        let (mut added, mut refused) = (0, 0);
        let mut done: Vec<(&str, bool)> = vec![];
        for (n, f) in fs.iter().enumerate() {
            if let Some(fix) = &fixed[n] {
                w.tests_job(Step::Failed, tag, &f.test);
                w.say(&format!(
                    "  tests {tag}: {} fixed after this run by {fix}",
                    f.test
                ));
                continue;
            }
            let file = BatchItem::file_of(&f.test);
            let group = fresh
                .iter()
                .find(|group| group.0 == file)
                .map_or(vec![n], |group| group.1.clone());
            if let Some(took) = done
                .iter()
                .find(|tried| tried.0 == file)
                .map(|tried| tried.1)
                .filter(|_| group.contains(&n))
            {
                w.tests_job(Step::Failed, tag, &f.test);
                if took {
                    w.tests_job(Step::Queued, tag, &f.test);
                }
                continue;
            }
            let queued = Self::queued(w, &f.test);
            if !queued && (added >= MOST_BUGS || refused >= MOST_BUGS) {
                let why = if added >= MOST_BUGS {
                    format!("more than {MOST_BUGS} new failures")
                } else {
                    format!("{MOST_BUGS} refused by queue-add")
                };
                w.say(&format!("  tests {tag}: {why}: the rest are in {log}"));
                break;
            }
            w.tests_job(Step::Failed, tag, &f.test);
            if queued {
                w.say(&format!("  tests {tag}: {} already queued", f.test));
                continue;
            }
            let at = Self::now(w);
            let (item, what) = if group.len() > 1 {
                let all: Vec<Failed> = group.iter().map(|n| fs[*n].clone()).collect();
                (
                    Self::file_item(file, &all, tag, &at, found),
                    format!("{file} ({} tests)", group.len()),
                )
            } else {
                (f.bug_item(tag, &at, found), f.test.clone())
            };
            let (ok, said) = w.add(&item, LANE);
            w.say(&format!("  tests {tag}: {what}: {said}"));
            done.push((file, ok));
            if !ok {
                refused += 1;
                continue;
            }
            added += 1;
            w.tests_job(Step::Queued, tag, &f.test);
        }
        QueuedBugs {
            fresh: fresh.iter().map(|group| group.1.len()).sum(),
            skipped: fixed.into_iter().flatten().collect(),
        }
    }

    pub fn queue_flakes(w: &mut dyn BugWorld, sha: &str, failed: &[String]) {
        let flakes: Vec<Failed> = failed
            .iter()
            .map(|line| Failed::of(line))
            .filter(|f| Self::names_a_test(&f.test))
            .collect();
        let family = flakes.len() > MOST_BUGS;
        let mut family_fixed: Vec<Option<String>> = Vec::new();
        for f in &flakes {
            let at = Self::now(w);
            let before = Self::flaky_days(&w.flaky_log(), &f.test);
            w.flaky(&format!("{at} {} {}\n", short(sha), f.test));
            let fix = w.fixed_after(&f.test, sha);
            if family {
                family_fixed.push(fix);
            } else if let Some(fix) = fix {
                w.say(&format!(
                    "  flaky {}: fixed after this run by {fix}",
                    JobWords::short_test(&f.test)
                ));
            } else {
                let item = f.flaky_item(sha, &at, &before);
                let queue = w.queue();
                let same_test =
                    !f.test.contains("::") || Self::in_queue(&queue, &Self::alone(&f.test));
                let queued = same_test && Self::in_queue(&queue, &format!("**{}**", item.title));
                Self::add_flake(w, JobWords::short_test(&f.test), &item, queued);
            }
        }
        if family {
            if family_fixed.iter().all(Option::is_some) {
                let all: Vec<String> = family_fixed.into_iter().flatten().collect();
                w.say(&format!(
                    "  flaky {}: fixed after this run by {}",
                    short(sha),
                    Self::unique_fixes(&all).join(", ")
                ));
                return;
            }
            let at = Self::now(w);
            let item = Self::family_item(sha, &at, &flakes);
            let queued = Self::in_queue(&w.queue(), &format!("**{}**", item.title));
            Self::add_flake(w, &short(sha), &item, queued);
        }
    }

    pub fn done_fix_in(log: &str, test: &str) -> Option<String> {
        let file = BatchItem::file_of(test);
        let short_test = JobWords::short_test(test);
        let bug_prefix = format!("{test} fails on ");
        let file_prefix = format!("{file} fails on ");
        let flaky_title = format!("{short_test} passes every time");
        log.lines().find_map(|subject| {
            let (named, sha) = subject
                .strip_prefix("done: ")?
                .strip_suffix(')')?
                .rsplit_once(" (")?;
            let hex = !sha.is_empty() && sha.chars().all(|c| c.is_ascii_hexdigit());
            if !hex {
                return None;
            }
            let matches = named.starts_with(&bug_prefix)
                || (!file.is_empty() && named.starts_with(&file_prefix))
                || named.trim_end_matches('.') == flaky_title;
            matches.then(|| sha.to_string())
        })
    }

    pub fn unique_fixes(fixes: &[String]) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for fix in fixes {
            if !out.contains(fix) {
                out.push(fix.clone());
            }
        }
        out
    }

    fn add_flake(w: &mut dyn BugWorld, name: &str, item: &Item, queued: bool) {
        let said = if queued {
            "already queued".to_string()
        } else {
            w.add(item, LANE).1
        };
        w.say(&format!("  flaky {name}: {said}"));
    }

    fn alone(test: &str) -> String {
        if test.contains("::") {
            format!("`{}`", Cargo::alone_of(test))
        } else {
            "the tests job log".to_string()
        }
    }

    fn in_queue(queue: &str, needle: &str) -> bool {
        SPACES.replace_all(queue, " ").contains(needle)
    }

    pub fn matches_text(test: &str, text: &str) -> bool {
        Self::in_queue(text, &format!("**{test} fails on"))
            || (test.contains("::") && Self::in_queue(text, &Self::alone(test)))
    }

    fn queued(w: &mut dyn BugWorld, test: &str) -> bool {
        Self::matches_text(test, &w.queue())
    }

    fn now(w: &mut dyn BugWorld) -> String {
        w.now().strftime("%Y-%m-%d %H:%M").to_string()
    }
}

fn error_kind(error: &str) -> String {
    let plain = QUOTED.replace_all(error, "…");
    let squashed = SPACES.replace_all(plain.trim(), " ");
    squashed.chars().take(KIND_CHARS).collect()
}
