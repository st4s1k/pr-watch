// One session's world, read and written for real (it was runner/ts/sessionworld.mjs, with the waits of waitsworld.mjs, the
// login probe of loginworld.mjs and the key of apikey.mjs): the lane's settings (settingsline.rs), the answer files in
// sessions/, claude itself with its stream through `live` (cmds/livestream.rs, started as `prw-dev run live <answer> <label>`
// by this process, so the board's Watch finds claude and live under one parent), what it cost (cmds/usage), the holds
// (state/holds.json), the health check, state/login-failed, Antigravity's files, git in the session's folder. The queue.log
// line, the lane's names and the work folders are the shipping's world's (ship/world.rs).
//
// The API credit (the maintainer, 2026-10-21: "yes, do it now"): a session of a runner whose source is the API credit gets
// ANTHROPIC_API_KEY from the macOS keychain (item pr-watch-api-key) and runs on the Console credit, not on the subscription.
// A keychain read that fails or comes back empty: the session starts on the subscription and one line says so. The key is
// never logged, never written. An Antigravity session gets no input and no key.
use super::agy::{self, pool_name, quota_of, Pool, Quota};
use super::ends::login_end;
use super::{fill_prompt, guard_settings, mcp_without, settings_of, settingsline, tell, Settings, World};
use crate::cmds::switches::Switches;
use crate::cmds::testsweep::TestSweep;
use crate::cmds::{files, healthcheck, usage};
use crate::control::{builder::LaneBuilder, holds::{Holds, ALL}, id_of, start::STOPPED};
use crate::devchat::NAME as DEV_CHAT;
use crate::progress::lines::hm;
use crate::reader::agy::AgyCatalog;
use crate::reader::doctors::LANES;
use crate::reader::settings::JOBS;
use crate::reader::when::When;
use crate::ship::macwait::{Hold, MacWait};
use crate::ship::process::Process;
use crate::ship::world::Real as Ship;
use crate::ship::lane::Lane;
use crate::ship::leftovers::Leftovers;
use crate::ship::World as Shipping;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const PROBE_LIMIT: Duration = Duration::from_secs(90); // what the login probe has to answer
const BIN_DIRS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]; // fixed folders, never the PATH

/// What the caller's flags say of this world: another queue.log tag than the lane's (the watchdog's), another runner whose
/// Pause holds it (none: ""), the file that gets each answer file's path, another name in a lock (the watchdog's doctor: a
/// lock its push holds says "a doctor"), and the lock a caller in this process holds (a replay under the ship lock; none: HELD's)
#[derive(Default, Clone)]
pub struct Flags {
    pub tag: Option<String>,
    pub pauses: Option<String>,
    pub started: String,
    pub who: Option<String>,
    pub held: Option<String>,
}

/// The real world of one session in `dir`. One that holds a lock (a rebase in a push holds the ship lock) finishes first: its
/// runner's own Pause neither ends nor holds it, so the other runner's push never waits on it; the top Pause does
pub struct Real {
    pub ship: Ship,
    dir: PathBuf,
    pauses: String,
    held: String,
    started: String,
    tmux: String,
}

/// A program's full path among the fixed folders, else its name
fn bin(name: &str) -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin");
    let dirs = BIN_DIRS.iter().map(PathBuf::from).chain([home]);
    dirs.map(|dir| dir.join(name)).find(|path| path.exists()).unwrap_or_else(|| PathBuf::from(name))
}

/// The runner's tmux session, by its lane ("" for a lane that is no runner's)
fn tmux_named(lane: &Lane) -> String {
    let state = if lane.env.is_empty() { "queue" } else { lane.env.as_str() };
    LANES.iter().find(|l| l.1 == state).map_or("".to_string(), |l| LaneBuilder::tmux(l.4, lane.builder))
}

/// The key of the API credit from the keychain, "" when it gave none
fn from_keychain() -> String {
    let user = std::env::var("USER").unwrap_or_default();
    let ran = Command::new("security").args(["find-generic-password", "-s", "pr-watch-api-key", "-a", &user, "-w"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    ran.ok().filter(|out| out.status.success()).map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string()).unwrap_or_default()
}

/// The loop that started this session is gone, or this process has no parent left: it ends too, and starts no claude.
/// PRW_SESSION_LOOP is the loop's pid: node's hand-over stands between the loop and this process, and stays when the loop ends.
/// A session a command runs in its own process (a replay's clash in a ship) ends that command with it
fn end_with_parent() {
    let the_loop = std::env::var("PRW_SESSION_LOOP").ok().and_then(|pid| pid.parse::<i32>().ok()).filter(|pid| *pid > 1);
    // SAFETY: getppid reads this process's parent id and cannot fail
    if the_loop.is_some_and(|pid| !files::alive(pid)) || unsafe { libc::getppid() } == 1 {
        std::process::exit(1);
    }
}

/// PR Watch's own state folder, as the installed app's settings name it (state_dir, its ~ the home; none named: the app's own).
/// Twin of `appStateDir` in runner/ts/world.mjs
pub fn app_state_dir(home: &Path) -> PathBuf {
    let app = home.join("Library/Application Support/PR Watch");
    let config: Option<Value> = fs::read_to_string(app.join("config.json")).ok().and_then(|text| serde_json::from_str(&text).ok());
    match config.as_ref().and_then(|config| config["state_dir"].as_str()).filter(|named| !named.is_empty()) {
        Some("~") => home.to_path_buf(),
        Some(named) => named.strip_prefix("~/").map_or_else(|| PathBuf::from(named), |rest| home.join(rest)),
        None => app.join("state"),
    }
}

/// `text` with the folders of the ship's clone in it: a session's task, a ship's fix prompt
pub fn filled(ship: &Ship, text: &str) -> String {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    fill_prompt(text, &ship.q.tools, &app_state_dir(&home), &ship.work, &ship.q.branch.repo)
}

/// A message to the dev chat (tell.rs), the run in the tools' state folder: why it was not sent, none when it was
pub fn tell_dev(ship: &Ship, text: &str) -> Option<String> {
    tell::tell(DEV_CHAT, text, &ship.q.tools.join("state"), &files::claude_dir().join("sessions"), &ship.q.branch.repo)
}

impl Real {
    /// The world of this tools folder for a session in `dir`: the lane from LANE, BUILDER and WHO, the lock its caller holds from
    /// the flags, else from HELD
    pub fn at(tools: &Path, dir: &Path, flags: Flags) -> Real {
        let mut ship = Ship::at(tools, "");
        let tmux = tmux_named(&ship.lane);
        if let Some(tag) = flags.tag {
            ship.lane.tag = tag;
        }
        if let Some(who) = flags.who {
            ship.lane.who = who;
        }
        let held = flags.held.unwrap_or_else(|| std::env::var("HELD").unwrap_or_default());
        let own = if matches!(ship.lane.env.as_str(), "bugs" | "testfix" | "tools" | "refactor") { ship.lane.env.clone() } else { "queue".to_string() };
        let pauses = if held.is_empty() { flags.pauses.unwrap_or(own) } else { String::new() };
        Real { ship, dir: dir.to_path_buf(), pauses, held, started: flags.started, tmux }
    }

    fn tools(&self) -> &Path {
        &self.ship.q.tools
    }

    fn state(&self) -> PathBuf {
        self.tools().join("state")
    }

    /// The settings tool's words for a job's own key, or this lane's, then `more`
    fn asked(&self, stage: &str, more: &[&str]) -> Vec<String> {
        let whose = if JOBS.iter().any(|(key, ..)| *key == stage) { vec!["--job", stage] } else { vec![self.ship.lane.env.as_str()] };
        whose.into_iter().chain(more.iter().copied()).map(String::from).collect()
    }

    /// When a wait ends, as the log says it: "at 18:41" today, "Fri 6 Nov 18:41" on another day
    fn back_at(until: i64) -> String {
        let now = Timestamp::now();
        When::ends(Timestamp::from_second(until).unwrap_or(now), now, &TimeZone::system(), "at ")
    }

    /// A message to the dev chat; one not reached is left at that
    fn tell(&self, text: &str) {
        let _ = tell_dev(&self.ship, text);
    }

    /// A task as its session reads it: this clone's tools, state and work folders in it (texts.rs's `fill_prompt`)
    pub fn fill(&self, text: &str) -> String {
        filled(&self.ship, text)
    }

    fn append(path: &str, text: &str) {
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(text.as_bytes());
        }
    }

    /// The key for a session on the API credit, and the queue.log line that says where it runs (none on another source)
    fn api_key(&self, label: &str) -> Option<String> {
        if settingsline::at(self.tools(), &self.asked(label, &["--source"]), Pool::Claude) != "api" {
            return None;
        }
        let key = from_keychain();
        let line = if key.is_empty() { "api key on, but the keychain gave none: session starts on the subscription" } else { "session on the API credit" };
        files::say(self.tools(), &format!("{}{line} ({label})", self.ship.lane.tag));
        Some(key).filter(|key| !key.is_empty())
    }

    /// The full sha of commit `sha` in `dirs`: itself when it is one in the first; a folder's HEAD when only that starts with
    /// its first 9 characters; "" when it is no commit (a made-up sha: git cat-file fails)
    fn commit_in(&self, dirs: &[PathBuf], sha: &str) -> String {
        let git = |dir: &Path, args: &[&str]| Some(self.ship.q.branch.run(dir, args, "")).filter(|ran| ran.ok()).map(|ran| ran.stdout.trim().to_string()).unwrap_or_default();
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
        dirs.iter().map(|dir| git(dir, &["rev-parse", "HEAD"])).find(|head| head.starts_with(&start)).unwrap_or_default()
    }
}

impl World for Real {
    fn stopped(&mut self) -> String {
        fs::read_to_string(self.state().join(STOPPED)).unwrap_or_default()
    }

    /// The top Pause or the lane's own, read as they are: a Stop on top never hides one
    fn paused(&mut self) -> bool {
        let paused = Holds::read(&self.state()).paused;
        paused.contains_key(ALL) || (!self.pauses.is_empty() && paused.contains_key(&id_of(&self.pauses)))
    }

    fn came(&mut self, stop: &str) -> bool {
        let state = self.state();
        match stop {
            "" => false,
            STOPPED => state.join(STOPPED).is_file(),
            // this runner's own restart: each builder ends at its own mark, though the other cleared the shared stop
            _ if !self.tmux.is_empty() && state.join(format!(".restart-{}", self.tmux)).is_file() => true,
            lane => Holds::read(&state).held(state.join(STOPPED).exists(), lane).held == "stopped",
        }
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
        hm(Timestamp::now())
    }

    /// One `claude -p "Say ok"` on the cheapest model (haiku, low effort, no tools)
    fn probe(&mut self) -> bool {
        let mut claude = Command::new(bin("claude"));
        claude.args(["-p", "Say ok", "--model", "haiku", "--effort", "low", "--tools", ""]);
        let Ok(Some(ran)) = Process::output_within(&mut claude, PROBE_LIMIT) else { return false };
        let (out, err) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        ran.status.success() && !out.trim().is_empty() && !login_end(&out, &err)
    }

    fn mac_holds(&mut self, h: &mut Hold) -> bool {
        MacWait::holds(&mut self.ship, h, "  ")
    }

    fn say(&mut self, line: &str) {
        Shipping::say(&mut self.ship, line);
    }

    fn sleep(&mut self, seconds: u64) {
        end_with_parent();
        std::thread::sleep(Duration::from_secs(seconds));
        end_with_parent();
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
        guard_settings(&self.tools().display().to_string())
    }

    /// The MCP servers in the user's ~/.claude.json (none when none or unreadable), but the SonarQube one
    fn mcp(&mut self) -> String {
        let file = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude.json");
        let json: Option<Value> = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok());
        mcp_without(json.as_ref().map(|json| &json["mcpServers"]))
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
        settings_of(&settingsline::at(self.tools(), &self.asked(stage, &more), Pool::Claude))
    }

    fn answer_file(&mut self, label: &str) -> String {
        end_with_parent(); // before a start leaves its first file
        let sessions = self.tools().join("sessions");
        let _ = fs::create_dir_all(&sessions);
        sessions.join(format!("{}-{label}.txt", jiff::Zoned::now().strftime("%Y%m%d-%H%M%S"))).display().to_string()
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
        fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default()
    }

    /// claude <args> in the folder, its stdout into live, its stderr added to <answer>.err, its pid in <answer>.pid while it
    /// runs (the dev board's Pause and Stop end it by that pid); WHO: who a lock its commands hold names (a doctor's push).
    /// Its environment is a loop's own: no tools folder, no lock and no loop's pid of this process's caller in it
    fn claude(&mut self, answer: &str, label: &str, args: &[String], bin: &str) {
        end_with_parent();
        let (err, pid) = (format!("{answer}.err"), format!("{answer}.pid"));
        let mut live = self.ship.own_part(&["live", answer, label]);
        live.stdin(Stdio::piped()).stderr(std::io::stdout()); // its errors on the tmux pane, as from bash
        let mut live = match live.spawn() {
            Ok(live) => live,
            Err(why) => return Self::append(&err, &format!("live: {why}\n")),
        };
        let mut run = Command::new(bin);
        run.args(args).current_dir(&self.dir).stdin(if bin == "agy" { Stdio::null() } else { Stdio::inherit() });
        run.stdout(live.stdin.take().map_or_else(Stdio::null, Stdio::from));
        run.stderr(fs::OpenOptions::new().create(true).append(true).open(&err).map_or_else(|_| Stdio::null(), Stdio::from));
        run.env("CARGO_INCREMENTAL", "0").env("WHO", &self.ship.lane.who).env("QUEUE_NO_FOLD", "1"); // a runner's session adds with no fold question
        run.env_remove("PR_WATCH_TOOLS").env_remove("HELD").env_remove("PRW_SESSION_LOOP");
        if let Some(key) = Some(bin).filter(|bin| *bin != "agy").and_then(|_| self.api_key(label)) {
            run.env("ANTHROPIC_API_KEY", key);
        }
        let started = run.spawn();
        drop(run); // claude has its own end of the pipe: live reads to its end
        match started {
            Ok(mut claude) => {
                let _ = fs::write(&pid, format!("{}\n", claude.id()));
                let _ = claude.wait();
            }
            Err(why) => Self::append(&err, &format!("{bin}: {why}\n")),
        }
        let _ = live.wait();
        let _ = fs::remove_file(&pid);
        let lane = if self.ship.lane.env.is_empty() { "queue" } else { self.ship.lane.env.as_str() };
        let left = Leftovers::end(&self.dir, &format!("{lane} {label} session"), self.tools()); // what it started and left running
        if !left.is_empty() {
            self.say(&left);
        }
        let _ = TestSweep::run(self.tools(), &[self.dir.display().to_string()]); // and what its killed tests left in the temp folder
    }

    fn source(&mut self, pool: Pool, stage: &str) -> String {
        settingsline::at(self.tools(), &self.asked(stage, &["--source"]), pool)
    }

    fn agy_note(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-agy.md")).unwrap_or_default()
    }

    fn agy_catalog(&mut self) -> AgyCatalog {
        crate::reader::agy::cached(fs::read_to_string(self.state().join(crate::reader::agy::FILE)).ok().as_deref())
    }

    /// Its pool rests until then, every runner; said once to the dev chat, by the one that began it
    fn agy_refused(&mut self, words: &str, until: i64, pool: Pool, left: Option<u8>) {
        let first = agy::rest(&self.state(), until, Timestamp::now(), pool);
        let (name, back) = (pool_name(pool), Self::back_at(until));
        let at = left.map(|left| format!(" at {left} % left")).unwrap_or_default();
        self.say(&format!("  {name} refused{at}: {words} · back {back}"));
        if first {
            self.tell(&format!("{name} refused: back to it {back}"));
        }
    }

    fn agy_quota(&mut self, pool: Pool) -> Option<Quota> {
        quota_of(&fs::read_to_string(self.state().join(".progress-quota.json")).unwrap_or_default(), pool, Timestamp::now())
    }

    /// It rests until the limit's refill, like a refusal; the line says the percent
    fn agy_skipped(&mut self, pool: Pool, q: &Quota) {
        if agy::rest(&self.state(), q.until, Timestamp::now(), pool) {
            self.say(&format!("  {} skipped: {} % of {} left · back {}", pool_name(pool), q.percent, q.of, Self::back_at(q.until)));
        }
    }

    fn agy_missed(&mut self, pool: Pool) -> u32 {
        agy::missed(&self.state(), pool)
    }

    fn agy_ok(&mut self, pool: Pool) {
        agy::no_miss(&self.state(), pool);
    }

    /// Said once: only the runner that took the flag off tells it; a runner not on the credit leaves it on
    fn credit_used_up(&mut self, label: &str) {
        if settingsline::at(self.tools(), &self.asked(label, &["--source"]), Pool::Claude) != "api" || !Switches::used_up(&self.state(), Timestamp::now()) {
            return;
        }
        let line = "API credit used up: back on the subscription";
        files::say(self.tools(), &format!("{}{line}", self.ship.lane.tag));
        self.tell(line);
    }

    fn commit_of(&mut self, sha: &str) -> String {
        let dirs = [self.dir.clone(), self.ship.work.join(&self.ship.lane.fix), self.ship.work.join(&self.ship.lane.dev)];
        self.commit_in(&dirs, sha)
    }

    fn usage(&mut self, sids: &[String]) -> String {
        if sids.is_empty() {
            return "0.00 M units (0 replies)".to_string();
        }
        let asked: Vec<String> = ["--session".to_string()].into_iter().chain(sids.iter().cloned()).collect();
        usage::World::run(self.tools(), &asked).map(|said| said.trim_end_matches('\n').to_string()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_lock_given_by_the_caller_takes_no_runner_pause() {
        let tools = Path::new("/t/dev"); // a made-up folder: nothing is read there
        let lock = "/t/state/.ship.lock";
        let w = Real::at(tools, tools, Flags { held: Some(lock.to_string()), ..Flags::default() });
        assert_eq!((w.held.as_str(), w.pauses.as_str()), (lock, "")); // it finishes first: its runner's own Pause does not hold it
    }
}
