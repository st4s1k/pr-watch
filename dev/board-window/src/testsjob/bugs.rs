// The tests job's bug items. A test that failed on a release and fails in the rerun too becomes an S · bug item, "<test> fails on
// vX.Y.Z."; two or more in one test binary become one item for the binary, "<file> fails on vX.Y.Z: <n> tests." (M past 3 tests;
// the maintainer, 2026-10-13: one build per failing test file, "yes I want fast development"); a test that failed in the run and
// passed in the rerun goes in flaky.log and becomes one too, "<test_name> passes every time." (DECISIONS "A flaky test is a bug",
// 2026-10-04: the maintainer's "gotta fix the flakiness"). A test queued already is said, not queued again, and takes none of a
// run's 8 places. The tests runner reads each test back from an item's text (loops/batch.rs, `names_of`). Twin of
// runner/ts/bugitems.ts, which is gone; tests/bugitems.rs.
use super::item::Item;
use super::state::Step;
use super::JobWorld;
use crate::loops::batch::BatchItem;
use crate::progress::jobwords::JobWords;
use crate::ship::cargo::Cargo;
use crate::ship::short;
use regex::Regex;
use std::sync::LazyLock;

pub const MOST_BUGS: usize = 8; // a run queues at most 8 new ones: more is a broken release, its log names the rest
const LANE: &str = "tests"; // the tests runner's queue

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("a fixed pattern"));
static A_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\w-]+(::[\w/-]+)+$").expect("a fixed pattern"));

/// A failed test and its first error line
#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    pub test: String,
    pub error: String,
}

/// What the bug items need of the world besides a job's own
pub trait BugWorld: JobWorld {
    /// The queue's text now: the queued items of app, bugs and tests
    fn queue(&mut self) -> String;
    /// tests-job.json: `test` failed, or was queued
    fn tests_job(&mut self, step: Step, tag: &str, test: &str);
    /// flaky.log as it is, its kept days too
    fn flaky_log(&mut self) -> String;
    /// One more line in flaky.log
    fn flaky(&mut self, line: &str);
}

impl Failed {
    /// A line of `nextest_failures` (ship/cargo.rs) as the job reads it: the test, its second word with no colon; its error, what
    /// comes after the first ": "
    pub fn of(line: &str) -> Failed {
        let test = line.split_whitespace().nth(1).unwrap_or("");
        let error = line.split_once(": ").map_or(line, |(_, error)| error);
        Failed {
            test: test.strip_suffix(':').unwrap_or(test).to_string(),
            error: error.to_string(),
        }
    }

    /// A test the runner can run alone, by nextest's name, binary::name (not a build error: "cargo")
    pub fn names_a_test(test: &str) -> bool {
        A_TEST.is_match(test)
    }

    /// The bug item of that test, found on release `tag` at `at` ("2026-10-07 14:41")
    pub fn bug_item(&self, tag: &str, at: &str) -> Item {
        let title = format!("{} fails on {tag}.", self.test);
        let text = format!(
            "**{title}** *(S · bug)* Found by the tests job on release {tag} ({at}), and it fails in the rerun too. First error: {}. \
             Alone: {}. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the \
             code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.\n",
            self.error,
            Self::alone(&self.test)
        );
        Item {
            name: Item::name_of("bug", &self.test),
            title,
            text,
        }
    }

    /// The bug item of the failures `fs` in one test binary, two or more, found on release `tag` at `at`
    pub fn file_item(file: &str, fs: &[Failed], tag: &str, at: &str) -> Item {
        let title = format!("{file} fails on {tag}: {} tests.", fs.len());
        let tests: Vec<String> = fs
            .iter()
            .map(|f| format!("{} ({})", Self::alone(&f.test), f.error))
            .collect();
        let text = format!(
            "**{title}** *({} · bug)* Found by the tests job on release {tag} ({at}), and each fails in the rerun too. One build for \
             the file (the maintainer, 2026-10-13: \"yes I want fast development\"): run each test alone, find why (the item that \
             brought it: its release notes, a test written but never run, or a real break), and fix the code or the test so it passes \
             for the right reason; its assertions stay unless the feature changed them on purpose. The tests: {}.\n",
            if fs.len() > 3 { "M" } else { "S" },
            tests.join("; ")
        );
        Item {
            name: Item::name_of("bug", file),
            title,
            text,
        }
    }

    /// The days flaky.log names `test` on ("2026-10-07 14:41 abc1234 a.B.test_x" a line), each once, oldest first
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

    /// The flaky item of that test, which failed in the run of `sha` at `at` and passed in the rerun; `before`: its `flaky_days`
    pub fn flaky_item(&self, sha: &str, at: &str, before: &[String]) -> Item {
        let name = JobWords::short_test(&self.test); // the test's last part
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
             does not wait for) and fix the test or the code; its assertions stay. Alone: {}.{again}\n",
            short(sha),
            self.error,
            Self::alone(&self.test)
        );
        Item {
            name: Item::name_of("flaky", name),
            title,
            text,
        }
    }

    /// Each test in `failed_all` (`nextest_failures` of `log`, the rerun's) still fails in the rerun; the new ones become bug items,
    /// one per test file (a file with one new failure keeps that test's own item), at most MOST_BUGS new items (a test queued
    /// already takes no place: the list comes in the same order each run, so the first 8 would hide the rest until fixed); it stops
    /// at MOST_BUGS refused too (a broken queue-add); tests-job.json names each failed, and queued once queue-add took its item. No
    /// bug for a page test (the maintainer, 2026-10-23: "park page tests"). Returns how many failures were new
    pub fn queue_bugs(w: &mut dyn BugWorld, tag: &str, log: &str, failed_all: &[String]) -> usize {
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
        let mut fresh: Vec<(&str, Vec<usize>)> = vec![]; // the new failures by test file, in the order they came
        for (n, f) in fs.iter().enumerate() {
            if !Self::queued(w, &f.test) {
                let file = BatchItem::file_of(&f.test);
                match fresh.iter_mut().find(|group| group.0 == file) {
                    Some(group) => group.1.push(n),
                    None => fresh.push((file, vec![n])),
                }
            }
        }
        let (mut added, mut refused) = (0, 0); // new items queue-add took, and those it refused: each counts to 8 on its own
        let mut done: Vec<(&str, bool)> = vec![]; // a file's item tried: true when queue-add took it
        for (n, f) in fs.iter().enumerate() {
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
                    Self::file_item(file, &all, tag, &at),
                    format!("{file} ({} tests)", group.len()),
                )
            } else {
                (f.bug_item(tag, &at), f.test.clone())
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
        fresh.iter().map(|group| group.1.len()).sum()
    }

    /// Each test in `failed` (`nextest_failures` of the run's log) passed in the rerun: a line in flaky.log, and a bug item unless
    /// one is queued already
    pub fn queue_flakes(w: &mut dyn BugWorld, sha: &str, failed: &[String]) {
        for f in failed
            .iter()
            .map(|line| Failed::of(line))
            .filter(|f| Self::names_a_test(&f.test))
        {
            let at = Self::now(w);
            let before = Self::flaky_days(&w.flaky_log(), &f.test);
            w.flaky(&format!("{at} {} {}\n", short(sha), f.test));
            let item = f.flaky_item(sha, &at, &before);
            let name = JobWords::short_test(&f.test);
            let queue = w.queue();
            let same_test = !f.test.contains("::") || Self::in_queue(&queue, &Self::alone(&f.test)); // a last part shared by two files
            if same_test && Self::in_queue(&queue, &format!("**{}**", item.title)) {
                w.say(&format!("  flaky {name}: already queued"));
            } else {
                let (_, said) = w.add(&item, LANE);
                w.say(&format!("  flaky {name}: {said}"));
            }
        }
    }

    /// How to run `test` alone: its nextest command; a name that is no test (a build error): the log
    fn alone(test: &str) -> String {
        if test.contains("::") {
            format!("`{}`", Cargo::alone_of(test))
        } else {
            "the tests job log".to_string()
        }
    }

    /// `needle` in the queue's text, a title wrapped onto its next line too
    fn in_queue(queue: &str, needle: &str) -> bool {
        SPACES.replace_all(queue, " ").contains(needle)
    }

    /// Queued on this release or one before: the test's own item, or a file's item that lists it
    fn queued(w: &mut dyn BugWorld, test: &str) -> bool {
        let queue = w.queue();
        Self::in_queue(&queue, &format!("**{test} fails on"))
            || (test.contains("::") && Self::in_queue(&queue, &Self::alone(test)))
    }

    fn now(w: &mut dyn BugWorld) -> String {
        w.now().strftime("%Y-%m-%d %H:%M").to_string()
    }
}
