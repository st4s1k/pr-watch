// The watchdog's world, read and written for real: the switches' world (control/) with its tmux, state/'s files and the lanes'
// marks, queue.log with its kept past days, the clock, a nap that Stop ends, the doctor session in the clone, the processes
// (ps) and the tmux panes, the holds and the health check, the Mac's sleep and dark wake, Claude's newest write, the program's
// own stamp and the watchdog's start again in its tmux pane, PR Watch's tables, moves and health through prw, the dev health, a word to the dev chat,
// the release clock (git in the clone), the groom's tick and the build files' net in this process. Twin of
// runner/ts/watchworld.mjs, flowworld.mjs's reads, releasetime.mjs and codestamp.mjs, which are gone; tests/watchreal.rs.
use super::daily::Daily;
use super::dark::Dark;
use super::WatchWorld;
use crate::cmds::devhome::DevHome;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::survived::Survived;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::{files, groomcheck, healthcheck};
use crate::control::holds::{Holds, Kind, Stop, ALL};
use crate::control::runners::{LoopSessions, WATCHDOG};
use crate::control::{RealTmux, Tmux, World};
use crate::loops::cmd::LoopCmd;
use crate::loops::pass::Pass;
use crate::reader::log::PastLog;
use crate::reader::procs::{self, Proc};
use crate::reader::sessions::work_of;
use crate::reader::Kept;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::ship::cargo::Cargo;
use crate::ship::leftovers::Leftovers;
use crate::ship::prw::Prw;
use crate::ship::release::ReleaseCut;
use crate::ship::world::Real as Ship;
use crate::ship::World as _;
use crate::testsjob::slept::Slept;
use crate::Error;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PRW_LIMIT: Duration = Duration::from_secs(60); // what a prw read has to answer

/// The watchdog's world of one tools folder. `tmux`: the real one, or a test's; `ps` and `panes`: every process and every tmux
/// pane (a test's are made up; a ps that fails is an empty table); `kept`: queue.log's past days, unzipped once
pub struct Real {
    pub ship: Ship,
    pub ps: fn() -> Vec<Proc>,
    pub panes: fn() -> Vec<(String, String)>,
    tmux: Box<dyn Tmux>,
    kept: Kept,
}

impl Real {
    fn ms_of(path: &Path) -> Option<i64> {
        let changed = fs::metadata(path).and_then(|file| file.modified()).ok()?;
        changed
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|at| at.as_millis() as i64)
    }

    /// When a file was last written to, ms since 1970; a path with one star in its last part (suite-*.log): the newest file that fits
    pub fn file_mtime(path: &str) -> Option<i64> {
        let path = Path::new(path);
        let name = path.file_name()?.to_string_lossy().to_string();
        let Some((head, tail)) = name.split_once('*') else {
            return Real::ms_of(path);
        };
        let fits = |file: &fs::DirEntry| {
            file.file_name()
                .to_string_lossy()
                .strip_prefix(head)
                .is_some_and(|rest| rest.ends_with(tail))
        };
        fs::read_dir(path.parent()?)
            .ok()?
            .flatten()
            .filter(fits)
            .filter_map(|file| Real::ms_of(&file.path()))
            .max()
    }

    /// No runner: no LANE names it, so no runner's own Pause holds it
    pub fn at(tools: &Path) -> Real {
        Real::with(tools, Box::new(RealTmux))
    }

    /// The same with that tmux (a test's made-up one)
    pub fn with(tools: &Path, tmux: Box<dyn Tmux>) -> Real {
        let tools: PathBuf = tools.components().collect(); // no trailing slash: the tmux commands name files under it
        Real {
            ship: Ship::at(&tools, ""),
            ps: || procs::ps().unwrap_or_default(),
            panes: procs::panes,
            tmux,
            kept: Kept::default(),
        }
    }

    fn state(&self) -> PathBuf {
        DevHome::of(&self.ship.q.tools).join("state")
    }

    /// `run` on the switches' world of this tools folder, with this tmux
    fn control<T>(&self, run: impl FnOnce(&crate::control::World) -> T) -> T {
        World::real_on(&self.ship.q.tools, self.tmux.as_ref(), false, run)
    }
}

impl WatchWorld for Real {
    fn tools(&self) -> String {
        self.ship.q.tools.display().to_string()
    }

    fn read(&mut self, name: &str) -> String {
        fs::read_to_string(self.ship.state(name)).unwrap_or_default()
    }

    /// A write that fails ends the look, as it ended node's watchdog: nothing is done on a state that was not kept
    fn write(&mut self, name: &str, text: &str) {
        fs::write(self.ship.state(name), text)
            .unwrap_or_else(|why| panic!("state/{name} was not written: {why}"));
    }

    fn there(&mut self, name: &str) -> bool {
        self.ship.state(name).exists()
    }

    fn lane_mark(&mut self, key: &str, kind: &str) -> String {
        let state = self.state();
        files::object(&state.join(LaneMark::file_name(&state, key)))
            .get(kind)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    /// A mark that is not kept ends the look: with no tries kept, every look would send a doctor
    fn set_lane_mark(&mut self, key: &str, kind: &str, text: &str) {
        let kept = LaneMark::run(
            &self.ship.q.tools,
            &[key.to_string(), kind.to_string(), text.to_string()],
        );
        kept.unwrap_or_else(|why| panic!("the {kind} mark of {key} was not kept: {why}"));
    }

    fn say(&mut self, line: &str) {
        Ship::line_out(&self.ship.q.tools, "", line, true);
    }

    fn lines(&mut self) -> Vec<String> {
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        PastLog {
            path: &self.ship.state("queue.log"),
        }
        .lines(&mut self.kept, &today)
    }

    fn seconds(&mut self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |at| at.as_secs() as i64)
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn nap(&mut self, seconds: u64) {
        LoopCmd::nap(&self.ship.q.tools, seconds);
    }

    fn stopped(&mut self) -> bool {
        LoopCmd::stopped(&self.ship.q.tools)
    }

    /// The doctor's lines are the watchdog's, no lane's; no runner's Pause holds it; a lock its push holds says "a doctor"
    fn session(&mut self, task: &str, label: &str) -> End {
        let flags = Flags {
            tag: Some("watchdog: ".to_string()),
            pauses: Some(String::new()),
            who: Some("a doctor".to_string()),
            ..Flags::default()
        };
        SessionCmd::start_as(
            &self.ship.q.tools,
            &self.ship.q.branch.repo,
            task,
            label,
            Opts::default(),
            flags,
        )
    }

    fn has(&mut self, name: &str) -> bool {
        self.tmux.has(name)
    }

    fn start(&mut self, name: &str, command: &str) {
        self.tmux.start(name, command);
    }

    fn kill(&mut self, name: &str) {
        self.tmux.kill(name);
    }

    fn start_runner(&mut self, name: &str, first: &str) {
        self.control(|w| {
            LoopSessions { w }.start_runner(name, first);
        });
    }

    fn start_loop(&mut self, name: &str) {
        self.control(|w| LoopSessions { w }.start_named(name));
    }

    fn holds(&mut self) -> Holds {
        Holds::read(&self.state())
    }

    fn keep_stop(&mut self, id: &str, stop: &Stop) {
        Holds::set(
            &self.state(),
            Kind::Stopped,
            id,
            &json!({"at": stop.at, "why": stop.why}),
        );
    }

    fn running(&mut self, pattern: &str) -> bool {
        self.control(|w| (w.running)(pattern))
    }

    fn end(&mut self, pid: &str) {
        if let Ok(pid) = pid.parse::<i32>() {
            self.control(|w| (w.end)(pid));
        }
    }

    fn tag_at(&mut self) -> i64 {
        self.ship.tag_at()
    }

    fn tagged(&mut self, version: &str) -> bool {
        !self
            .ship
            .git(&["ls-remote", "--tags", "origin", version])
            .stdout
            .trim()
            .is_empty()
    }

    fn unreleased(&mut self) -> bool {
        Daily::app_unreleased(&mut self.ship, "origin/main")
    }

    fn fix_at(&mut self) -> Option<i64> {
        let tag = self.ship.newest_tag();
        let range = if tag.is_empty() {
            "origin/main".to_string()
        } else {
            format!("{tag}..origin/main")
        };
        Daily::oldest_fix(
            &self
                .ship
                .git(&[
                    "log",
                    "--reverse",
                    "--format=%x00%ct",
                    "--name-only",
                    &range,
                ])
                .stdout,
        )
    }

    fn cut_waits(&mut self) -> Option<String> {
        ReleaseCut::waits(&mut self.ship, true)
    }

    fn table(&mut self) -> Vec<Proc> {
        (self.ps)()
    }

    fn panes(&mut self) -> Vec<(String, String)> {
        (self.panes)()
    }

    /// The top Pause, or the health check red (green when health.json is younger than 90 s, else it checks now)
    fn held(&mut self) -> bool {
        self.holds().paused.contains_key(ALL)
            || !healthcheck::look(&self.ship.q.tools, Some(90.0)).green
    }

    /// A read that fails holds nothing
    fn yields(&mut self) -> bool {
        self.ship.mac_waits().is_ok_and(|waits| !waits.is_empty())
    }

    fn cargo_lock(&mut self) -> Vec<String> {
        Cargo::holders(&Cargo::home(), &mut |path| fs::read_to_string(path).ok())
    }

    fn steps(&mut self, answer: &str) -> String {
        fs::read_to_string(format!("{answer}.live")).unwrap_or_default()
    }

    fn mtime(&mut self, path: &str) -> Option<i64> {
        Real::file_mtime(path)
    }

    /// The clock that counts sleep less the one that does not: always read
    fn asleep(&mut self) -> Option<i64> {
        Some(Slept::clocks() as i64)
    }

    /// The newest write of any Claude session's transcript (~/.claude/projects/*/*.jsonl)
    fn claude_at(&mut self) -> Option<f64> {
        let projects = fs::read_dir(files::claude_dir().join("projects")).ok()?;
        let logs = projects
            .flatten()
            .filter_map(|project| fs::read_dir(project.path()).ok())
            .flat_map(|logs| logs.flatten());
        let newest = logs
            .filter(|log| log.file_name().to_string_lossy().ends_with(".jsonl"))
            .filter_map(|log| Real::ms_of(&log.path()))
            .max()?;
        Some(newest as f64 / 1000.0)
    }

    /// `pmset -g systemstate` with no Graphics: the lid closed, no screen, slow; false when pmset failed
    fn dark(&mut self) -> bool {
        let said = Command::new("/usr/bin/pmset")
            .args(["-g", "systemstate"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        said.is_ok_and(|out| Dark::in_pmset(&String::from_utf8_lossy(&out.stdout)))
    }

    /// This program's own file: a new build of `prw-dev` is new code
    fn code(&mut self) -> String {
        std::env::current_exe().map_or(String::new(), |program| Pass::stamp_of(&program))
    }

    /// Its pane's process ended and the watchdog started in it afresh
    fn again(&mut self) {
        let command = LoopSessions::retried(&LoopSessions::watchdog_command(&self.tools())); // the new build may be half written
        let _ = Command::new("tmux")
            .args(["respawn-pane", "-k", "-t", WATCHDOG, &command])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    fn manual_checks(&mut self) -> bool {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let config: Option<Value> =
            fs::read_to_string(home.join("Library/Application Support/PR Watch/config.json"))
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok());
        config.is_some_and(|config| config["check_interval"] == 0)
    }

    fn tables(&mut self) -> Result<Value, Error> {
        Prw::ask(&Prw::path(), &["tables", "--json"], PRW_LIMIT)
    }

    fn moves(&mut self, since: &str) -> Result<Value, Error> {
        Prw::ask(
            &Prw::path(),
            &["state", "moves", "--since", since, "--json"],
            PRW_LIMIT,
        )
    }

    fn dev_problems(&mut self) -> Vec<crate::control::health::Problem> {
        self.control(|w| crate::control::health::Facts::read(w).problems())
    }

    fn app_health(&mut self) -> Result<Value, Error> {
        Prw::ask_ok(&Prw::path(), &["health", "--json"], PRW_LIMIT, &[0, 1])
    }

    fn tell(&mut self, text: &str) -> Option<String> {
        self.ship.tell_dev(text)
    }

    /// In this process; a tick that failed or panicked printed nothing
    fn groom_tick(&mut self) -> String {
        Survived::of(|| groomcheck::run(&self.ship.q.tools, &["tick".to_string()]))
            .and_then(Result::ok)
            .unwrap_or_default()
    }

    /// In this process; its lines are in queue.log
    fn target_net(&mut self) {
        let _ = Survived::of(|| TargetSweep::run(&self.ship.q.tools, &["net".to_string()]));
    }

    fn orphan_net(&mut self) {
        let line = Leftovers::end_orphans(&work_of(&self.ship.q.tools));
        if !line.is_empty() {
            self.say(&line);
        }
    }
}
