use super::agy::Agy;
use super::agylog::AgyLog;
use super::chain::Chain;
use super::clock::Clock;
use super::cloudstart::CloudStart;
use super::config::SessionConfig;
use super::flags::Flags;
use super::holdwake::HoldWake;
use super::keychain::Keychain;
use super::masters::Masters;
use super::outside::Outside;
use super::pool::KeyRest;
use super::probe::Probe;
use super::rampeak::RamPeak;
use super::redact::Redact;
use super::sessions::Sessions;
use super::settingsline::SettingsLine;
use super::sourcepick::{DiskSourceState, OnGate};
use super::sources::{Room, SessionSources, StageOrder};
use super::state::SessionState;
use super::texts::Texts;
use super::{Session, Settings};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::object;
use crate::cmds::stagetask::{GIVEN_FILE, TASK_FILE};
use crate::cmds::switches::Switches;
use crate::cmds::testsweep::TestSweep;
use crate::cmds::{files, healthcheck, usage};
use crate::control::{
    holds::Holds, id_of, restart::RESTART_WHY, start::STOPPED, worker::LaneWorker,
};
use crate::loops::gate::GateAsk;
use crate::loops::handplan::HandItem;
use crate::loops::lanequeue::LaneQueue;
use crate::memory::Memory;
use crate::progress::lines::Lines;
use crate::reader::agy::{AgyCatalog, AGY_TAKES_CLAUDE_KEY};
use crate::reader::doctors::LANES;
use crate::reader::gateheld::GateHeld;
use crate::reader::holds::iso;
use crate::reader::itemcosts;
use crate::reader::log::PastLog;
use crate::reader::settings::{job, HeldPool, LaneSet, Source, JOB_SETTINGS};
use crate::reader::sources::{Orders, Pool, Step, Way};
use crate::reader::when::When;
use crate::ship::lane::Lane;
use crate::ship::leftovers::Leftovers;
use crate::ship::macwait::{Hold, MacWait};
use crate::ship::world::Real as Ship;
use crate::signals::Signals;
use crate::warmseed::{RealSeed, WarmSeed};
use crate::watchdog::pressure;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_core::cli::Cli;
use serde_json::Value;
use std::cell::{OnceCell, RefCell};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const CLOUD_START_LIMIT: Duration = Duration::from_secs(180);
const BIN_DIRS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"];
const CLAIM_TRIES: u32 = 100;

pub fn claim_answer_file(sessions: &Path, time: &str, label: &str) -> String {
    let plain = sessions
        .join(format!("{time}-{label}.txt"))
        .display()
        .to_string();
    if fs::create_dir_all(sessions).is_err() {
        return plain;
    }
    let mut path = plain.clone();
    for n in 1..=CLAIM_TRIES {
        if n > 1 {
            path = sessions
                .join(format!("{time}-{n}-{label}.txt"))
                .display()
                .to_string();
        }
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(format!("{path}.how"))
        {
            Ok(_) => return path,
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return plain,
        }
    }
    path
}

pub struct Real {
    pub ship: Ship,
    dir: PathBuf,
    pub pauses: String,
    pub held: String,
    started: String,
    tmux: String,
    gemini: RefCell<Option<String>>,
    wake: OnceCell<HoldWake>,
    holds_err: RefCell<String>,
}

impl Real {
    pub fn restart_held(&self, lane: &str) -> bool {
        let state = self.state();
        if !self.tmux.is_empty() {
            let _ = std::fs::remove_file(state.join(format!(".restart-{}", self.tmux)));
        }
        Holds::shown(&state)
            .stopped
            .get(lane)
            .is_some_and(|stop| !stop.by_you && stop.why == RESTART_WHY)
    }

    fn wake(&self) -> &HoldWake {
        self.wake.get_or_init(|| HoldWake::on(&self.state()))
    }

    fn home() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
    }

    pub(super) fn bin(name: &str) -> PathBuf {
        let home = Self::home().join(".local/bin");
        let dirs = BIN_DIRS.iter().map(PathBuf::from).chain([home]);
        dirs.map(|dir| dir.join(name))
            .find(|path| path.exists())
            .unwrap_or_else(|| PathBuf::from(name))
    }

    fn tmux_named(lane: &Lane) -> String {
        let state = if lane.env.is_empty() {
            "queue"
        } else {
            lane.env.as_str()
        };
        LANES
            .iter()
            .find(|l| l.1 == state)
            .map_or(String::new(), |l| LaneWorker::tmux(l.4, lane.worker))
    }

    fn gemini_key(&self) -> String {
        let mut gemini = self.gemini.borrow_mut();
        if gemini.as_deref().is_none_or(str::is_empty) {
            *gemini = Some(Keychain::read(Keychain::GEMINI_KEY));
        }
        gemini.as_deref().unwrap_or("").to_string()
    }

    fn end_with_parent() {
        let the_loop = std::env::var("PRW_SESSION_LOOP")
            .ok()
            .and_then(|pid| pid.parse::<i32>().ok())
            .filter(|pid| *pid > 1);
        if the_loop.is_some_and(|pid| !files::alive(pid)) || unsafe { libc::getppid() } == 1 {
            std::process::exit(1);
        }
    }

    pub fn app_state_dir(home: &Path) -> PathBuf {
        let app = home.join("Library/Application Support/PR Watch");
        let config: Option<Value> = fs::read_to_string(app.join("config.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        match config
            .as_ref()
            .and_then(|config| config["state_dir"].as_str())
            .filter(|named| !named.is_empty())
        {
            Some("~") => home.to_path_buf(),
            Some(named) => named
                .strip_prefix("~/")
                .map_or_else(|| PathBuf::from(named), |rest| home.join(rest)),
            None => app.join("state"),
        }
    }

    pub fn at(tools: &Path, dir: &Path, flags: Flags) -> Real {
        let mut ship = Ship::at(tools, "");
        if let Some(lane) = flags.lane {
            ship.lane = Lane::of(&lane, "1", &ship.lane.who, "");
        }
        let tmux = Self::tmux_named(&ship.lane);
        if let Some(tag) = flags.tag {
            ship.lane.tag = tag;
        }
        if let Some(who) = flags.who {
            ship.lane.who = who;
        }
        let held = flags
            .held
            .unwrap_or_else(|| std::env::var("HELD").unwrap_or_default());
        let own = if matches!(
            ship.lane.env.as_str(),
            "bugs" | "testfix" | "tools" | "refactor"
        ) {
            ship.lane.env.clone()
        } else {
            "queue".to_string()
        };
        let pauses = if held.is_empty() {
            flags.pauses.unwrap_or(own)
        } else {
            String::new()
        };
        Real {
            ship,
            dir: dir.to_path_buf(),
            pauses,
            held,
            started: flags.started,
            tmux,
            gemini: RefCell::new(None),
            wake: OnceCell::new(),
            holds_err: RefCell::new(String::new()),
        }
    }

    fn tools(&self) -> &Path {
        &self.ship.q.tools
    }

    fn state(&self) -> PathBuf {
        DevHome::of(self.tools()).join("state")
    }

    pub fn asked(&self, stage: &str, more: &[&str]) -> Vec<String> {
        let whose = if JOB_SETTINGS.iter().any(|(key, ..)| *key == stage) {
            vec!["--job", stage]
        } else {
            vec![self.ship.lane.env.as_str()]
        };
        whose
            .into_iter()
            .chain(more.iter().copied())
            .map(String::from)
            .collect()
    }

    fn back_at(until: i64) -> String {
        let now = Timestamp::now();
        When::ends(
            Timestamp::from_second(until).unwrap_or(now),
            now,
            &TimeZone::system(),
            "at ",
        )
    }

    pub fn fill(&self, text: &str) -> String {
        self.ship.filled(text)
    }

    fn append(path: &str, text: &str) {
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(text.as_bytes());
        }
    }

    fn seed_session_folder(&self, label: &str) {
        let Some(folder) = WarmSeed::session_target(
            label,
            &self.dir,
            &self.ship.work,
            &self.ship.lane.dev,
            &self.ship.lane.fix,
            !self.pauses.is_empty(),
        )
        .and_then(|target| target.parent().map(Path::to_path_buf)) else {
            return;
        };
        let tools = self.tools().to_path_buf();
        let tag = self.ship.lane.tag.clone();
        let loud = self.ship.loud;
        let say_line = |line: &str| {
            Ship::line_out(&tools, &tag, line, loud);
        };
        HandItem::seed_folder(&tools, &folder, &RealSeed::with_say(&say_line));
    }

    fn from_ant() -> String {
        let ran = Command::new("ant")
            .args(["auth", "print-credentials", "--access-token"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        ran.ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default()
    }

    pub fn aim_env(
        &self,
        run: &mut Command,
        label: &str,
        on_agy: bool,
        credential: Option<(&'static str, String)>,
    ) {
        run.env("CARGO_INCREMENTAL", "0")
            .env("WHO", &self.ship.lane.who)
            .env("QUEUE_NO_FOLD", "1")
            .env("PAGER", "cat")
            .env("GIT_PAGER", "cat")
            .env("NEXTEST_PAGER", "cat");
        self.seed_session_folder(label);
        run.env_remove("PR_WATCH_TOOLS")
            .env_remove("HELD")
            .env_remove("PRW_SESSION_LOOP")
            .env_remove(crate::standing::ENV_FILE);
        let ttl = (!on_agy)
            .then(|| {
                LaneSet::in_file(&self.state().join("sessions.json"), &self.ship.lane.env).cache_ttl
            })
            .flatten();
        match ttl {
            Some(ttl) => run.env("CLAUDE_CODE_PROMPT_CACHE_TTL", ttl),
            None => run.env_remove("CLAUDE_CODE_PROMPT_CACHE_TTL"),
        };
        if on_agy {
            run.env("PRW_SCREENGUARD_CLI", Cli::Agy.word())
                .env_remove("PRW_RUNNER");
        } else {
            run.env_remove("PRW_SCREENGUARD_CLI").env("PRW_RUNNER", "1");
        }
        if let Some((name, value)) = credential {
            run.env_remove("ANTHROPIC_API_KEY")
                .env_remove("ANTHROPIC_AUTH_TOKEN")
                .env(name, value);
        }
    }

    fn credential(&self, label: &str) -> Option<(&'static str, String)> {
        let tag = &self.ship.lane.tag;
        let found = Some(Keychain::read(Keychain::API_KEY))
            .filter(|key| !key.is_empty())
            .map(|key| ("ANTHROPIC_API_KEY", key, "session on the API credit"))
            .or_else(|| {
                Some(Self::from_ant())
                    .filter(|token| !token.is_empty())
                    .map(|token| {
                        (
                            "ANTHROPIC_AUTH_TOKEN",
                            token,
                            "session on the API credit, by the ant sign-in",
                        )
                    })
            });
        let Some((name, value, line)) = found else {
            files::say(self.tools(), &format!("{tag}api key on, but neither the keychain nor the ant sign-in gave one: session starts on the subscription ({label})"));
            return None;
        };
        files::say(self.tools(), &format!("{tag}{line} ({label})"));
        Some((name, value))
    }

    fn commit_in(&self, dirs: &[PathBuf], sha: &str) -> String {
        let git = |dir: &Path, args: &[&str]| {
            Some(self.ship.q.branch.run(dir, args, ""))
                .filter(super::super::queue::ran::Ran::ok)
                .map(|ran| ran.stdout.trim().to_string())
                .unwrap_or_default()
        };
        if !(4..=40).contains(&sha.len()) || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return String::new();
        }
        if git(&dirs[0], &["cat-file", "-t", sha]) == "commit" {
            return git(&dirs[0], &["rev-parse", &format!("{sha}^{{commit}}")]);
        }
        if sha.len() < 9 {
            return String::new();
        }
        let start = sha[..9].to_lowercase();
        dirs.iter()
            .map(|dir| git(dir, &["rev-parse", "HEAD"]))
            .find(|head| head.starts_with(&start))
            .unwrap_or_default()
    }
    pub fn source_state(state: &Path, now: Timestamp) -> DiskSourceState {
        let orders = Orders::read(state).0;
        let zoned = now.to_zoned(TimeZone::system());
        let credit_used_up_at = object(&state.join("api-credit.json"))
            .get("used_up_at")
            .and_then(Value::as_str)
            .and_then(|t| t.parse::<Timestamp>().ok())
            .map(Timestamp::as_second);
        let week_full = fs::read_to_string(state.join(".progress-usage"))
            .ok()
            .and_then(|text| {
                serde_json::from_str::<Result<usage::figures::Figures, String>>(&text).ok()
            })
            .and_then(Result::ok)
            .is_some_and(|line| line.week_used.unwrap_or(line.week) >= 100.0);
        let gate_held = object(&state.join("gate-pools.json"))
            .iter()
            .filter(|(_, held)| GateHeld::lasts(held, &zoned))
            .filter_map(|(word, held)| {
                let step = Step::parse(word)?;
                let goes_on = held
                    .get("goes_on")
                    .and_then(Value::as_str)
                    .and_then(iso)
                    .map(Timestamp::as_second);
                Some(HeldPool { step, goes_on })
            })
            .collect();
        DiskSourceState {
            masters: Masters::of(state),
            key_rests: Step::ALL.map(|step| KeyRest::until(state, step, now)),
            quota: crate::reader::quota::read_file(state),
            credit_used_up_at,
            week_full,
            gate_held,
            on_gate: OnGate::of(orders.gate_fallback),
            pinned: orders.pinned,
            now,
        }
    }
}

impl Clock for Real {
    fn seconds(&self) -> i64 {
        Timestamp::now().as_second()
    }

    fn clock(&self) -> String {
        Lines::hm(Timestamp::now())
    }

    fn sleep(&self, seconds: u64) {
        Self::end_with_parent();
        std::thread::sleep(Duration::from_secs(seconds));
        Self::end_with_parent();
    }

    fn now(&self) -> Timestamp {
        Timestamp::now()
    }

    fn nap(&self, seconds: u64) {
        Self::end_with_parent();
        self.wake().wait(seconds);
        Self::end_with_parent();
    }
}

impl SessionState for Real {
    fn stopped(&self) -> String {
        fs::read_to_string(self.state().join(STOPPED)).unwrap_or_default()
    }

    fn paused(&self) -> Option<crate::control::holds::Bar> {
        let id = if self.pauses.is_empty() {
            String::new()
        } else {
            id_of(&self.pauses)
        };
        Holds::bar(&self.state(), &id)
    }

    fn mac_wait(&self) -> Option<&'static str> {
        if self.pauses.is_empty() {
            None
        } else {
            pressure::held_in(&self.state()).then_some(pressure::CROWDED_WHY)
        }
    }

    fn came(&self, stop: &str) -> bool {
        self.wake();
        let state = self.state();
        match stop {
            "" => false,
            STOPPED => state.join(STOPPED).is_file(),
            _ if !self.tmux.is_empty()
                && state.join(format!(".restart-{}", self.tmux)).is_file() =>
            {
                true
            }
            lane => Holds::read(&state).is_ok_and(|holds| {
                holds.held(state.join(STOPPED).exists(), lane).held == "stopped"
            }),
        }
    }

    fn item_session(&self, folder: &str, title: &str, answer: &str, step: Step) {
        let tools = self.tools().to_path_buf();
        itemcosts::started_now(&tools, folder, title, answer, step, |size| {
            let set = self
                .settings_of(&step, "build", size)
                .unwrap_or_else(|| self.settings("build", size));
            (set.model, set.effort)
        });
    }

    fn item_parked(&self, item: &str) -> bool {
        !item.is_empty()
            && self
                .ship
                .q
                .find(&self.ship.lane.folder, item, "parked", true)
                .is_some()
    }

    fn waiting(&self, why: &str) {
        if !self.pauses.is_empty() {
            let key = id_of(&self.pauses);
            match Holds::set_wait(&self.state(), &key, why) {
                Ok(()) => self.holds_err.borrow_mut().clear(),
                Err(err) => {
                    let line = format!("holds: {key} wait not saved: {err}");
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

    fn red(&self) -> Option<String> {
        let health = healthcheck::look(self.tools(), Some(90.0));
        (!health.green).then(|| healthcheck::health_line(&health))
    }

    fn login_read(&self) -> String {
        fs::read_to_string(self.state().join("login-failed")).unwrap_or_default()
    }

    fn login_write(&self, text: &str) {
        let _ = fs::write(self.state().join("login-failed"), text);
    }

    fn login_clear(&self) {
        let _ = fs::remove_file(self.state().join("login-failed"));
    }

    fn say(&self, line: &str) {
        Ship::line_out(
            &self.ship.q.tools,
            &self.ship.lane.tag,
            line,
            self.ship.loud,
        );
    }

    fn log(&self) -> Vec<String> {
        PastLog::of_state(&self.ship.state(""))
    }

    fn write(&self, path: &str, text: &str) {
        let _ = fs::write(path, text);
    }

    fn read(&self, path: &str) -> String {
        fs::read(path)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default()
    }
}

impl SessionConfig for Real {
    fn charter(&self) -> String {
        fs::read_to_string(self.tools().join("runner/charter.md")).unwrap_or_default()
    }

    fn lane(&self) -> String {
        self.ship.lane.env.clone()
    }

    fn worker_key(&self) -> String {
        self.ship.lane.marks.clone()
    }

    fn pauses(&self) -> String {
        self.pauses.clone()
    }

    fn held(&self) -> String {
        self.held.clone()
    }

    fn guard(&self) -> String {
        Texts::guard_settings(&self.tools().display().to_string())
    }

    fn mcp(&self) -> String {
        let file = Self::home().join(".claude.json");
        let json: Option<Value> = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        Session::mcp_without(json.as_ref().map(|json| &json["mcpServers"]))
    }

    fn settings(&self, stage: &str, size: &str) -> Settings {
        let mut more = vec![];
        if !JOB_SETTINGS.iter().any(|(key, ..)| *key == stage) {
            more.extend(["--stage", stage]);
            if !size.is_empty() {
                more.extend(["--size", size]);
            }
        }
        more.push("--says-default");
        Settings::of(&SettingsLine::at(self.tools(), &self.asked(stage, &more)))
    }

    fn answer_file(&self, label: &str) -> String {
        Self::end_with_parent();
        let sessions = DevHome::of(self.tools()).join("sessions");
        let now = jiff::Zoned::now().strftime("%Y%m%d-%H%M%S").to_string();
        claim_answer_file(&sessions, &now, label)
    }

    fn started(&self, answer: &str) {
        if !self.started.is_empty() {
            let _ = fs::write(&self.started, format!("{answer}\n"));
        }
    }

    fn probe(&self) -> bool {
        let answered = Probe::claude() == Probe::Answered;
        if answered {
            self.answered(&Step::Subscription);
        }
        answered
    }

    fn mac_holds(&self, h: &mut Hold) -> bool {
        let mut ship = Ship::on(self.ship.q.clone(), self.ship.lane.clone());
        ship.loud = self.ship.loud;
        MacWait::holds(&ship, h, "  ")
    }

    fn ram_used(&self) -> Option<u64> {
        Memory::read_with(prw_core::process::command_output).map(|now| now.used)
    }

    fn urgent(&self, item: &str) -> bool {
        LaneQueue(&self.ship).is_urgent(item)
    }

    fn gate_fallback(&self) -> bool {
        Orders::read(&self.state()).0.gate_fallback
    }
}

impl SessionSources for Real {
    fn order(&self, stage: &str) -> StageOrder {
        let (orders, unread) = Orders::read(&self.state());
        StageOrder {
            steps: orders.of(Chain::stage(stage)).to_vec(),
            pinned: orders.pinned,
            unread,
        }
    }

    fn settings_of(&self, step: &Step, stage: &str, size: &str) -> Option<Settings> {
        let mut more = vec!["--table", step.word()];
        if !JOB_SETTINGS.iter().any(|(key, ..)| *key == stage) {
            more.extend(["--stage", stage]);
            if !size.is_empty() {
                more.extend(["--size", size]);
            }
        }
        more.push("--says-default");
        Some(Settings::of(&SettingsLine::at(
            self.tools(),
            &self.asked(stage, &more),
        )))
    }

    fn pick(&self, stage: &str) -> Source {
        let file = self.state().join("sessions.json");
        let all = object(&file);
        if JOB_SETTINGS.iter().any(|(key, ..)| *key == stage) {
            let own = job(&all, stage).source.unwrap_or_default();
            if own != Source::Order || !matches!(stage, "retry" | "queue-add") {
                return own;
            }
        }
        LaneSet::in_file(&file, &self.ship.lane.env)
            .source
            .unwrap_or_default()
    }

    fn masters(&self) -> Masters {
        Masters::of(&self.state())
    }

    fn ready(&self, step: &Step) -> bool {
        Self::source_state(&self.state(), Timestamp::now()).step_ready(*step)
    }

    fn agy_key(&self, step: &Step) -> bool {
        let held = match step {
            Step::Agy(Pool::Gemini, Way::Api) => !self.gemini_key().is_empty(),
            Step::Agy(Pool::Claude, Way::Api) => {
                AGY_TAKES_CLAUDE_KEY && !Keychain::read(Keychain::AGY_CLAUDE_KEY).is_empty()
            }
            _ => return true,
        };
        if !held {
            crate::reader::agy::mark_stale(&self.state());
        }
        held
    }

    fn refused(&self, step: &Step, words: &str, until: i64) {
        let why = if step.is_agy() {
            Agy::refusal_why(words)
        } else {
            KeyRest::PLAN_WHY
        };
        KeyRest::rest(&self.state(), *step, until, why, Timestamp::now());
        let back = Self::back_at(until);
        self.say(&format!(
            "  {} refused: {words} · back {back}",
            step.label()
        ));
    }

    fn agy_exhausted(&self, step: &Step, until: i64) {
        KeyRest::rest(
            &self.state(),
            *step,
            until,
            KeyRest::QUOTA_WHY,
            Timestamp::now(),
        );
        let back = Self::back_at(until);
        self.say(&format!("  {}: 0 % quota left · back {back}", step.label()));
    }

    fn opens_at(&self, steps: &[Step]) -> Option<i64> {
        Self::source_state(&self.state(), Timestamp::now()).earliest_until(steps)
    }

    fn room_on(&self, pools: &[Step]) -> Room {
        let tools = self.tools().to_path_buf();
        let lane = Lane::state_of(&self.ship.lane.env).to_string();
        let (step, why) = GateAsk::room_on_at(&tools, &lane, pools, &mut |line| {
            Ship::line_out(&tools, &self.ship.lane.tag, line, self.ship.loud);
        });
        Room { step, why }
    }

    fn week_full(&self) -> bool {
        usage::World::real(self.tools()).week_full(Timestamp::now().as_millisecond())
    }

    fn waits_for_room(&self, label: &str, back: Option<i64>, full: bool, why: &str) {
        if !why.is_empty() {
            GateAsk::log_wait(self.tools(), why);
        }
        let held = std::fs::read_to_string(self.state().join("gate-held.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<crate::reader::gateheld::GateHeld>(&text).ok())
            .and_then(|held| crate::reader::holds::iso(&held.goes_on))
            .map(Timestamp::as_second);
        let back = match (back, held) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let when = back.map_or("no refill time is known".to_string(), |until| {
            format!("the earliest refill is {}", Self::back_at(until))
        });
        let line = if full {
            format!("  {label} session: the Claude week is full: no session takes the subscription, it waits for the API credit or Antigravity ({when})")
        } else {
            format!("  {label} session: the usage gate has no room: the session waits for room or another source ({when})")
        };
        self.say(&line);
    }

    fn agy_missed(&self, step: &Step) -> u32 {
        KeyRest::missed(&self.state(), *step)
    }

    fn answered(&self, step: &Step) {
        if step.is_agy() {
            KeyRest::no_miss(&self.state(), *step);
        } else if KeyRest::clear(&self.state(), *step) {
            self.say(&format!("  {} answers again", step.label()));
        }
    }

    fn read_quota(&self, force: bool) -> Option<crate::reader::quota::Quota> {
        Some(crate::quota_read::QuotaRead::refresh(
            &self.state(),
            force,
            Timestamp::now(),
        ))
    }
}

impl Sessions for Real {
    fn claude(&self, answer: &str, label: &str, args: &[String], bin: &str) -> u64 {
        Self::end_with_parent();
        let (err, pid) = (format!("{answer}.err"), format!("{answer}.pid"));
        let credential = Some(bin)
            .filter(|bin| *bin == "api")
            .and_then(|_| self.credential(label));
        let gemini = if bin == "agy-key" {
            self.gemini_key()
        } else {
            String::new()
        };
        let mut live = self.ship.own_part(&["live", answer, label]);
        live.stdin(Stdio::piped()).stderr(std::io::stdout());
        if credential
            .as_ref()
            .is_some_and(|(name, ..)| *name == "ANTHROPIC_AUTH_TOKEN")
        {
            live.env("PRW_API_TOKEN", "1");
        }
        let mut live = match live.spawn() {
            Ok(live) => live,
            Err(why) => {
                Self::append(&err, &format!("live: {why}\n"));
                return 0;
            }
        };
        let on_agy = bin.starts_with("agy");
        let mut run = Command::new(match bin {
            "api" => Cli::Claude.word(),
            "agy-key" => Cli::Agy.word(),
            other => other,
        });
        run.args(args).current_dir(&self.dir).stdin(if on_agy {
            Stdio::null()
        } else {
            Stdio::inherit()
        });
        run.stdout(live.stdin.take().map_or_else(Stdio::null, Stdio::from));
        if bin == Cli::Agy.word() {
            for key in Cli::Agy.provider().info().unset_env {
                run.env_remove(key);
            }
        }
        if gemini.is_empty() {
            run.stderr(
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&err)
                    .map_or_else(|_| Stdio::null(), Stdio::from),
            );
        } else {
            run.stderr(Stdio::piped()).env("GEMINI_API_KEY", &gemini);
        }
        self.aim_env(&mut run, label, on_agy, credential);
        Signals::trap();
        let started = run.spawn();
        drop(run);
        let mut ram = 0;
        match started {
            Ok(mut claude) => {
                let _ = fs::write(&pid, format!("{}\n", claude.id()));
                let peak = (label == "build").then(RamPeak::start);
                let kept = claude.stderr.take().map(|stderr| {
                    let (to, key) = (PathBuf::from(&err), gemini.clone());
                    std::thread::spawn(move || Redact::copy(stderr, &to, &key))
                });
                let outside = Outside::wait(&mut claude);
                if let Some(outside) = outside {
                    Outside::end(&mut claude);
                    let _ = live.kill();
                    let _ = live.wait();
                    self.say(&outside.line(label, claude.id()));
                    let _ = fs::remove_file(&pid);
                    std::process::exit(outside.code());
                }
                ram = peak.map_or(0, RamPeak::finish);
                if let Some(kept) = kept {
                    let _ = kept.join();
                }
            }
            Err(why) => Self::append(&err, &format!("{bin}: {why}\n")),
        }
        Signals::release();
        let _ = live.wait();
        let _ = fs::remove_file(&pid);
        let lane = if self.ship.lane.env.is_empty() {
            "queue"
        } else {
            self.ship.lane.env.as_str()
        };
        let left = Leftovers::end(&self.dir, &format!("{lane} {label} session"), self.tools());
        if !left.is_empty() {
            self.say(&left);
        }
        let _ = TestSweep::run(self.tools(), &[self.dir.display().to_string()]);
        ram
    }

    fn agy_signed_in(&self, answer: &str, step: Step) -> bool {
        let sid = self.read(&format!("{answer}.sid"));
        let Ok(since) = fs::metadata(format!("{answer}.how")).and_then(|how| how.modified()) else {
            return false;
        };
        let conversation = sid.lines().next().unwrap_or("");
        let Some(log) = AgyLog::signed_in(&AgyLog::dir(&Self::home()), conversation, since) else {
            return false;
        };
        Switches::off_for_sign_in(&self.state(), step, Timestamp::now());
        self.say(&format!(
            "  {} ran on the Google sign-in, so it is off now (agy log {log})",
            step.label()
        ));
        true
    }

    fn agy_note(&self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-agy.md"))
            .unwrap_or_default()
            .replace("{WORD_TABLE}", Cli::word_table().trim_end())
    }

    fn agy_guard_dir(&self, answer: &str, reuse: &str, task: &str) -> String {
        let dir = if reuse.is_empty() {
            let stem = Path::new(answer)
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("stage");
            self.state()
                .join("agy-stages")
                .join(format!("{stem}-{}", std::process::id()))
        } else {
            PathBuf::from(reuse)
        };
        let agents = dir.join(".agents");
        let _ = fs::create_dir_all(&agents);
        let dir_str = dir.display().to_string();
        let _ = fs::write(
            agents.join("hooks.json"),
            Texts::agy_guard_hooks(&self.tools().display().to_string(), &dir_str),
        );
        let _ = fs::remove_file(dir.join(GIVEN_FILE));
        let task_path = dir.join(TASK_FILE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            if let Ok(mut file) = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&task_path)
            {
                let _ = file.write_all(task.as_bytes());
                let _ = fs::set_permissions(&task_path, fs::Permissions::from_mode(0o600));
            }
        }
        #[cfg(not(unix))]
        {
            let _ = fs::write(&task_path, task);
        }
        dir_str
    }

    fn agy_task_given(&self, dir: &str) -> bool {
        !dir.is_empty() && Path::new(dir).join(GIVEN_FILE).is_file()
    }

    fn agy_guard_drop(&self, dir: &str) {
        if !dir.is_empty() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    fn agy_catalog(&self) -> AgyCatalog {
        crate::reader::agy::cached(
            fs::read_to_string(self.state().join(crate::reader::agy::FILE))
                .ok()
                .as_deref(),
        )
    }

    fn credit_used_up(&self, next: &str) {
        if !Switches::used_up(&self.state(), Timestamp::now()) {
            return;
        }
        let line = &format!(
            "API credit used up: sessions run {next} until {}",
            Self::back_at(Timestamp::now().as_second() + 3600)
        );
        files::say(self.tools(), &format!("{}{line}", self.ship.lane.tag));
    }

    fn commit_of(&self, sha: &str) -> String {
        let dirs = [
            self.dir.clone(),
            self.ship.work.join(&self.ship.lane.fix),
            self.ship.work.join(&self.ship.lane.dev),
        ];
        self.commit_in(&dirs, sha)
    }

    fn cloud_start(&self, task: &str) -> CloudStart {
        let main = self.tools().parent().unwrap_or(self.tools()).to_path_buf();
        let on = self
            .ship
            .q
            .branch
            .run(&main, &["branch", "--show-current"], "");
        if on.stdout.trim() != "main" {
            return CloudStart::said("Not uploading: the main checkout is not on main");
        }
        CloudStart::run(
            &Self::bin(Cli::Claude.word()),
            task,
            &main,
            CLOUD_START_LIMIT,
        )
    }

    fn cloud_tip(&self, branch: &str) -> Option<(String, String)> {
        let (git, dir) = (&self.ship.q.branch, self.dir.clone());
        let found = git.run(
            &dir,
            &["ls-remote", "origin", &format!("refs/heads/{branch}")],
            "",
        );
        if !found.ok() || found.stdout.trim().is_empty() {
            return None;
        }
        if !git.run(&dir, &["fetch", "origin", branch], "").ok() {
            return None;
        }
        let tip = git.run(&dir, &["log", "-1", "--format=%P%x00%B", "FETCH_HEAD"], "");
        let (parent, message) = tip.stdout.split_once('\0')?;
        let parent = parent.split_whitespace().next().unwrap_or("").to_string();
        if message.trim().ends_with("READY") && !parent.is_empty() {
            git.run(&dir, &["branch", "-f", branch, &parent], "");
        }
        Some((parent, message.to_string()))
    }

    fn cloud_blocked(&self, why: &str) {
        files::say(
            self.tools(),
            &format!("{}  cloud blocked: {why}", self.ship.lane.tag),
        );
    }

    fn usage(&self, sids: &[String]) -> String {
        if sids.is_empty() {
            return "0.00 M units (0 replies)".to_string();
        }
        let asked: Vec<String> = ["--session".to_string()]
            .into_iter()
            .chain(sids.iter().cloned())
            .collect();
        usage::World::run(self.tools(), &asked)
            .map(|said| said.trim_end_matches('\n').to_string())
            .unwrap_or_default()
    }
}
