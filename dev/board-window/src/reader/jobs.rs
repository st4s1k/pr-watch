// The tests job's own lines in queue.log (the read in Rust, part 5): which lines of the log are the job's, so the runners'
// lines read apart. Twin of the `job` set of parse() in devboard/hooks/reader/testsjob.ts (which also makes the job's runs,
// kept there until parts 14 and 15): a run's start, its end, its suite line and the failing tests that follow, a rerun and
// its flaky tests. The builds' own lines interleave with them.
use super::lanes::{stamped, text};
use regex::Regex;
use std::collections::HashSet;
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

/// A run of the job as far as its lines need: its release, whether it is open, whether its suite line came, what it says
struct Run {
    tag: String,
    open: bool,
    suite: bool,
    running: bool,
    rerun_passed: bool,
}

/// The indexes of the log's lines that are the tests job's
pub fn job_lines(log: &[String]) -> HashSet<usize> {
    let mut job = HashSet::new();
    let mut run: Option<Run> = None;
    for (i, l) in log.iter().enumerate() {
        let words = if stamped(l) { text(l) } else { l.as_str() };
        if let Some(c) = START.captures(words) {
            run = Some(Run { tag: c[1].to_string(), open: true, suite: false, running: true, rerun_passed: false });
            job.insert(i);
        } else if PASSED.is_match(words) || FAILED.is_match(words) || BUG.is_match(words) {
            job.insert(i);
            let tag = [&PASSED, &FAILED, &BUG].iter().find_map(|r| r.captures(words)).map(|c| c[1].to_string());
            if let Some(r) = run.as_mut().filter(|r| Some(&r.tag) == tag.as_ref()) {
                r.open = false;
                r.running = false;
            }
        } else if NO_CHECKOUT.is_match(words) || PAUSED.is_match(words) || YIELDED.is_match(words) {
            job.insert(i);
            if let Some(r) = run.as_mut().filter(|r| r.open) {
                r.open = false;
                r.running = false;
            }
        } else if OWN.is_match(words) {
            job.insert(i);
        } else if let Some(r) = run.as_mut().filter(|r| r.open) {
            if SUITE.is_match(words) && !r.suite && r.running {
                job.insert(i);
                r.suite = true;
                if !words.contains("ALL CHECKS PASSED") && !words.contains("rerunning") && !NONE.is_match(words) {
                    r.running = false;
                }
            } else if r.suite {
                // after its suite line: the failing tests, the rerun and the flaky tests it passed
                if FAIL.is_match(words) {
                    job.insert(i);
                } else if words.starts_with("  rerun passed") {
                    job.insert(i);
                    r.rerun_passed = true;
                } else if words.starts_with("  rerun failed too") {
                    job.insert(i);
                    r.rerun_passed = false;
                    r.running = false;
                } else if r.rerun_passed && FLAKY.is_match(words) {
                    job.insert(i);
                }
            }
        }
    }
    job
}
