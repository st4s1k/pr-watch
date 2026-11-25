// The tests job's suite: one run of a release in the test checkout (checked out first), by cargo nextest at 4 test threads: the
// whole workspace; the failed tests rerun by name, 4 at a time too
// (the maintainer, 2026-10-13: "yes" to rerunning 4 at a time); a run or a rerun the Mac slept through does not count, dark wake
// too; a run a ticket session's wait for the Mac stopped does not count either. Each step is a queue.log line, as the devboard's
// reader reads them (src/reader/jobs.rs): "  suite <sha7>". Twin of runner/ts/suite.ts, which is gone.
use super::bugs::Failed;
use super::TestsWorld;
use crate::ship::cargo::Cargo;
use crate::ship::macwait::MacWait;
use crate::ship::short;

const MOST_SLEEP: f64 = 60.0; // seconds of sleep a run may hold and still count
pub const JOBS: u32 = 4; // a run's test threads, and its rerun's

/// How one cargo run ended: its status and its log's lines, or the sessions whose wait for the Mac stopped it
#[derive(Clone, Debug, PartialEq)]
pub enum Ran {
    Done { status: i32, lines: Vec<String> },
    Yielded(Vec<MacWait>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Passed,
    Failed,
    Slept,
    Yielded,
}

/// How a suite ended. `failed`: the lines `nextest_failures` reads in the log that stands (the rerun's, or the full run's when
/// the rerun named none); `log`: that log; `yielded`: the sessions that waited
pub struct SuiteEnd {
    pub end: End,
    pub log: String,
    pub failed: Vec<String>,
    pub yielded: Vec<MacWait>,
}

impl SuiteEnd {
    /// One run of `sha`, checked out already: the whole workspace; the failed tests rerun once, 4 at a time; each test that passes then is a flake (`Failed::queue_flakes`)
    pub fn run(w: &mut dyn TestsWorld, sha: &str) -> SuiteEnd {
        let build = short(sha);
        let log = w.suite_log(sha);
        let label = format!("suite {build}");
        let t0 = w.seconds(); // the run's time goes into queue.log (DECISIONS "The suite has a budget": 10 min at 4 jobs)
        let z0 = w.slept();
        let (status, lines) = match w.run(&[], JOBS, &log) {
            Ran::Yielded(yielded) => {
                return SuiteEnd {
                    yielded,
                    ..Self::ended(End::Yielded, &log, vec![])
                }
            }
            Ran::Done { status, lines } => (status, lines),
        };
        let minutes = ((w.seconds() - t0) / 60.0).floor() as i64;
        let text = lines.join("\n");
        if status == 0 {
            w.say(&format!(
                "  {label}: ALL CHECKS PASSED (Ran {} tests) · {minutes} min",
                Cargo::ran_of(&text).unwrap_or(0)
            ));
            return Self::ended(End::Passed, &log, vec![]);
        }
        let z1 = w.slept(); // the rerun's start too
        if z1 - z0 > MOST_SLEEP {
            return Self::slept_through(w, &label, "run", &log);
        }
        let failed = Cargo::nextest_failures(&text);
        if failed.is_empty() {
            let line = Self::build_error(&lines); // a build or doctest error, no test
            w.say(&format!(
                "  {label}: {} (see {log})",
                &line["FAIL cargo: ".len()..]
            ));
            return Self::ended(End::Failed, &log, vec![line]);
        }
        let names: Vec<String> = failed.iter().map(|line| Failed::of(line).test).collect();
        let ran = Cargo::ran_of(&text)
            .filter(|n| *n > 0)
            .map_or(String::new(), |n| format!(" · Ran {n} tests"));
        w.say(&format!(
            "  {label} ({minutes} min): failed {} - rerunning {}, {JOBS} at a time{ran}",
            Self::crates_of(&names).join(" "),
            names.len()
        ));
        Self::named(w, &failed);
        let rerun = format!("{log}.rerun");
        let (status, lines) = match w.run(&names, JOBS, &rerun) {
            Ran::Yielded(yielded) => {
                return SuiteEnd {
                    yielded,
                    ..Self::ended(End::Yielded, &log, vec![])
                }
            }
            Ran::Done { status, lines } => (status, lines),
        };
        if status == 0 {
            w.say("  rerun passed: flakes under load");
            Failed::queue_flakes(w, sha, &failed);
            return Self::ended(End::Passed, &log, vec![]);
        }
        if w.slept() - z1 > MOST_SLEEP {
            return Self::slept_through(w, &label, "rerun", &log);
        }
        let still = Cargo::nextest_failures(&lines.join("\n"));
        if still.is_empty() {
            // it could not run the tests: name and queue what the full run found, never "nothing named"
            let why: String = lines
                .iter()
                .find(|l| l.contains("could not") || l.contains("error"))
                .map_or("", String::as_str)
                .chars()
                .take(80)
                .collect();
            w.say(&format!(
                "  the rerun ran no test ({why}): the full run's failures stand"
            ));
            return Self::ended(End::Failed, &log, failed);
        }
        w.say(&format!("  rerun failed too (see {rerun})"));
        Self::named(w, &still);
        Self::ended(End::Failed, &rerun, still)
    }

    fn ended(end: End, log: &str, failed: Vec<String>) -> SuiteEnd {
        SuiteEnd {
            end,
            log: log.to_string(),
            failed,
            yielded: vec![],
        }
    }

    /// A run the Mac slept through more than a minute (a lid closed mid-run: its timeouts fail tests that are fine): it does not
    /// count, the job runs the suite again
    fn slept_through(w: &mut dyn TestsWorld, which: &str, run: &str, log: &str) -> SuiteEnd {
        w.say(&format!(
            "  {which}: the Mac slept during the {run}: it does not count, run again"
        ));
        Self::ended(End::Slept, log, vec![])
    }

    /// Each failed test and its first error line, in queue.log: a flake is named
    fn named(w: &mut dyn TestsWorld, failed: &[String]) {
        failed.iter().for_each(|line| w.say(&format!("    {line}")));
    }

    /// The crates of failed test names ("prw" of "prw::testsuite::a::b"), each once
    fn crates_of(names: &[String]) -> Vec<&str> {
        let mut crates: Vec<&str> = vec![];
        for name in names
            .iter()
            .map(|name| name.split("::").next().unwrap_or(""))
        {
            if !crates.contains(&name) {
                crates.push(name);
            }
        }
        crates
    }

    /// A failed run that named no test (a build error, a doctest): its first error line, else its last line with words
    fn build_error(lines: &[String]) -> String {
        let error = lines
            .iter()
            .map(|l| l.trim())
            .find(|l| l.starts_with("error") || l.starts_with("FAILED"));
        let line = error
            .or_else(|| lines.iter().map(|l| l.trim()).rfind(|l| !l.is_empty()))
            .unwrap_or("failed");
        format!("FAIL cargo: {line}")
    }
}
