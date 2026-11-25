// The tests job's words for /progress's Tests row (the TypeScript reader's testsjob.ts words, result and kindWords): its state
// first, then a line for each thing more: "v1.77.0 passed (nightly: full suite, 38 min, 14:05)", "v1.106.2, nightly: full suite ·
// 3 of ~14 min · ends about 16:19", "waits for the next release", "not running: new releases go untested ...".
use crate::reader::testsjob::{JobState, Outcome, Queued, TestsJob};

/// The tests job's words
pub struct JobWords<'a>(pub &'a TestsJob);

impl JobWords<'_> {
    /// Which kind of run, in a few words: "changed: 212 tests" ("changed files' tests" until its count is known), "nightly: full
    /// suite"; `old`: what a tests-job.json from before the kinds says
    fn kind(&self, old: &str) -> String {
        let b = self.0;
        match b.kind.as_str() {
            "nightly" => "nightly: full suite".into(),
            "changed" => match b.tests {
                Some(0) => "changed: no test covers them".into(),
                Some(n) => format!("changed: {n} tests"),
                None => "changed files' tests".into(),
            },
            _ => old.into(),
        }
    }

    /// The last part of a test's name: after the last dot or the last `::`
    pub(crate) fn short_test(test: &str) -> &str {
        test.rsplit(['.', ':'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(test)
    }

    /// The shown run's result in a few words: "v1.77.0 passed (nightly: full suite, 38 min, 14:05)", or failed with its tests
    fn result(&self) -> String {
        let b = self.0;
        let parts: Vec<String> = [
            self.kind(""),
            b.minutes.map_or(String::new(), |m| format!("{m} min")),
            b.at.clone(),
        ]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
        let took = if parts.is_empty() {
            String::new()
        } else {
            format!(" ({})", parts.join(", "))
        };
        match b.result {
            Some(Outcome::Passed) => format!(
                "{} passed{took}{}",
                b.tag,
                if b.flaky > 0 {
                    format!(", {} flaky (named in flaky.log)", b.flaky)
                } else {
                    String::new()
                }
            ),
            Some(Outcome::Failed) => {
                let mut names = b
                    .failed
                    .iter()
                    .take(4)
                    .map(|f| JobWords::short_test(&f.test))
                    .collect::<Vec<_>>()
                    .join(", ");
                if b.failed.len() > 4 {
                    names.push_str(&format!(" and {} more", b.failed.len() - 4));
                }
                let already = b
                    .failed
                    .iter()
                    .filter(|f| f.queued == Queued::Already)
                    .count();
                let queued = b.failed.iter().filter(|f| f.queued == Queued::Yes).count();
                let mut notes = vec![];
                if queued > 0 {
                    notes.push(format!(
                        "{queued} queued as bug item{}",
                        if queued != 1 { "s" } else { "" }
                    ));
                }
                if already > 0 {
                    notes.push(format!("{already} already queued"));
                }
                let tests = if names.is_empty() {
                    ", see the suite log".to_string()
                } else {
                    format!(": {names}")
                };
                format!(
                    "{} failed{took}{tests}{}",
                    b.tag,
                    notes.iter().map(|n| format!("; {n}")).collect::<String>()
                )
            }
            None => String::new(),
        }
    }

    /// The tests job for /progress's Tests row: its state first, then a line for each thing more
    pub fn lines(&self) -> Vec<String> {
        let b = self.0;
        let last = self.result();
        let next: Vec<String> = if b.next.is_empty() {
            vec![]
        } else {
            vec![format!("{} is next", b.next)]
        };
        match b.state {
            JobState::Running => {
                let took = b.minutes.map_or(String::new(), |m| {
                    format!(
                        "{m}{} min",
                        b.expected.map_or(String::new(), |e| format!(" of ~{e}"))
                    )
                });
                let more = match (b.rerunning, b.failing_now) {
                    (Some(n), _) if n > 0 => {
                        vec![format!("rerunning {n} failed tests, 4 at a time")]
                    }
                    (_, n) if n > 0 => vec![format!("{n} failed so far (rerun at the end)")],
                    _ => vec![],
                };
                let ends = if b.ends.is_empty() {
                    String::new()
                } else {
                    format!("ends about {}", b.ends)
                };
                let head = [
                    format!("{}, {}", b.tag, self.kind("full suite")),
                    took,
                    ends,
                ]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                std::iter::once(head).chain(more).chain(next).collect()
            }
            JobState::Passed | JobState::Failed => std::iter::once(last).chain(next).collect(),
            JobState::Idle => ["waits for the next release".to_string()]
                .into_iter()
                .chain((!last.is_empty()).then(|| format!("last: {last}")))
                .chain(next)
                .collect(),
            _ => [
                "not running: new releases go untested (the watchdog starts it again)".to_string(),
            ]
            .into_iter()
            .chain(b.stopped.then(|| format!("it stopped during {}", b.tag)))
            .chain((!last.is_empty()).then(|| format!("last: {last}")))
            .chain(next)
            .collect(),
        }
    }
}
