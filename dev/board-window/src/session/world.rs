// One session's world, read and written for real (it was runner/ts/sessionworld.mjs, with the waits of waitsworld.mjs, the
// login probe of loginworld.mjs and the key of apikey.mjs): the lane's settings (settingsline.rs), the answer files in
// sessions/, claude itself with its stream through `live` (cmds/livestream.rs, started as `prw-dev run live <answer> <label>`
// by this process, so the board's Watch finds claude and live under one parent), what it cost (cmds/usage), the holds
// (state/holds.json), the health check, state/login-failed, Antigravity's files, git in the session's folder. The queue.log
// line, the lane's names and the work folders are the shipping's world's (ship/world.rs).
//
// The API credit (the maintainer, 2026-10-21: "yes, do it now"): a session of a runner whose source is the API credit gets
// ANTHROPIC_API_KEY from the macOS keychain (item pr-watch-api-key) and runs on the Console credit, not on the subscription.
// A keychain that gives none (2026-11-22, the dev chat added it): the token of the `ant auth login` sign-in (`ant auth
// print-credentials --access-token`, which refreshes it; asked again for each session as it lasts about 8 hours) goes to claude as
// ANTHROPIC_AUTH_TOKEN, with no ANTHROPIC_API_KEY beside it. Neither giving one: the session starts on the subscription and
// one line says so. The key and the token are never logged, never written. When the credit is used up its switch stays on: sessions run on the subscription for an hour, then try it again; a paid session ends the rest. An Antigravity session gets no input; it gets the Gemini key (keychain item prw-gemini-api-key) in its own environment as GEMINI_API_KEY, and a line of its stderr that holds the key is cut to ***.
use super::agylog::AgyLog;
use super::chain::Chain;
use super::company::Company;
use super::ends::Ends;
use super::flags::Flags;
use super::keychain::Keychain;
use super::masters::Masters;
use super::pool::Pool;
use super::quota::Quota;
use super::redact::Redact;
use super::settingsline::SettingsLine;
use super::texts::Texts;
use super::{Session, Settings, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::object;
use crate::cmds::switches::Switches;
use crate::cmds::testsweep::TestSweep;
use crate::cmds::{files, healthcheck, usage};
use crate::control::{
    builder::LaneBuilder,
    holds::{Holds, ALL},
    id_of,
    start::STOPPED,
};
use crate::loops::gate::GateAsk;
use crate::progress::lines::Lines;
use crate::reader::agy::AgyCatalog;
use crate::reader::doctors::LANES;
use crate::reader::record;
use crate::reader::settings::{job, lane, Source, JOBS, LANES as LANES_OF};
use crate::reader::sources::{EqualRow, Orders, Step};
use crate::reader::when::When;
use crate::ship::lane::Lane;
use crate::ship::leftovers::Leftovers;
use crate::ship::macwait::{Hold, MacWait};
use crate::ship::process::Process;
use crate::ship::world::Real as Ship;
use crate::ship::World as Shipping;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const PROBE_LIMIT: Duration = Duration::from_secs(90); // what the login probe has to answer
const BIN_DIRS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]; // fixed folders, never the PATH

/// The real world of one session in `dir`. One that holds a lock (a rebase in a push holds the ship lock) finishes first: its
/// runner's own Pause neither ends nor holds it, so the other runner's push never waits on it; the top Pause does
pub struct Real {
    pub ship: Ship,
    dir: PathBuf,
    pauses: String,
    held: String,
    started: String,
    tmux: String,
    gemini: Option<String>,
}

impl Real {
    fn home() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
    }

    /// A program's full path among the fixed folders, else its name
    fn bin(name: &str) -> PathBuf {
        let home = Self::home().join(".local/bin");
        let dirs = BIN_DIRS.iter().map(PathBuf::from).chain([home]);
        dirs.map(|dir| dir.join(name))
            .find(|path| path.exists())
            .unwrap_or_else(|| PathBuf::from(name))
    }

    /// The runner's tmux session, by its lane ("" for a lane that is no runner's)
    fn tmux_named(lane: &Lane) -> String {
        let state = if lane.env.is_empty() {
            "queue"
        } else {
            lane.env.as_str()
        };
        LANES
            .iter()
            .find(|l| l.1 == state)
            .map_or("".to_string(), |l| LaneBuilder::tmux(l.4, lane.builder))
    }

    /// The Gemini API key, asked from the keychain until it gives one, then kept for this session; "" when it gave none
    fn gemini_key(&mut self) -> &str {
        if self.gemini.is_none() {
            self.gemini = Some(Keychain::read(Keychain::GEMINI_KEY)).filter(|key| !key.is_empty());
        }
        self.gemini.as_deref().unwrap_or("")
    }

    /// The loop that started this session is gone, or this process has no parent left: it ends too, and starts no claude.
    /// PRW_SESSION_LOOP is the loop's pid: node's hand-over stands between the loop and this process, and stays when the loop ends.
    /// A session a command runs in its own process (a replay's clash in a ship) ends that command with it
    fn end_with_parent() {
        let the_loop = std::env::var("PRW_SESSION_LOOP")
            .ok()
            .and_then(|pid| pid.parse::<i32>().ok())
            .filter(|pid| *pid > 1);
        // SAFETY: getppid reads this process's parent id and cannot fail
        if the_loop.is_some_and(|pid| !files::alive(pid)) || unsafe { libc::getppid() } == 1 {
            std::process::exit(1);
        }
    }

    /// PR Watch's own state folder, as the installed app's settings name it (state_dir, its ~ the home; none named: the app's own).
    /// Twin of `appStateDir` in runner/ts/world.mjs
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

    /// The world of this tools folder for a session in `dir`: the lane from LANE, BUILDER and WHO, the lock its caller holds from
    /// the flags, else from HELD
    pub fn at(tools: &Path, dir: &Path, flags: Flags) -> Real {
        let mut ship = Ship::at(tools, "");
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
            gemini: None,
        }
    }

    fn tools(&self) -> &Path {
        &self.ship.q.tools
    }

    fn state(&self) -> PathBuf {
        DevHome::of(self.tools()).join("state")
    }

    /// The settings tool's words for a job's own key, or this lane's, then `more`
    fn asked(&self, stage: &str, more: &[&str]) -> Vec<String> {
        let whose = if JOBS.iter().any(|(key, ..)| *key == stage) {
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

    /// When a wait ends, as the log says it: "at 18:41" today, "Fri 6 Nov 18:41" on another day
    fn back_at(until: i64) -> String {
        let now = Timestamp::now();
        When::ends(
            Timestamp::from_second(until).unwrap_or(now),
            now,
            &TimeZone::system(),
            "at ",
        )
    }

    /// A message to the dev chat; one not reached is left at that
    fn tell(&self, text: &str) {
        let _ = self.ship.tell_dev(text);
    }

    /// A task as its session reads it: this clone's tools, state and work folders in it (texts.rs's `Texts::fill`)
    pub fn fill(&self, text: &str) -> String {
        self.ship.filled(text)
    }

    fn append(path: &str, text: &str) {
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(text.as_bytes());
        }
    }

    /// The access token of the maintainer's `ant auth login`, "" when ant gave none (not installed, not signed in). ant refreshes
    /// an expired token itself, so each session asks again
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

    /// The credential for a session on the API credit, as the variable claude reads it, and the queue.log line that says where
    /// it runs: the keychain's key (ANTHROPIC_API_KEY), else the ant sign-in's token (ANTHROPIC_AUTH_TOKEN); none: the subscription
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

    /// The full sha of commit `sha` in `dirs`: itself when it is one in the first; a folder's HEAD when only that starts with
    /// its first 9 characters; "" when it is no commit (a made-up sha: git cat-file fails)
    fn commit_in(&self, dirs: &[PathBuf], sha: &str) -> String {
        let git = |dir: &Path, args: &[&str]| {
            Some(self.ship.q.branch.run(dir, args, ""))
                .filter(|ran| ran.ok())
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
}

impl World for Real {
    fn stopped(&mut self) -> String {
        fs::read_to_string(self.state().join(STOPPED)).unwrap_or_default()
    }

    /// The top Pause or the lane's own, read as they are: a Stop on top never hides one
    fn paused(&mut self) -> bool {
        let paused = Holds::read(&self.state()).paused;
        paused.contains_key(ALL)
            || (!self.pauses.is_empty() && paused.contains_key(&id_of(&self.pauses)))
    }

    fn came(&mut self, stop: &str) -> bool {
        let state = self.state();
        match stop {
            "" => false,
            STOPPED => state.join(STOPPED).is_file(),
            // this runner's own restart: each builder ends at its own mark, though the other cleared the shared stop
            _ if !self.tmux.is_empty()
                && state.join(format!(".restart-{}", self.tmux)).is_file() =>
            {
                true
            }
            lane => {
                Holds::read(&state)
                    .held(state.join(STOPPED).exists(), lane)
                    .held
                    == "stopped"
            }
        }
    }

    fn item_parked(&mut self, item: &str) -> bool {
        !item.is_empty()
            && self
                .ship
                .q
                .find(&self.ship.lane.folder, item, "parked", true)
                .is_some()
    }

    fn waiting(&mut self, why: &str) {
        if !self.pauses.is_empty() {
            Holds::set_wait(&self.state(), &id_of(&self.pauses), why); // a loop has no lane
        }
    }

    /// Green when health.json is younger than 90 s, else it checks now
    fn red(&mut self) -> Option<String> {
        let health = healthcheck::look(self.tools(), Some(90.0));
        (!health.green).then(|| healthcheck::health_line(&health))
    }

    fn login_read(&mut self) -> String {
        fs::read_to_string(self.state().join("login-failed")).unwrap_or_default()
    }

    fn login_write(&mut self, text: &str) {
        let _ = fs::write(self.state().join("login-failed"), text);
    }

    fn login_clear(&mut self) {
        let _ = fs::remove_file(self.state().join("login-failed"));
    }

    fn seconds(&mut self) -> i64 {
        Timestamp::now().as_second()
    }

    fn clock(&mut self) -> String {
        Lines::hm(Timestamp::now())
    }

    /// One `claude -p "Say ok"` on the cheapest model (haiku, low effort, no tools)
    fn probe(&mut self) -> bool {
        let mut claude = Command::new(Self::bin("claude"));
        claude.args([
            "-p", "Say ok", "--model", "haiku", "--effort", "low", "--tools", "",
        ]);
        let Ok(Some(ran)) = Process::output_within(&mut claude, PROBE_LIMIT) else {
            return false;
        };
        let (out, err) = (
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr),
        );
        ran.status.success() && !out.trim().is_empty() && !Ends::login_end(&out, &err)
    }

    fn mac_holds(&mut self, h: &mut Hold) -> bool {
        MacWait::holds(&mut self.ship, h, "  ")
    }

    fn say(&mut self, line: &str) {
        Shipping::say(&mut self.ship, line);
    }

    fn sleep(&mut self, seconds: u64) {
        Self::end_with_parent();
        std::thread::sleep(Duration::from_secs(seconds));
        Self::end_with_parent();
    }

    fn charter(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/charter.md")).unwrap_or_default()
    }

    fn lane(&mut self) -> String {
        self.ship.lane.env.clone()
    }

    fn pauses(&mut self) -> String {
        self.pauses.clone()
    }

    fn held(&mut self) -> String {
        self.held.clone()
    }

    fn guard(&mut self) -> String {
        Texts::guard_settings(&self.tools().display().to_string())
    }

    /// The MCP servers in the user's ~/.claude.json (none when none or unreadable), but the SonarQube one
    fn mcp(&mut self) -> String {
        let file = Self::home().join(".claude.json");
        let json: Option<Value> = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        Session::mcp_without(json.as_ref().map(|json| &json["mcpServers"]))
    }

    fn now(&mut self) -> Timestamp {
        Timestamp::now()
    }

    fn settings(&mut self, stage: &str, size: &str) -> Settings {
        let mut more = vec![];
        if !JOBS.iter().any(|(key, ..)| *key == stage) {
            more.extend(["--stage", stage]);
            if !size.is_empty() {
                more.extend(["--size", size]);
            }
        }
        more.push("--says-default");
        Settings::of(&SettingsLine::at(self.tools(), &self.asked(stage, &more)))
    }

    fn answer_file(&mut self, label: &str) -> String {
        Self::end_with_parent(); // before a start leaves its first file
        let sessions = DevHome::of(self.tools()).join("sessions");
        let _ = fs::create_dir_all(&sessions);
        sessions
            .join(format!(
                "{}-{label}.txt",
                jiff::Zoned::now().strftime("%Y%m%d-%H%M%S")
            ))
            .display()
            .to_string()
    }

    /// This process failing after this: its caller does not run the session again
    fn started(&mut self, answer: &str) {
        if !self.started.is_empty() {
            let _ = fs::write(&self.started, format!("{answer}\n"));
        }
    }

    fn write(&mut self, path: &str, text: &str) {
        let _ = fs::write(path, text);
    }

    fn read(&mut self, path: &str) -> String {
        fs::read(path)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default()
    }

    /// claude <args> in the folder, its stdout into live, its stderr added to <answer>.err, its pid in <answer>.pid while it
    /// runs (the dev board's Pause and Stop end it by that pid); WHO: who a lock its commands hold names (a doctor's push).
    /// Its environment is a loop's own: no tools folder, no lock and no loop's pid of this process's caller in it
    fn claude(&mut self, answer: &str, label: &str, args: &[String], bin: &str) {
        Self::end_with_parent();
        let (err, pid) = (format!("{answer}.err"), format!("{answer}.pid"));
        let credential = Some(bin)
            .filter(|bin| *bin == "api")
            .and_then(|_| self.credential(label));
        let gemini = if bin == "agy" {
            self.gemini_key().to_string()
        } else {
            String::new()
        };
        let mut live = self.ship.own_part(&["live", answer, label]);
        live.stdin(Stdio::piped()).stderr(std::io::stdout()); // its errors on the tmux pane, as from bash
        if credential
            .as_ref()
            .is_some_and(|(name, ..)| *name == "ANTHROPIC_AUTH_TOKEN")
        {
            live.env("PRW_API_TOKEN", "1"); // claude names no key source for a token: live counts its cost all the same
        }
        let mut live = match live.spawn() {
            Ok(live) => live,
            Err(why) => return Self::append(&err, &format!("live: {why}\n")),
        };
        let mut run = Command::new(if bin == "api" { "claude" } else { bin }); // the API credit is claude with a key
        run.args(args)
            .current_dir(&self.dir)
            .stdin(if bin == "agy" {
                Stdio::null()
            } else {
                Stdio::inherit()
            });
        run.stdout(live.stdin.take().map_or_else(Stdio::null, Stdio::from));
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
        run.env("CARGO_INCREMENTAL", "0")
            .env("WHO", &self.ship.lane.who)
            .env("QUEUE_NO_FOLD", "1"); // a runner's session adds with no fold question
        run.env_remove("PR_WATCH_TOOLS")
            .env_remove("HELD")
            .env_remove("PRW_SESSION_LOOP");
        if let Some((name, value)) = credential {
            run.env_remove("ANTHROPIC_API_KEY")
                .env_remove("ANTHROPIC_AUTH_TOKEN")
                .env(name, value); // one credential, never two
        }
        let started = run.spawn();
        drop(run); // claude has its own end of the pipe: live reads to its end
        match started {
            Ok(mut claude) => {
                let _ = fs::write(&pid, format!("{}\n", claude.id()));
                let kept = claude.stderr.take().map(|stderr| {
                    let (to, key) = (PathBuf::from(&err), gemini.clone());
                    std::thread::spawn(move || Redact::copy(stderr, &to, &key))
                });
                let _ = claude.wait();
                if let Some(kept) = kept {
                    let _ = kept.join();
                }
            }
            Err(why) => Self::append(&err, &format!("{bin}: {why}\n")),
        }
        let _ = live.wait();
        let _ = fs::remove_file(&pid);
        let lane = if self.ship.lane.env.is_empty() {
            "queue"
        } else {
            self.ship.lane.env.as_str()
        };
        let left = Leftovers::end(&self.dir, &format!("{lane} {label} session"), self.tools()); // what it started and left running
        if !left.is_empty() {
            self.say(&left);
        }
        let _ = TestSweep::run(self.tools(), &[self.dir.display().to_string()]);
        // and what its killed tests left in the temp folder
    }

    fn order(&mut self, stage: &str) -> Vec<Step> {
        Orders::read(&self.state())
            .0
            .of(Chain::stage(stage))
            .to_vec()
    }

    fn excluded(&mut self) -> BTreeMap<String, Vec<String>> {
        Orders::read(&self.state()).0.excluded
    }

    fn equal(&mut self) -> Vec<EqualRow> {
        Orders::read(&self.state()).0.equal
    }

    /// The pick of the job, or of this lane; one that cannot be read is Order
    fn pick(&mut self, stage: &str) -> Source {
        let all = object(&self.state().join("sessions.json"));
        if JOBS.iter().any(|(key, ..)| *key == stage) {
            return job(&all, stage).source.unwrap_or_default();
        }
        let (key, id) = LANES_OF
            .iter()
            .find(|(key, _)| *key == self.ship.lane.env)
            .copied()
            .unwrap_or(LANES_OF[0]);
        lane(&record(all.get(id).or_else(|| all.get(key))), id)
            .source
            .unwrap_or_default()
    }

    fn masters(&mut self) -> Masters {
        Masters::of(&self.state())
    }

    /// The credit when its switch is on and its hour has passed, a pool when its switch is on and its wait is over
    fn ready(&mut self, step: &Step) -> bool {
        Chain::ready(step, &self.state(), Timestamp::now())
    }

    fn agy_key(&mut self) -> bool {
        !self.gemini_key().is_empty()
    }

    fn agy_signed_in(&mut self, answer: &str) -> bool {
        let sid = self.read(&format!("{answer}.sid"));
        let Ok(since) = fs::metadata(format!("{answer}.how")).and_then(|how| how.modified()) else {
            return false;
        };
        let conversation = sid.lines().next().unwrap_or("");
        let Some(log) = AgyLog::signed_in(&AgyLog::dir(&Self::home()), conversation, since) else {
            return false;
        };
        let _ = Switches::antigravity(self.tools(), &["off".to_string()]);
        let said = "Antigravity ran on the Google sign-in, so it is off now";
        self.say(&format!("  {said} (agy log {log})"));
        self.tell(&format!("{said}. Its log is {log}."));
        true
    }

    fn company(&mut self, text: &str) -> bool {
        Company::read(&Self::home()).names(text)
    }

    fn agy_note(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-agy.md")).unwrap_or_default()
    }

    fn agy_catalog(&mut self) -> AgyCatalog {
        crate::reader::agy::cached(
            fs::read_to_string(self.state().join(crate::reader::agy::FILE))
                .ok()
                .as_deref(),
        )
    }

    /// Its pool rests until then, every runner; said once to the dev chat, by the one that began it
    fn agy_refused(&mut self, words: &str, until: i64, pool: Pool, left: Option<u8>) {
        let first = pool.rest(&self.state(), until, Timestamp::now());
        let (name, back) = (pool.name(), Self::back_at(until));
        let at = left
            .map(|left| format!(" at {left} % left"))
            .unwrap_or_default();
        self.say(&format!("  {name} refused{at}: {words} · back {back}"));
        if first {
            self.tell(&format!("{name} refused: back to it {back}"));
        }
    }

    /// The pool's quota, from a read made now unless the last is under a minute old (quota_read.rs)
    fn week_full(&mut self) -> bool {
        let line = fs::read_to_string(self.state().join(".progress-usage"))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        line.and_then(|line| line["Ok"]["week"].as_f64())
            .is_some_and(|week| week >= 100.0)
    }

    fn agy_quota(&mut self, pool: Pool) -> Option<Quota> {
        let key = self.gemini_key().to_string();
        crate::quota_read::QuotaRead::read_live(self.tools(), &key);
        Quota::of(
            &fs::read_to_string(self.state().join(".progress-quota.json")).unwrap_or_default(),
            pool,
            Timestamp::now(),
        )
    }

    /// It rests until the limit's refill, like a refusal; the line says the percent
    fn agy_skipped(&mut self, pool: Pool, q: &Quota) {
        if pool.rest(&self.state(), q.until, Timestamp::now()) {
            self.say(&format!(
                "  {} skipped: {} % of {} left · back {}",
                pool.name(),
                q.percent,
                q.of,
                Self::back_at(q.until)
            ));
        }
    }

    fn agy_until(&mut self, pool: Pool) -> Option<i64> {
        pool.waits_until(&self.state(), Timestamp::now())
    }

    /// The usage gate's answer for this lane, with no claim left (loops/gate.rs); its own lines go to queue.log
    fn no_room(&mut self) -> bool {
        let tools = self.tools().to_path_buf();
        let lane = Lane::state_of(&self.ship.lane.env).to_string();
        !GateAsk::has_room_at(&tools, &lane, &mut |line| {
            Shipping::say(&mut self.ship, line)
        })
    }

    fn waits_for_room(&mut self, back: Option<i64>) {
        let when = back.map_or("no refill time is known".to_string(), |until| {
            format!("the earliest refill is {}", Self::back_at(until))
        });
        self.say(&format!("  the Claude week has no room: no session takes the subscription, it waits for the API credit or Antigravity ({when})"));
    }

    fn agy_missed(&mut self, pool: Pool) -> u32 {
        pool.missed(&self.state())
    }

    fn agy_ok(&mut self, pool: Pool) {
        pool.no_miss(&self.state());
    }

    /// Said once: only the first runner to find the credit gone tells it; a runner not on the credit leaves it alone
    fn credit_used_up(&mut self, next: &str) {
        if !Switches::used_up(&self.state(), Timestamp::now()) {
            return;
        }
        let line = &format!(
            "API credit used up: sessions run {next} until {}",
            Self::back_at(Timestamp::now().as_second() + 3600)
        );
        files::say(self.tools(), &format!("{}{line}", self.ship.lane.tag));
        self.tell(line);
    }

    fn commit_of(&mut self, sha: &str) -> String {
        let dirs = [
            self.dir.clone(),
            self.ship.work.join(&self.ship.lane.fix),
            self.ship.work.join(&self.ship.lane.dev),
        ];
        self.commit_in(&dirs, sha)
    }

    fn usage(&mut self, sids: &[String]) -> String {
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

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
