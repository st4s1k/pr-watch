// The tests job's own lines in queue.log, and its runs (the read in Rust, parts 5 and 9). One walk makes both: which lines of the
// log are the job's, so the runners' lines read apart, and each run of the job with its release, its state, the failing tests it
// queued as bug items or found already queued, and the first line of each test's error. It was parse() in
// devboard/hooks/reader/testsjob.ts. A run's start, its end, its suite line and the failing tests that follow, a rerun and its flaky tests are
// the job's; the builds' own lines interleave with them. A tag is a release, or `main <sha7>` for the suite of a release cut.
use super::lanes::{stamp_at, stamped, text};
use jiff::Timestamp;
use regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

/// A tag in the job's lines: a release, or `main <sha7>` for the suite of a release cut
const TAG: &str = r"(?:v\S+|main [0-9a-f]{7})";

static START: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"^tests ({TAG}): the (full suite|changed files' tests)"
    ))
});
static PASSED: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^tests ({TAG}): passed")));
static FAILED: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^tests ({TAG}): failed")));
static NO_CHECKOUT: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"^tests ({TAG}): no checkout")));
static PAUSED: LazyLock<Regex> = LazyLock::new(|| re(r"^tests: paused by you"));
static YIELDED: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^tests ({TAG}): yielded")));
static OWN: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^tests( {TAG})?: ")));
static BUG: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^  tests ({TAG}): (.*)")));
static SUITE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^  (suite|quick checks|changed tests) (\w{7})"));
static NONE: LazyLock<Regex> = LazyLock::new(|| re(r": no test covers"));
static FAIL: LazyLock<Regex> = LazyLock::new(|| re(r"^    (FAIL|ERROR) ([\w.:/-]+): (.*)"));
static FLAKY: LazyLock<Regex> = LazyLock::new(|| re(r"^  flaky \S+: "));
static TOOK: LazyLock<Regex> = LazyLock::new(|| re(r"· (\d+) min$|\((\d+) min\)"));
static RAN: LazyLock<Regex> = LazyLock::new(|| re(r"Ran (\d+) tests"));
static ADDED: LazyLock<Regex> =
    LazyLock::new(|| re(r"^[\w.]+: (bugs )?place \d|^[\w.]+: scrubbed \d")); // queue-add took it

/// Where a run stands: its suite runs, it stopped with no word of its own (a job killed mid-suite, a pause), it passed or failed
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ran {
    Running,
    Idle,
    Passed,
    Failed,
}

/// A run of the job: its release, how it ended, the failing tests it queued as bug items or found already queued, and the first
/// line of each test's error (the rerun's words win over the full run's)
#[derive(Clone, Debug)]
pub struct Run {
    pub tag: String,
    pub state: Ran,
    pub queued: Vec<String>,
    pub already: Vec<String>,
    pub errors: BTreeMap<String, String>,
    /// When it began and ended, as the log stamps them; how long its suite took (minutes) and how many tests it ran
    pub start: Option<Timestamp>,
    pub end: Option<Timestamp>,
    pub minutes: Option<u64>,
    pub tests: Option<u64>,
    /// How many tests passed on the rerun after failing in the suite
    pub flaky: usize,
    open: bool,
    suite: bool,
    rerun_passed: bool,
}

impl Run {
    /// Its suite has said its line and the run goes on: the failed tests run again
    pub fn rerunning(&self) -> bool {
        self.open && self.suite
    }

    /// It has no end yet: its suite or its rerun runs
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    fn begun(tag: &str, start: Option<Timestamp>) -> Run {
        Run {
            tag: tag.into(),
            state: Ran::Running,
            queued: vec![],
            already: vec![],
            errors: BTreeMap::new(),
            start,
            end: None,
            minutes: None,
            tests: None,
            flaky: 0,
            open: true,
            suite: false,
            rerun_passed: false,
        }
    }

    /// The run ended at `at`: `state` (a run that stopped while running is idle), no longer open. A run that has an end keeps
    /// it unless `again` (a failure line moves it)
    fn ends(&mut self, state: Option<Ran>, at: Option<Timestamp>, again: bool) {
        self.state = state.unwrap_or(if self.state == Ran::Running {
            Ran::Idle
        } else {
            self.state
        });
        if again || self.end.is_none() {
            self.end = at;
        }
        self.open = false;
    }
}

/// Each run of the job in the log, oldest first, and the indexes of the log's lines that are the job's
pub fn walk(log: &[String]) -> (Vec<Run>, HashSet<usize>) {
    let mut runs: Vec<Run> = vec![];
    let mut job = HashSet::new();
    for (i, l) in log.iter().enumerate() {
        let words = if stamped(l) { text(l) } else { l.as_str() };
        // the run whose release this line names ends with it; a line of another release ends nothing
        let at = if stamped(l) { stamp_at(l) } else { None };
        // `again`: the line moves the run's end even when it has one (a failure line does, a "passed" line always did)
        let ended = |runs: &mut Vec<Run>, tag: &str, state: Ran, again: bool| {
            runs.last_mut()
                .filter(|r| r.tag == tag)
                .map(|r| r.ends(Some(state), at, again))
                .is_some()
        };
        if let Some(c) = START.captures(words) {
            runs.push(Run::begun(&c[1], at));
            job.insert(i);
        } else if let Some(c) = PASSED.captures(words) {
            job.insert(i);
            ended(&mut runs, &c[1], Ran::Passed, true);
        } else if let Some(c) = FAILED.captures(words) {
            job.insert(i);
            ended(&mut runs, &c[1], Ran::Failed, false);
        } else if NO_CHECKOUT.is_match(words) || PAUSED.is_match(words) || YIELDED.is_match(words) {
            job.insert(i);
            runs.last_mut()
                .filter(|r| r.open)
                .iter_mut()
                .for_each(|r| r.ends(None, at, false));
        } else if OWN.is_match(words) {
            job.insert(i);
        } else if let Some(c) = BUG.captures(words) {
            job.insert(i);
            if ended(&mut runs, &c[1], Ran::Failed, true) {
                let (run, what) = (runs.last_mut().expect("the run just ended"), &c[2]);
                if let Some(name) = what.strip_suffix(" already queued") {
                    run.already.push(name.to_string());
                } else if ADDED.is_match(what) {
                    run.queued
                        .push(what.split(": ").next().unwrap_or("").to_string());
                }
            }
        } else if let Some(r) = runs.last_mut().filter(|r| r.open) {
            if SUITE.is_match(words) && !r.suite && r.state == Ran::Running {
                job.insert(i);
                r.suite = true;
                r.minutes = TOOK
                    .captures(words)
                    .and_then(|c| c.get(1).or_else(|| c.get(2)))
                    .and_then(|m| m.as_str().parse().ok());
                r.tests = RAN
                    .captures(words)
                    .and_then(|c| c[1].parse().ok())
                    .or_else(|| NONE.is_match(words).then_some(0));
                if !words.contains("ALL CHECKS PASSED")
                    && !words.contains("rerunning")
                    && !NONE.is_match(words)
                {
                    (r.state, r.end) = (Ran::Failed, at);
                }
            } else if r.suite {
                // after its suite line: the failing tests, the rerun and the flaky tests it passed
                if let Some(c) = FAIL.captures(words) {
                    job.insert(i);
                    r.errors
                        .insert(c[2].to_string(), c[3].chars().take(200).collect());
                } else if words.starts_with("  rerun passed") {
                    job.insert(i);
                    r.rerun_passed = true;
                } else if words.starts_with("  rerun failed too") {
                    job.insert(i);
                    (r.rerun_passed, r.state, r.end) = (false, Ran::Failed, at);
                } else if r.rerun_passed && FLAKY.is_match(words) {
                    job.insert(i);
                    r.flaky += 1;
                }
            }
        }
    }
    (runs, job)
}

/// The indexes of the log's lines that are the tests job's
pub fn job_lines(log: &[String]) -> HashSet<usize> {
    walk(log).1
}

static FULL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"  suite \w{7}(?:: ALL CHECKS PASSED.*· (\d+) min$| \((\d+) min\): failed)")
        .expect("a fixed pattern")
});
static RAN_ALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"  suite \w{7}: ALL CHECKS PASSED \(Ran (\d+) tests").expect("a fixed pattern")
});

/// The last full suite's minutes (passed, or failed before its rerun), from any run, the items' old ones too
pub(crate) fn suite_minutes(log: &[String]) -> Option<u64> {
    log.iter().rev().find_map(|l| {
        FULL.captures(l)
            .and_then(|c| c.get(1).or_else(|| c.get(2)))
            .and_then(|m| m.as_str().parse().ok())
    })
}

/// How many tests the last full suite ran
pub(super) fn tests_run(log: &[String]) -> Option<u64> {
    RAN_ALL
        .captures_iter(&log.join("\n"))
        .last()
        .and_then(|c| c[1].parse().ok())
}

/// Whether release tag `a` comes after `b` (the first three numbers of each)
pub(super) fn newer(a: &str, b: &str) -> bool {
    let key = |t: &str| {
        t.split(|c: char| !c.is_ascii_digit())
            .filter(|n| !n.is_empty())
            .take(3)
            .map(|n| n.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let (x, y) = (key(a), key(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (
            x.get(i).map(|n| *n as i64).unwrap_or(-1),
            y.get(i).map(|n| *n as i64).unwrap_or(-1),
        );
        if p != q {
            return p > q;
        }
    }
    false
}
