pub mod agyconversations;
pub mod health;
pub mod healthloop;
pub mod holds;
pub mod logs;
pub mod originlock;
pub mod pause;
pub mod restart;
pub mod runners;
pub mod serving;
mod sessionhost;
pub mod start;
pub mod status;
pub(crate) mod stop;
pub mod stopworld;
pub(crate) mod worker;

use crate::cmds::devhome::DevHome;
use crate::cmds::files::{self, Who};
use crate::cmds::told::Told;
use crate::error::Error;
use crate::reader::doctors::LANES;
use jiff::Zoned;
pub use sessionhost::{
    attach_hint, mux, note_refusal, restart_detached, take_refused, HostSessions, SessionHost,
};
#[cfg(test)]
pub(crate) use sessionhost::{ensure_host_built, short_sock_root};
use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
pub use stopworld::Ends;

pub const NAMES: [&str; 26] = [
    "pause",
    "resume",
    "pause-at",
    "status",
    "start-queue",
    "start-bugs",
    "start-testfix",
    "start-tools",
    "start-refactor",
    "start-tests",
    "stop-bugs",
    "stop-testfix",
    "stop-tools",
    "stop-refactor",
    "stop-tests",
    "stop-errors",
    "unwatch",
    "start",
    "boot",
    "restart",
    "restart-wait",
    "stop",
    "stop-all",
    "stop-wait",
    "health",
    "revive-watchdog",
];

const WITHOUT_HOST: [&str; 10] = [
    "pause",
    "resume",
    "pause-at",
    "stop-bugs",
    "stop-testfix",
    "stop-tools",
    "stop-refactor",
    "stop-tests",
    "stop-errors",
    "unwatch",
];

pub struct World<'a> {
    pub tools: &'a Path,
    pub host: &'a dyn SessionHost,
    pub ends: &'a dyn Ends,
    pub end: &'a dyn Fn(i32),
    pub sleep: &'a dyn Fn(u64),
    pub running: &'a dyn Fn(&str) -> bool,
    pub now: Zoned,
    pub by: Who,
}

impl World<'_> {
    pub(crate) fn dir(&self) -> std::path::PathBuf {
        DevHome::of(self.tools).join("state")
    }
    pub(crate) fn state(&self, name: &str) -> std::path::PathBuf {
        self.dir().join(name)
    }
    pub(crate) fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.state(name)).unwrap_or_default()
    }
    pub(crate) fn there(&self, name: &str) -> bool {
        self.state(name).exists()
    }
    pub(crate) fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.state(name));
    }
    pub(crate) fn touch(&self, name: &str) {
        if let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.state(name))
        {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
    }
    pub(crate) fn named(&self, start: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with(start))
            .collect();
        names.sort();
        names
    }
    pub(crate) fn say(&self, line: &str) {
        files::say(self.tools, line);
    }
    pub(crate) fn who(&self) -> &'static str {
        self.by.says()
    }
    pub(crate) fn stamp(&self) -> String {
        self.now.strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }

    fn words_of(name: &str) -> (&'static str, usize, usize) {
        match name {
            "pause" => (
                "[all|queue|bugs|testfix|tools|refactor|tests|groom|dig|docsweep|docsfull|doctor|errors|optimizer] [reason]",
                0,
                2,
            ),
            "resume" => (
                "[queue|bugs|testfix|tools|refactor|tests|groom|dig|docsweep|docsfull|doctor|errors|optimizer]",
                0,
                1,
            ),
            "pause-at" => ("<queue|bugs|testfix|tools|refactor> [<title> [reason]]", 1, 3),
            "start" => ("[sha]", 0, 1),
            "stop" | "stop-bugs" | "stop-testfix" | "stop-tools" | "stop-refactor" => {
                ("[reason]", 0, 1)
            }
            "stop-all" => ("<now|after> [reason]", 1, 2),
            "health" => ("[--json]", 0, 1),
            _ => ("", 0, 0),
        }
    }

    pub fn run(&self, args: &[String]) -> Told {
        let Some((name, rest)) = args.split_first() else {
            return Told::failed(2, "usage: prw-dev run <name> <args>".into());
        };
        let (usage, fewest, most) = Self::words_of(name);
        if rest.len() < fewest || rest.len() > most {
            return Told::failed(
                2,
                format!("usage: prw-dev run {name} {usage}")
                    .trim_end()
                    .to_string(),
            );
        }
        let first = rest.first().map_or("", String::as_str);
        let second = rest.get(1).map_or("", String::as_str);
        let third = rest.get(2).map_or("", String::as_str);
        let loops = runners::LoopSessions { w: self };
        match name.as_str() {
            "pause" => {
                let lane = if first == holds::ALL { "" } else { first };
                pause::Pauses { w: self }.pause(lane, second)
            }
            "resume" => pause::Pauses { w: self }.resume(first),
            "pause-at" => pause::Pauses { w: self }.at(first, second, third),
            "status" => status::StatusLines { w: self }.lines(),
            "start" => start::Starts { w: self }.start(first),
            "boot" => start::Starts { w: self }.boot(),
            "restart" => restart::Restarts { w: self }.restart(),
            "restart-wait" => restart::Restarts { w: self }.restart_wait(),
            "stop" => stop::StopAll { w: self }.stop_all("after", first),
            "stop-all" => stop::StopAll { w: self }.stop_all(first, second),
            "stop-wait" => stop::StopAll { w: self }.stop_wait(),
            "health" => health::Facts::told(self, first),
            "start-tests" => loops.start_tests(),
            "stop-tests" | "stop-errors" | "unwatch" => loops.turn_off(name),
            "revive-watchdog" => loops.revive_watchdog(),
            n if n.starts_with("start-") => loops.start_one(n),
            n => loops.stop_after(n, first),
        }
    }

    fn pgrep(pattern: &str) -> bool {
        Command::new("pgrep")
            .args(["-f", pattern])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    pub(crate) fn real_on<T>(
        tools: &Path,
        host: &dyn SessionHost,
        by: Who,
        run: impl FnOnce(&World) -> T,
    ) -> T {
        let tools = &tools.components().collect::<std::path::PathBuf>();
        let sleep = |seconds: u64| std::thread::sleep(std::time::Duration::from_secs(seconds));
        let end = |pid: i32| {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        };
        run(&World {
            tools,
            host,
            ends: &stopworld::RealEnds { tools },
            end: &end,
            sleep: &sleep,
            running: &Self::pgrep,
            now: Zoned::now(),
            by,
        })
    }

    pub fn main(tools: &Path, args: &[String], by: Who) -> Told {
        let name = args.first().map_or("", String::as_str);
        if !WITHOUT_HOST.contains(&name) {
            if let Err(why) = HostSessions::program() {
                return Told::failed(1, why.to_string());
            }
        }
        if matches!(name, "start" | "boot") {
            let _ = crate::cmds::queuedir::run(tools, &["ensure".into()]);
        }
        Self::real_on(tools, &HostSessions::for_tools(tools), by, |w| w.run(args))
    }

    pub fn ask_restart(tools: &Path, names: &[&str]) {
        match mux(tools) {
            Ok(host) => Self::real_on(tools, &host, Who::Claude, |w| {
                restart::Restarts { w }.ask_restart(names);
            }),
            Err(why) => files::say(
                tools,
                &format!("{} did not start again: {why}", names.join(" ")),
            ),
        }
    }

    pub fn press(tools: &Path, args: &[String], by: Who) -> Result<String, Error> {
        Self::main(tools, args, by).press()
    }
}

pub(crate) fn tag_of(state: &str) -> String {
    match state {
        "bugs" | "testfix" | "tools" | "refactor" => format!("[{state}] "),
        _ => String::new(),
    }
}

pub(crate) fn lane_named(name: &str) -> Option<(&'static str, &'static str)> {
    let row = LANES
        .iter()
        .find(|l| l.1 == name)
        .or_else(|| LANES.iter().find(|l| l.2 == name))
        .or_else(|| LANES.iter().find(|l| l.0 == name));
    row.map(|l| (l.0, l.3))
}

pub(crate) fn id_of(name: &str) -> String {
    lane_named(name).map_or(name, |l| l.0).to_string()
}

pub(crate) fn lines(said: &[String]) -> Told {
    Told::said(said.iter().fold(String::new(), |mut out, l| {
        let _ = writeln!(out, "{l}");
        out
    }))
}

pub(crate) fn refused(mut line: String) -> Told {
    line.push('\n');
    Told {
        code: 2,
        out: line,
        err: String::new(),
    }
}
