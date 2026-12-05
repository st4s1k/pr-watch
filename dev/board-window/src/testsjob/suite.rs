use super::bugs::Failed;
use super::TestsWorld;
use crate::diskfull::DiskFull;
use crate::ship::cargo::Cargo;
use crate::ship::macwait::MacWait;
use crate::ship::short;
use crate::whole::Whole;

const MOST_SLEEP: f64 = 60.0;
pub const JOBS: u32 = 4;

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
    DiskFull,
    Yielded,
}

pub struct SuiteEnd {
    pub end: End,
    pub log: String,
    pub failed: Vec<String>,
    pub yielded: Vec<MacWait>,
}

impl SuiteEnd {
    pub fn run(w: &mut dyn TestsWorld, sha: &str) -> SuiteEnd {
        let build = short(sha);
        let log = w.suite_log(sha);
        let label = format!("suite {build}");
        let t0 = w.seconds();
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
        let minutes = Whole::of(((w.seconds() - t0) / 60.0).floor());
        let text = lines.join("\n");
        if status == 0 {
            w.say(&format!(
                "  {label}: ALL CHECKS PASSED (Ran {} tests) · {minutes} min",
                Cargo::ran_of(&text).unwrap_or(0)
            ));
            return Self::ended(End::Passed, &log, vec![]);
        }
        if DiskFull::in_log(&text) {
            return Self::ended(End::DiskFull, &log, vec![]);
        }
        let z1 = w.slept();
        if z1 - z0 > MOST_SLEEP {
            return Self::slept_through(w, &label, "run", &log);
        }
        let failed = Cargo::nextest_failures(&text);
        if failed.is_empty() {
            let line = Self::build_error(&lines);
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
        let text = lines.join("\n");
        if DiskFull::in_log(&text) {
            return Self::ended(End::DiskFull, &rerun, vec![]);
        }
        let still = Cargo::nextest_failures(&text);
        if still.is_empty() {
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

    fn slept_through(w: &mut dyn TestsWorld, which: &str, run: &str, log: &str) -> SuiteEnd {
        w.say(&format!(
            "  {which}: the Mac slept during the {run}: it does not count, run again"
        ));
        Self::ended(End::Slept, log, vec![])
    }

    fn named(w: &mut dyn TestsWorld, failed: &[String]) {
        for line in failed {
            w.say(&format!("    {line}"));
        }
    }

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
