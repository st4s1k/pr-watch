use super::daily::Daily;
use super::dark::Dark;
use super::handover::Provider;
use super::sonarnet::{RealSonar, SonarNet};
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
use crate::loops::digs::{self, DigWorld};
use crate::loops::gate::GateAsk;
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
use crate::whole::Whole;
use crate::Error;
use num_traits::ToPrimitive;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PRW_LIMIT: Duration = Duration::from_secs(60);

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
        Real::with(tools, Box::new(RealTmux))
    }

    pub fn with(tools: &Path, tmux: Box<dyn Tmux>) -> Real {
        let tools: PathBuf = tools.components().collect();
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
            .map_or(0, |at| at.as_secs().cast_signed())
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

    fn held(&mut self) -> bool {
        self.holds().paused.contains_key(ALL)
            || !healthcheck::look(&self.ship.q.tools, Some(90.0)).green
    }

    fn dig_queued(&mut self) -> bool {
        digs::Real::at(&self.ship.q.tools)
            .digs()
            .iter()
            .any(|d| d.state != digs::Dig::PARKED)
    }

    fn dig_room(&mut self) -> bool {
        let tools = self.ship.q.tools.clone();
        GateAsk::has_room_quiet_at(&tools, "dig", &mut |line| self.ship.say(line))
    }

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

    fn asleep(&mut self) -> Option<i64> {
        Some(Whole::of(Slept::clocks()))
    }

    fn claude_at(&mut self) -> Option<f64> {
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

    fn dark(&mut self) -> bool {
        let said = Command::new("/usr/bin/pmset")
            .args(["-g", "systemstate"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        said.is_ok_and(|out| Dark::in_pmset(&String::from_utf8_lossy(&out.stdout)))
    }

    fn code(&mut self) -> String {
        Pass::own_code()
    }

    fn again(&mut self) {
        let command = LoopSessions::retried(&LoopSessions::watchdog_command(&self.tools()));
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
        Prw::ask(
            &Prw::path(&self.ship.q.tools),
            &["tables", "--json"],
            PRW_LIMIT,
        )
    }

    fn moves(&mut self, since: &str) -> Result<Value, Error> {
        Prw::ask(
            &Prw::path(&self.ship.q.tools),
            &["state", "moves", "--since", since, "--json"],
            PRW_LIMIT,
        )
    }

    fn dev_problems(&mut self) -> Vec<crate::control::health::Problem> {
        self.control(|w| crate::control::health::Facts::read(w).problems())
    }

    fn app_health(&mut self) -> Result<Value, Error> {
        Prw::ask_ok(
            &Prw::path(&self.ship.q.tools),
            &["health", "--json"],
            PRW_LIMIT,
            &[0, 1],
        )
    }

    fn groom_tick(&mut self) -> String {
        Survived::of(|| groomcheck::run(&self.ship.q.tools, &["tick".to_string()]))
            .and_then(Result::ok)
            .unwrap_or_default()
    }

    fn target_net(&mut self) {
        let tools = self.ship.q.tools.clone();
        TargetSweep::net_kept(&tools, || TargetSweep::run(&tools, &["net".to_string()]));
    }

    fn orphan_net(&mut self) {
        let line = Leftovers::end_orphans(&work_of(&self.ship.q.tools));
        if !line.is_empty() {
            self.say(&line);
        }
    }

    fn sonar_net(&mut self) {
        SonarNet::run(&mut RealSonar::at(&self.ship.q.tools));
    }

    fn away_mode(&mut self) -> bool {
        crate::away::Away::here().mode().is_some()
    }

    fn claude_has_room(&mut self) -> bool {
        let world = crate::cmds::usage::World::real(&self.ship.q.tools);
        let now = self.seconds() * 1000;
        let rows =
            crate::cmds::usage::logs::Logs::new(&world).since(now - crate::cmds::usage::WEEK);
        crate::cmds::usage::week::Reading::read(&world, now, &rows).is_none_or(|r| {
            r.used < 100.0 && (r.no_window || r.window.is_none_or(|win| win < 100.0))
        })
    }

    fn agy_has_room(&mut self) -> bool {
        agy_has_room_in(&self.state(), jiff::Timestamp::now())
    }

    fn dev_chat_provider(&mut self) -> Option<Provider> {
        let table = self.table();
        let panes = self.panes();
        let claude_sessions =
            std::env::var_os("HOME").map(|h| Path::new(&h).join(".claude/sessions"));
        dev_chat_provider_in(&table, &panes, claude_sessions.as_deref())
    }

    fn read_topic(&mut self, name: &str) -> String {
        fs::read_to_string(
            DevHome::of(&self.ship.q.tools)
                .join("topics")
                .join(format!("{name}.md")),
        )
        .unwrap_or_default()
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
) -> Option<Provider> {
    let dev_sessions: Vec<&str> = panes
        .iter()
        .filter(|(s, _)| crate::devchat::DevChat::is_name(s))
        .map(|(s, _)| s.as_str())
        .collect();
    if !dev_sessions.is_empty() {
        let trees = procs::trees_in(table, panes, &dev_sessions);
        for p in table {
            if trees.iter().any(|tree| tree.contains(&p.pid)) {
                if is_cmd(&p.command, "agy") {
                    return Some(Provider::Agy);
                }
                if is_cmd(&p.command, "claude") {
                    return Some(Provider::Claude);
                }
            }
        }
    }
    for p in table {
        if is_cmd(&p.command, "claude")
            && (p.command.contains(crate::devchat::NAME)
                || claude_session_is_dev_chat(claude_sessions, &p.pid))
        {
            return Some(Provider::Claude);
        }
        if is_cmd(&p.command, "agy") && p.command.contains(crate::devchat::NAME) {
            return Some(Provider::Agy);
        }
    }
    None
}

pub fn agy_has_room_in(state: &Path, now: jiff::Timestamp) -> bool {
    [
        crate::reader::sources::Step::Agy(
            crate::reader::sources::Pool::Claude,
            crate::reader::sources::Way::Subscription,
        ),
        crate::reader::sources::Step::Agy(
            crate::reader::sources::Pool::Gemini,
            crate::reader::sources::Way::Subscription,
        ),
    ]
    .iter()
    .any(|&step| crate::session::pool::KeyRest::ready(state, step, now))
}
