use super::alerts::{GithubAlerts, RealAlerts};
use super::clock::Clock;
use super::daily::Daily;
use super::dark::Dark;
use super::health::Health;
use super::releases::Releases;
use super::sessions::Sessions;
use super::sonarnet::{RealSonar, SonarNet};
use super::state::WatchState;
use crate::cmds::devhome::DevHome;
use crate::cmds::files::Who;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::survived::Survived;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::usage::kept::KeptUsage;
use crate::cmds::{files, groomcheck, healthcheck};
use crate::control::holds::{Holds, Kind, Pause, Stop, ALL};
use crate::control::runners::{LoopSessions, WATCHDOG};
use crate::control::{HostSessions, SessionHost, World};
use crate::loops::cmd::LoopCmd;
use crate::loops::digs::{self, DigWorld};
use crate::loops::gate::GateAsk;
use crate::loops::pass::Pass;
use crate::reader::log::PastLog;
use crate::reader::procs::{self, Proc};
use crate::reader::sessions::work_of;
use crate::reader::sources::{Pool, Step, Way};
use crate::reader::Kept;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::pool::KeyRest;
use crate::session::{End, Opts};
use crate::ship::cargo::Cargo;
use crate::ship::clock::Clock as _;
use crate::ship::git::Git as _;
use crate::ship::leftovers::Leftovers;
use crate::ship::prw::Prw;
use crate::ship::release::ReleaseCut;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::testsjob::slept::Slept;
use crate::whole::Whole;
use crate::Error;
use num_traits::ToPrimitive;
use prw_core::cli::Cli;
use serde_json::Value;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PRW_LIMIT: Duration = Duration::from_secs(60);

pub struct Real {
    pub ship: RefCell<Ship>,
    tools: PathBuf,
    pub ps: fn() -> Vec<Proc>,
    pub panes: fn() -> Vec<(String, String)>,
    host: Box<dyn SessionHost>,
    kept: RefCell<Kept>,
    holds_err: RefCell<String>,
}

impl Real {
    fn ms_of(path: &Path) -> Option<i64> {
        let changed = fs::metadata(path).and_then(|file| file.modified()).ok()?;
        changed
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|at| i64::try_from(at.as_millis()).unwrap_or(i64::MAX))
    }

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

    pub fn at(tools: &Path) -> Real {
        Real::with(tools, Box::new(HostSessions::for_tools(tools)))
    }

    pub fn with(tools: &Path, host: Box<dyn SessionHost>) -> Real {
        let tools: PathBuf = tools.components().collect();
        Real {
            ship: RefCell::new(Ship::at(&tools, "")),
            tools,
            ps: || procs::ps().unwrap_or_default(),
            panes: || {
                procs::ps()
                    .map(|table| procs::host_panes(&table))
                    .unwrap_or_default()
            },
            host,
            kept: RefCell::new(Kept::default()),
            holds_err: RefCell::new(String::new()),
        }
    }

    fn state(&self) -> PathBuf {
        DevHome::of(&self.tools).join("state")
    }

    fn control<T>(&self, run: impl FnOnce(&crate::control::World) -> T) -> T {
        World::real_on(&self.tools, self.host.as_ref(), Who::Claude, run)
    }

    fn note_holds(&self, what: &str, result: Result<(), Error>) {
        match result {
            Ok(()) => self.holds_err.borrow_mut().clear(),
            Err(err) => {
                let line = format!("holds: {what} not saved: {err}");
                let mut last = self.holds_err.borrow_mut();
                if *last != line {
                    last.clone_from(&line);
                    drop(last);
                    self.say(&line);
                }
            }
        }
    }
}

impl Clock for Real {
    fn seconds(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |at| at.as_secs().cast_signed())
    }

    fn sleep(&self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn nap(&self, seconds: u64) {
        LoopCmd::nap(&self.tools, seconds);
    }
}

impl WatchState for Real {
    fn tools(&self) -> String {
        self.tools.display().to_string()
    }

    fn read(&self, name: &str) -> String {
        let path = self.ship.borrow().state(name);
        fs::read_to_string(path).unwrap_or_default()
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.ship.borrow().state(name);
        files::put_unique(&path, text)
            .unwrap_or_else(|why| panic!("state/{name} was not written: {why}"));
    }

    fn there(&self, name: &str) -> bool {
        self.ship.borrow().state(name).exists()
    }

    fn lane_mark(&self, key: &str, kind: &str) -> String {
        let state = self.state();
        files::object(&state.join(LaneMark::file_name(key)))
            .get(kind)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn set_lane_mark(&self, key: &str, kind: &str, text: &str) {
        let kept = LaneMark::run(
            &self.tools,
            &[key.to_string(), kind.to_string(), text.to_string()],
        );
        kept.unwrap_or_else(|why| panic!("the {kind} mark of {key} was not kept: {why}"));
    }

    fn say(&self, line: &str) {
        Ship::line_out(&self.tools, "", line, true);
    }

    fn lines(&self) -> Vec<String> {
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        let path = self.ship.borrow().state("queue.log");
        let mut kept = self.kept.borrow_mut();
        PastLog { path: &path }.lines(&mut kept, &today).to_vec()
    }

    fn stopped(&self) -> bool {
        LoopCmd::stopped(&self.tools)
    }

    fn holds(&self) -> Result<Holds, Error> {
        Holds::read(&self.state())
    }

    fn keep_stop(&self, id: &str, stop: &Stop) {
        self.note_holds(
            &format!("{id} stop"),
            Holds::set(&self.state(), Kind::Stopped, id, &stop.value()),
        );
    }

    fn set_pause(&self, key: &str, why: Option<&str>) {
        let value = why.map_or(Value::Null, |why| {
            let at = jiff::Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
            Pause {
                at,
                why: why.to_string(),
                by_scan: false,
            }
            .value()
        });
        self.note_holds(
            &format!("{key} pause"),
            Holds::set(&self.state(), Kind::Paused, key, &value),
        );
    }

    fn read_topic(&self, name: &str) -> String {
        fs::read_to_string(
            DevHome::of(&self.tools)
                .join("topics")
                .join(format!("{name}.md")),
        )
        .unwrap_or_default()
    }
}

impl Sessions for Real {
    fn session(&self, task: &str, label: &str) -> End {
        let repo = self.ship.borrow().q.branch.repo.clone();
        let flags = Flags {
            tag: Some("watchdog: ".to_string()),
            pauses: Some(String::new()),
            who: Some("a doctor".to_string()),
            ..Flags::default()
        };
        SessionCmd::start_as(&self.tools, &repo, task, label, Opts::default(), flags)
    }

    fn has(&self, name: &str) -> bool {
        self.host.has(name)
    }

    fn start(&self, name: &str, command: &str) {
        self.host.start(name, command);
    }

    fn kill(&self, name: &str) {
        self.host.kill(name);
    }

    fn start_runner(&self, name: &str, first: &str) {
        self.control(|w| {
            LoopSessions { w }.start_runner(name, first);
        });
    }

    fn start_loop(&self, name: &str) {
        self.control(|w| LoopSessions { w }.start_named(name));
    }

    fn running(&self, pattern: &str) -> bool {
        self.control(|w| (w.running)(pattern))
    }

    fn end(&self, pid: &str) {
        if let Ok(pid) = pid.parse::<i32>() {
            self.control(|w| (w.end)(pid));
        }
    }

    fn panes(&self) -> Vec<(String, String)> {
        (self.panes)()
    }

    fn spawn_refused(&self) -> bool {
        crate::control::take_refused()
    }

    fn away_mode(&self) -> bool {
        crate::away::Away::here().mode().is_some()
    }

    fn claude_has_room(&self) -> bool {
        crate::cmds::usage::World::real(&self.tools).refresh(self.seconds() * 1000);
        claude_has_room_in(&DevHome::of(&self.tools), jiff::Timestamp::now())
    }

    fn agy_has_room(&self) -> bool {
        agy_has_room_in(&self.state(), jiff::Timestamp::now())
    }

    fn dev_chat_provider(&self) -> Option<Cli> {
        let table = self.table();
        let mut panes = self.panes();
        if let Ok(tmux_panes) = procs::panes_by("tmux") {
            panes.extend(
                tmux_panes
                    .into_iter()
                    .filter(|(s, _)| crate::devchat::DevChat::is_name(s)),
            );
        }
        let claude_sessions = prw_core::cli::Cli::claude_dir().map(|d| d.join("sessions"));
        dev_chat_provider_in(&table, &panes, claude_sessions.as_deref())
    }
}

impl Releases for Real {
    fn tag_at(&self) -> i64 {
        self.ship.borrow_mut().tag_at().unwrap_or(0)
    }

    fn tagged(&self, version: &str) -> bool {
        !self
            .ship
            .borrow_mut()
            .git(&["ls-remote", "--tags", "origin", version])
            .stdout
            .trim()
            .is_empty()
    }

    fn unreleased(&self) -> bool {
        let ship = self.ship.borrow();
        Daily::app_unreleased(&*ship, "origin/main")
    }

    fn fix_at(&self) -> Option<i64> {
        let ship = self.ship.borrow_mut();
        let tag = ship.newest_tag();
        let range = if tag.is_empty() {
            "origin/main".to_string()
        } else {
            format!("{tag}..origin/main")
        };
        Daily::oldest_fix(
            &ship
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

    fn cut_waits(&self) -> Option<String> {
        let ship = self.ship.borrow();
        ReleaseCut::waits(&*ship, &*ship, &*ship, &*ship, true)
    }

    fn held(&self) -> bool {
        self.holds()
            .map_or(true, |holds| holds.paused.contains_key(ALL))
            || !healthcheck::look(&self.tools, Some(90.0)).green
    }

    fn dig_queued(&self) -> bool {
        digs::Real::at(&self.tools)
            .digs()
            .iter()
            .any(|d| d.state != digs::Dig::PARKED)
    }

    fn dig_room(&self) -> bool {
        let tools = self.tools.clone();
        GateAsk::has_room_quiet_at(&tools, "dig", &mut |line| self.say(line))
    }

    fn groom_tick(&self) -> String {
        Survived::of(|| groomcheck::run(&self.tools, &["tick".to_string()]))
            .and_then(Result::ok)
            .unwrap_or_default()
    }

    fn code(&self) -> String {
        Pass::own_code()
    }

    fn again(&self) {
        let command = LoopSessions::retried(&LoopSessions::watchdog_command(&self.tools()));
        crate::control::restart_detached(&self.tools, WATCHDOG, &command);
    }

    fn mtime(&self, path: &str) -> Option<i64> {
        Real::file_mtime(path)
    }

    fn alerts_poll(&self) {
        let mut alerts = RealAlerts::at(&self.tools);
        GithubAlerts::poll(&mut alerts);
    }
}

impl Health for Real {
    fn table(&self) -> Vec<Proc> {
        (self.ps)()
    }

    fn yields(&self) -> bool {
        self.ship
            .borrow_mut()
            .mac_waits()
            .is_ok_and(|waits| !waits.is_empty())
    }

    fn cargo_lock(&self) -> Vec<String> {
        Cargo::holders(&Cargo::home(), &mut |path| fs::read_to_string(path).ok())
    }

    fn steps(&self, answer: &str) -> String {
        fs::read_to_string(format!("{answer}.live")).unwrap_or_default()
    }

    fn asleep(&self) -> Option<i64> {
        Some(Whole::of(Slept::clocks()))
    }

    fn claude_at(&self) -> Option<f64> {
        let projects = fs::read_dir(files::claude_dir().join("projects")).ok()?;
        let logs = projects
            .flatten()
            .filter_map(|project| fs::read_dir(project.path()).ok())
            .flat_map(std::iter::Iterator::flatten);
        let newest = logs
            .filter(|log| log.file_name().to_string_lossy().ends_with(".jsonl"))
            .filter_map(|log| Real::ms_of(&log.path()))
            .max()?;
        Some(newest.to_f64()? / 1000.0)
    }

    fn dark(&self) -> bool {
        let said = Command::new("/usr/bin/pmset")
            .args(["-g", "systemstate"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        said.is_ok_and(|out| Dark::in_pmset(&String::from_utf8_lossy(&out.stdout)))
    }

    fn manual_checks(&self) -> bool {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let config: Option<Value> =
            fs::read_to_string(home.join("Library/Application Support/PR Watch/config.json"))
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok());
        config.is_some_and(|config| config["check_interval"] == 0)
    }

    fn tables(&self) -> Result<Value, Error> {
        Prw::ask(&Prw::path(&self.tools), &["tables", "--json"], PRW_LIMIT)
    }

    fn moves(&self, since: &str) -> Result<Value, Error> {
        Prw::ask(
            &Prw::path(&self.tools),
            &["state", "moves", "--since", since, "--json"],
            PRW_LIMIT,
        )
    }

    fn dev_problems(&self) -> Vec<crate::control::health::Problem> {
        self.control(|w| crate::control::health::Facts::read(w).problems())
    }

    fn app_health(&self) -> Result<Value, Error> {
        Prw::ask_ok(
            &Prw::path(&self.tools),
            &["health", "--json"],
            PRW_LIMIT,
            &[0, 1],
        )
    }

    fn target_net(&self) {
        let tools = self.tools.clone();
        TargetSweep::net_kept(&tools, || TargetSweep::run(&tools, &["net".to_string()]));
    }

    fn orphan_net(&self) {
        let line = Leftovers::end_orphans(&work_of(&self.tools));
        if !line.is_empty() {
            self.say(&line);
        }
    }

    fn sonar_net(&self) {
        SonarNet::run(&mut RealSonar::at(&self.tools));
    }
}

fn is_cmd(command: &str, name: &str) -> bool {
    command
        .split_whitespace()
        .next()
        .is_some_and(|bin| bin == name || bin.ends_with(&format!("/{name}")))
}

fn claude_session_is_dev_chat(dir: Option<&Path>, pid: &str) -> bool {
    let Some(dir) = dir else {
        return false;
    };
    let Ok(text) = fs::read_to_string(dir.join(format!("{pid}.json"))) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    v["name"]
        .as_str()
        .is_some_and(crate::devchat::DevChat::is_name)
}

pub fn dev_chat_provider_in(
    table: &[crate::reader::procs::Proc],
    panes: &[(String, String)],
    claude_sessions: Option<&Path>,
) -> Option<Cli> {
    let dev_sessions: Vec<&str> = panes
        .iter()
        .filter(|(s, _)| crate::devchat::DevChat::is_name(s))
        .map(|(s, _)| s.as_str())
        .collect();
    if !dev_sessions.is_empty() {
        let trees = procs::trees_in(table, panes, &dev_sessions);
        for p in table {
            if trees.iter().any(|tree| tree.contains(&p.pid)) {
                if is_cmd(&p.command, Cli::Agy.word()) {
                    return Some(Cli::Agy);
                }
                if is_cmd(&p.command, Cli::Claude.word()) {
                    return Some(Cli::Claude);
                }
            }
        }
    }
    for p in table {
        if is_cmd(&p.command, Cli::Claude.word())
            && (p.command.contains(crate::devchat::NAME)
                || claude_session_is_dev_chat(claude_sessions, &p.pid))
        {
            return Some(Cli::Claude);
        }
        if is_cmd(&p.command, Cli::Agy.word()) && p.command.contains(crate::devchat::NAME) {
            return Some(Cli::Agy);
        }
    }
    None
}

pub fn claude_has_room_in(home: &Path, now: jiff::Timestamp) -> bool {
    !KeyRest::is_there(&home.join("state"), Step::Subscription)
        && KeptUsage::read(home, now).is_none_or(|kept| kept.has_room())
}

pub fn agy_has_room_in(state: &Path, now: jiff::Timestamp) -> bool {
    let ds = crate::session::world::Real::source_state(state, now);
    [
        Step::Agy(Pool::Claude, Way::Subscription),
        Step::Agy(Pool::Gemini, Way::Subscription),
    ]
    .iter()
    .any(|&step| ds.step_ready(step))
}
