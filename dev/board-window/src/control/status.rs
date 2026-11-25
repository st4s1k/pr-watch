// `status` (twin of runner/ts/control.ts's status): what runs, the tests job's state, who holds the lock on origin, the log's last
// lines. A runner held by anything never says "running".
use super::holds::Holds;
use super::runners::TESTS;
use super::{lines, World};
use crate::cmds::told::Told;
use crate::reader::doctors::LANES;
use crate::reader::originlock::LockFile;

/// What `status` reads of the world
pub(crate) struct StatusLines<'a> {
    pub(crate) w: &'a World<'a>,
}

impl StatusLines<'_> {
    /// prw-dev run status
    pub(crate) fn lines(&self) -> Told {
        let w = self.w;
        let holds = Holds::read(&w.dir());
        let stopped = w.there("STOPPED");
        let line_of = |id: &str| {
            let row = LANES
                .iter()
                .find(|l| l.0 == id)
                .expect("the lanes table has every lane id asked for");
            let (label, up) = (row.3, w.tmux.has(row.4));
            let x = holds.held(stopped, id);
            if x.held == "running" {
                format!("{label}: {}", if up { "running" } else { "not running" })
            } else {
                format!(
                    "{label}: {}{}",
                    if up { "" } else { "not running, " },
                    x.words()
                )
            }
        };
        let mut said: Vec<String> = LANES.iter().take(5).map(|l| line_of(l.0)).collect();
        let job = holds.held(stopped, "suite").held == "running" && w.tmux.has(TESTS); // a job that runs, held by nothing, says its state
        said.push(if job {
            let state: String = w
                .read("tests-job.json")
                .chars()
                .filter(|c| *c != '\n' && *c != ' ')
                .take(160)
                .collect();
            format!(
                "{}: {state}",
                LANES.iter().find(|l| l.0 == "suite").map_or("", |l| l.3)
            )
        } else {
            line_of("suite")
        });
        said.push(line_of("errors"));
        said.push(LockFile::line(
            LockFile::parse(&w.read("origin-lock.json")).as_ref(),
            &w.now,
        ));
        let log = w.read("queue.log");
        let all: Vec<&str> = log.lines().collect();
        said.extend(
            all[all.len().saturating_sub(8)..]
                .iter()
                .map(|l| l.to_string()),
        );
        lines(&said)
    }
}
