// A world of the runners' lanes for the In flight tests: a tools folder with real files, a made-up ps and tmux panes, the
// sessions, holds and finished builds given, and the log written to state/queue.log. Its read runs the real runners' read
// and then the lanes' In flight, as the window's overlay does.
use super::{at, Tools};
use jiff::Timestamp;
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::flight::{self, Flight, InFlight};
use prw_dev::reader::holds::Holds;
use prw_dev::reader::lanes;
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_dev::reader::runner::{self, Runner};
use prw_dev::reader::sessions::{Cost, RunnerSession, Sessions};
use prw_dev::reader::Kept;
use prw_dev::Error;
use std::path::PathBuf;

pub type Flights = Vec<(&'static str, Result<InFlight, Error>)>;

/// The feature runner's loop (pane 200) and the bug runner's (pane 300)
pub const LOOPS: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n  300     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

pub struct Lanes {
    pub t: Tools,
    /// The test checkout: a folder of the temp world, not there until a test makes it
    pub test: PathBuf,
    pub table: Vec<Proc>,
    pub panes: Vec<(String, String)>,
    pub sessions: Sessions,
    pub held: Holds,
    /// The usage gate's hold now (the gate's own file), none by default
    pub gate: Option<prw_dev::reader::gateheld::GatePause>,
    pub built: Vec<Built>,
    pub watchdog: Result<bool, String>,
    pub now: Timestamp,
}

/// A runner session of a lane ("" is the feature runner's), with its newest step
pub fn session(lane: &str, label: &str, pid: &str, minutes: u64, step: &str) -> RunnerSession {
    RunnerSession {
        label: label.into(),
        pid: pid.into(),
        minutes,
        lane: lane.into(),
        cost: Ok(Cost::Units(0.59)),
        runs_on: Err("not read".into()),
        step: step.into(),
        step_words: String::new(),
        step_at: None,
        live: Default::default(),
    }
}

impl Lanes {
    /// The world at 10:30 on 2026-10-30, with the processes `ps` (ps's lines)
    pub fn new(name: &str, ps: &str) -> Lanes {
        let panes = [
            ("pr-watch-queue", "200"),
            ("pr-watch-bugs", "300"),
            ("pr-watch-tools-runner", "400"),
        ];
        let t = Tools::new(name);
        Lanes {
            test: t.path().parent().unwrap().join("test-checkout"),
            t,
            table: ps_lines(ps),
            panes: panes
                .iter()
                .map(|(s, p)| (s.to_string(), p.to_string()))
                .collect(),
            sessions: Sessions::default(),
            held: Holds::default(),
            gate: None,
            built: vec![],
            watchdog: Ok(true),
            now: at("2026-10-30 10:30"),
        }
    }

    /// The log's lines (the times are minutes of 2026-10-30; a line with no time is written as it is), written to state/queue.log
    pub fn log(&self, said: &[&str]) -> Vec<String> {
        let lines: Vec<String> = said
            .iter()
            .map(|l| {
                if l.starts_with(|c: char| c.is_ascii_digit()) {
                    format!("2026-10-30 {l}")
                } else {
                    l.to_string()
                }
            })
            .collect();
        self.t
            .file("state/queue.log", &format!("{}\n", lines.join("\n")));
        lines
    }

    /// The five runners as read from the log
    pub fn runners(&self, said: &[&str]) -> Vec<(&'static str, Result<Runner, Error>)> {
        let lines = self.log(said);
        let with = runner::Inputs {
            table: &Ok(self.table.clone()),
            panes: &self.panes,
            sessions: &self.sessions,
            held: &self.held,
            gate: self.gate.clone(),
            agy: &[],
            now: self.now,
        };
        runner::read(
            &mut Kept::default(),
            self.t.path(),
            &lanes::split(&lines),
            &with,
        )
    }

    /// The In flight of the four lanes, from the log
    pub fn flights(&self, said: &[&str]) -> Flights {
        let lines = self.log(said);
        let apart = lanes::split(&lines);
        let runners = self.runners(said);
        let usual = prw_dev::reader::ship::ShipTimes::usual(&apart);
        let with = flight::Inputs {
            tools: self.t.path(),
            test_dir: &self.test,
            runners: &runners,
            apart: &apart,
            log: &lines,
            table: &self.table,
            panes: &self.panes,
            sessions: &self.sessions,
            held: &self.held,
            built: &self.built,
            usual: &usual,
            watchdog: &self.watchdog,
        };
        flight::read(&mut Kept::default(), &with, self.now)
    }
}

/// The In flight of a lane as an item; a panic with the reason for any other
pub fn item_of(flights: &Flights, key: &str) -> Flight {
    match flights.iter().find(|(k, _)| *k == key).map(|(_, f)| f) {
        Some(Ok(InFlight::Item(f))) => (**f).clone(),
        other => panic!("{key} has no item in flight: {other:?}"),
    }
}
