// The tests job's own lines in queue.log, and its runs (the read in Rust, parts 5 and 9). One walk makes both: which lines of the
// log are the job's, so the runners' lines read apart, and each run of the job with its release, its state, the failing tests it
// queued as bug items or found already queued, and the first line of each test's error. Twin of parse() in
// devboard/hooks/reader/testsjob.ts, which /progress and the runner's watchdog still use (the job's log patterns live twice, and a
// change goes in both). A run's start, its end, its suite line and the failing tests that follow, a rerun and its flaky tests are
// the job's; the builds' own lines interleave with them.
use super::lanes::{stamped, text};
use regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static START: LazyLock<Regex> = LazyLock::new(|| re(r"^tests (v\S+): the (full suite|changed files' tests)"));
static PASSED: LazyLock<Regex> = LazyLock::new(|| re(r"^tests (v\S+): passed"));
static FAILED: LazyLock<Regex> = LazyLock::new(|| re(r"^tests (v\S+): failed"));
static NO_CHECKOUT: LazyLock<Regex> = LazyLock::new(|| re(r"^tests (v\S+): no checkout"));
static PAUSED: LazyLock<Regex> = LazyLock::new(|| re(r"^tests: paused by you"));
static YIELDED: LazyLock<Regex> = LazyLock::new(|| re(r"^tests (v\S+): yielded"));
static OWN: LazyLock<Regex> = LazyLock::new(|| re(r"^tests( v\S+)?: "));
static BUG: LazyLock<Regex> = LazyLock::new(|| re(r"^  tests (v\S+): (.*)"));
static SUITE: LazyLock<Regex> = LazyLock::new(|| re(r"^  (suite|quick checks|changed tests) (\w{7})"));
static NONE: LazyLock<Regex> = LazyLock::new(|| re(r": no test covers"));
static FAIL: LazyLock<Regex> = LazyLock::new(|| re(r"^    (FAIL|ERROR) ([\w.]+): (.*)"));
static FLAKY: LazyLock<Regex> = LazyLock::new(|| re(r"^  flaky \S+: "));
static ADDED: LazyLock<Regex> = LazyLock::new(|| re(r"^[\w.]+: (bugs )?place \d|^[\w.]+: scrubbed \d")); // queue-add took it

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
    open: bool,
    suite: bool,
    rerun_passed: bool,
}

impl Run {
    fn begun(tag: &str) -> Run {
        Run { tag: tag.into(), state: Ran::Running, queued: vec![], already: vec![], errors: BTreeMap::new(), open: true, suite: false, rerun_passed: false }
    }

    /// The run ended: `state` (a run that stopped while running is idle), no longer open
    fn ends(&mut self, state: Option<Ran>) {
        self.state = state.unwrap_or(if self.state == Ran::Running { Ran::Idle } else { self.state });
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
        let ended = |runs: &mut Vec<Run>, tag: &str, state: Ran| runs.last_mut().filter(|r| r.tag == tag).map(|r| r.ends(Some(state))).is_some();
        if let Some(c) = START.captures(words) {
            runs.push(Run::begun(&c[1]));
            job.insert(i);
        } else if let Some(c) = PASSED.captures(words) {
            job.insert(i);
            ended(&mut runs, &c[1], Ran::Passed);
        } else if let Some(c) = FAILED.captures(words) {
            job.insert(i);
            ended(&mut runs, &c[1], Ran::Failed);
        } else if NO_CHECKOUT.is_match(words) || PAUSED.is_match(words) || YIELDED.is_match(words) {
            job.insert(i);
            runs.last_mut().filter(|r| r.open).iter_mut().for_each(|r| r.ends(None));
        } else if OWN.is_match(words) {
            job.insert(i);
        } else if let Some(c) = BUG.captures(words) {
            job.insert(i);
            if ended(&mut runs, &c[1], Ran::Failed) {
                let (run, what) = (runs.last_mut().expect("the run just ended"), &c[2]);
                if let Some(name) = what.strip_suffix(" already queued") {
                    run.already.push(name.to_string());
                } else if ADDED.is_match(what) {
                    run.queued.push(what.split(": ").next().unwrap_or("").to_string());
                }
            }
        } else if let Some(r) = runs.last_mut().filter(|r| r.open) {
            if SUITE.is_match(words) && !r.suite && r.state == Ran::Running {
                job.insert(i);
                r.suite = true;
                if !words.contains("ALL CHECKS PASSED") && !words.contains("rerunning") && !NONE.is_match(words) {
                    r.state = Ran::Failed;
                }
            } else if r.suite {
                // after its suite line: the failing tests, the rerun and the flaky tests it passed
                if let Some(c) = FAIL.captures(words) {
                    job.insert(i);
                    r.errors.insert(c[2].to_string(), c[3].chars().take(200).collect());
                } else if words.starts_with("  rerun passed") {
                    job.insert(i);
                    r.rerun_passed = true;
                } else if words.starts_with("  rerun failed too") {
                    job.insert(i);
                    (r.rerun_passed, r.state) = (false, Ran::Failed);
                } else if r.rerun_passed && FLAKY.is_match(words) {
                    job.insert(i);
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
