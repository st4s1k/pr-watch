use super::{at, Tools};
use jiff::Timestamp;
use prw_dev::reader::buildcosts::Built;
use prw_dev::reader::flight::{self, Flight, InFlight};
use prw_dev::reader::holds::Holds;
use prw_dev::reader::itemcosts::Costs;
use prw_dev::reader::lanes;
use prw_dev::reader::partsrow::PartsRow;
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_dev::reader::runner::{self, Runner};
use prw_dev::reader::sessions::{Cost, RunnerSession, Sessions};
use prw_dev::reader::Kept;
use prw_dev::ship::macwait::MacWait;
use prw_dev::Error;
use std::path::PathBuf;

pub type Flights = Vec<(&'static str, Result<InFlight, Error>)>;

pub fn plan_ended(t: &Tools, lane: &str, title: &str) {
    let answer = "sessions/20261030-1000-plan.txt";
    t.file(answer, "READY x");
    t.file(&format!("{answer}.item"), &format!("{lane}\n{title}\n"));
    t.file(&format!("{answer}.sid"), "sid-plan\n");
    t.file(&format!("{answer}.model"), "claude-opus-5-5\n");
    t.file(
        &format!("{answer}.source"),
        r#"{"source": "claude", "model": "opus", "effort": "medium"}"#,
    );
    let file = std::fs::File::options()
        .write(true)
        .open(t.path().join(answer))
        .unwrap();
    file.set_modified(at("2026-10-30 10:12").into()).unwrap();
}

pub const LOOPS: &str = "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n  300     1    10:00 /x/board-window/target/release/prw-dev run loop\n";

pub struct Lanes {
    pub t: Tools,
    pub test: PathBuf,
    pub table: Vec<Proc>,
    pub panes: Vec<(String, String)>,
    pub sessions: Sessions,
    pub held: Holds,
    pub gate: Option<prw_dev::reader::gateheld::GatePause>,
    pub built: Vec<Built>,
    pub watchdog: Result<bool, String>,
    pub mac: Vec<MacWait>,
    pub now: Timestamp,
}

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
        live: std::path::PathBuf::new(),
    }
}

impl Lanes {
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
            mac: vec![],
            now: at("2026-10-30 10:30"),
        }
    }

    pub fn log(&self, said: &[&str]) -> Vec<String> {
        let lines: Vec<String> = said
            .iter()
            .map(|l| {
                if l.starts_with(|c: char| c.is_ascii_digit()) && !l.starts_with("2026-") {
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

    pub fn runners(&self, said: &[&str]) -> Vec<(&'static str, Result<Runner, Error>)> {
        let lines = self.log(said);
        let with = runner::Inputs {
            table: &Ok(self.table.clone()),
            panes: &Ok(self.panes.clone()),
            sessions: &self.sessions,
            held: &self.held,
            gate: self.gate.clone(),
            agy: &[],
            mac: &self.mac,
            now: self.now,
        };
        runner::read(
            &mut Kept::default(),
            self.t.path(),
            &lanes::split(&lines),
            &with,
        )
    }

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
            items: &Costs::default(),
            usual: &usual,
            watchdog: &self.watchdog,
        };
        flight::read(&mut Kept::default(), &with, self.now)
    }
}

pub fn item_of(flights: &Flights, key: &str) -> Flight {
    match flights.iter().find(|(k, _)| *k == key).map(|(_, f)| f) {
        Some(Ok(InFlight::Item(f))) => (**f).clone(),
        other => panic!("{key} has no item in flight: {other:?}"),
    }
}

pub fn parts_of(flights: &Flights, key: &str) -> Option<PartsRow> {
    match flights.iter().find(|(k, _)| *k == key).map(|(_, f)| f) {
        Some(Ok(InFlight::Item(f))) => f.parts.clone(),
        Some(Ok(InFlight::Shipped { parts, .. })) => parts.as_deref().cloned(),
        other => panic!("{key} has no parts list: {other:?}"),
    }
}

pub struct Suite(std::process::Child, pub Proc);

impl Suite {
    pub fn start(dir: &std::path::Path, command: &str, secs: u64) -> Suite {
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::write(dir.join("tests/run.sh"), "exec sleep 60\n").unwrap();
        let child = std::process::Command::new("bash")
            .arg("tests/run.sh")
            .current_dir(dir)
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let proc = Proc {
            pid: child.id().to_string(),
            ppid: "1".into(),
            secs,
            command: command.into(),
        };
        Suite(child, proc)
    }
}

impl Drop for Suite {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
