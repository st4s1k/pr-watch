use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;

use serde_json::Value;

static COUNT: AtomicUsize = AtomicUsize::new(0);
static BUILT: Once = Once::new();

/// The variables that switch Claude Code's telemetry off. A sandbox removes them from the real environment, so a test
/// sees only what PR Watch itself sets.
pub const QUIET_NAMES: [&str; 6] = [
    "DISABLE_TELEMETRY",
    "DISABLE_ERROR_REPORTING",
    "DISABLE_FEEDBACK_COMMAND",
    "DISABLE_BUG_COMMAND",
    "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY",
    "DO_NOT_TRACK",
];

/// What one run of a program said.
pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Run {
    /// The answer as JSON; a test fails when it is not.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.out)
            .unwrap_or_else(|why| panic!("not JSON ({why}): {}\nstderr: {}", self.out, self.err))
    }
}

/// A temp state folder with a config.json, a temp HOME and a bin folder with the fake gh as `gh`. Gone when dropped.
pub struct Sandbox {
    root: PathBuf,
    prw: PathBuf,
}

impl Sandbox {
    /// `prw` is the built program under test (`env!("CARGO_BIN_EXE_prw")`).
    pub fn new(prw: &str) -> Sandbox {
        let root = env::temp_dir().join(format!(
            "prw-sandbox-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::SeqCst)
        ));
        // nextest runs each test in its own process, and a process id comes round again: a folder an earlier process
        // left (killed before its drop) is not this test's world
        let _ = fs::remove_dir_all(&root);
        let sandbox = Sandbox {
            root,
            prw: PathBuf::from(prw),
        };
        for folder in [sandbox.state(), sandbox.home(), sandbox.bin()] {
            fs::create_dir_all(folder).expect("a sandbox folder");
        }
        fs::write(sandbox.state().join("config.json"), "{}\n").expect("config.json");
        put(&sandbox.fake("fake-gh"), &sandbox.bin().join(exe("gh")));
        // the real claude is never found: a fake first on PATH, and no other place to look in
        sandbox.install("fake-tty", "claude");
        sandbox.world(r#"{"answers": []}"#);
        sandbox
    }

    /// A sandbox whose `prw` stands alone in a folder of its own, with no `pr-watch-session` beside it: a session
    /// cannot start. The folder is inside the sandbox and goes with it.
    pub fn alone(prw: &str) -> Sandbox {
        let mut sandbox = Sandbox::new(prw);
        let folder = sandbox.root.join("alone");
        fs::create_dir_all(&folder).expect("the alone folder");
        // the fakes stay beside it, the host does not
        let built = Path::new(prw).parent().expect("prw has a folder");
        for one in fs::read_dir(built).expect("the built folder").flatten() {
            let name = one.file_name();
            let text = name.to_string_lossy();
            if one.path().is_file() && !text.starts_with("pr-watch-session") && !text.contains('.')
            {
                let to = folder.join(&name);
                let _ = fs::hard_link(one.path(), &to)
                    .or_else(|_| fs::copy(one.path(), &to).map(|_| ()));
            }
        }
        sandbox.prw = folder.join(exe("prw"));
        sandbox
    }

    /// Replace the sandbox's config.json. Its repos count as looked at before (a first look starts no review; the
    /// tests of that one call `first_look`) and as swept for the old guard's holds (`unswept`). A PR of yours gets no
    /// private review by itself (`auto_review.mine.on` false) unless the config says otherwise: a test of anything
    /// else does not see a review start under it.
    pub fn config(&self, json: &str) {
        let json = match serde_json::from_str::<Value>(json) {
            Ok(mut config) if config.is_object() && !config["auto_review"].is_boolean() => {
                if config["auto_review"]["mine"]["on"].is_null() {
                    config["auto_review"]["mine"]["on"] = Value::Bool(false);
                }
                config.to_string()
            }
            _ => json.to_string(),
        };
        let json = json.as_str();
        fs::write(self.state().join("config.json"), json).expect("config.json");
        let repos: Vec<String> = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|config| config["repos"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|repo| repo["name"].as_str().map(String::from))
            .collect();
        let repos = serde_json::to_string(&repos).unwrap_or_default();
        fs::write(self.state().join("looked-repos.json"), &repos).expect("looked-repos.json");
        fs::write(self.state().join("tidied-repos.json"), &repos).expect("tidied-repos.json");
    }

    /// Forget which repos the first check swept for the old Stale-main guard's holds: the next check does it.
    pub fn unswept(&self) {
        let _ = fs::remove_file(self.state().join("tidied-repos.json"));
    }

    /// Forget which repos were looked at: the next check is every repo's first.
    pub fn first_look(&self) {
        let _ = fs::remove_file(self.state().join("looked-repos.json"));
    }

    /// Save a Jira login the way `prw jira login` does, in the sandbox's HOME.
    pub fn jira_login(&self) {
        let folder = self.home().join(".config").join("jira");
        fs::create_dir_all(&folder).expect("the jira folder");
        fs::write(
            folder.join("credentials"),
            "JIRA_EMAIL=me@example.test\nJIRA_TOKEN=secret-token\n",
        )
        .expect("credentials");
    }

    pub fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    pub fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    pub fn bin(&self) -> PathBuf {
        self.root.join("bin")
    }

    fn world_file(&self) -> PathBuf {
        self.root.join("gh-world.json")
    }

    fn gh_log(&self) -> PathBuf {
        self.root.join("gh-calls.log")
    }

    /// Replace the fake gh's world file: `{"answers": [{"args": ["pr", "list"], "stdout": "...", "code": 0}]}`.
    pub fn world(&self, json: &str) {
        fs::write(self.world_file(), json).expect("the world file");
    }

    fn open_log(&self) -> PathBuf {
        self.root.join("open-calls.log")
    }

    /// Every call to the system's opener, as `{"what": "open" | "reveal", "path": ...}`.
    pub fn open_calls(&self) -> Vec<Value> {
        fs::read_to_string(self.open_log())
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("an open line"))
            .collect()
    }

    fn installer_log(&self) -> PathBuf {
        self.root.join("installer-calls.log")
    }

    /// Every call the fake installer got, as its arguments.
    pub fn installer_calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.installer_log())
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a call line"))
            .collect()
    }

    /// The bytes of the last `--body-file` the fake gh was given, as they were; none when it got no such file.
    pub fn gh_body_file(&self) -> Option<Vec<u8>> {
        let mut path = self.gh_log().into_os_string();
        path.push(".body");
        fs::read(path).ok()
    }

    /// Every call the fake gh got, as its arguments.
    pub fn gh_calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.gh_log())
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a call line"))
            .collect()
    }

    /// The fake `fake` (a testkit program) as `name` on the sandbox's PATH: `claude` is the fake tty, `docker` the
    /// fake docker.
    pub fn install(&self, fake: &str, name: &str) {
        put(&self.fake(fake), &self.bin().join(exe(name)));
    }

    /// Takes `name` off the sandbox's PATH again (the world of a machine that has no `claude`).
    pub fn remove(&self, name: &str) {
        let _ = fs::remove_file(self.bin().join(exe(name)));
    }

    /// The sandbox's folder: its HOME, state, bin and the files of the fakes are inside.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The command for `program` with the sandbox's environment and nothing of the real one that matters. It runs in
    /// the sandbox's folder: a session host outlives its `prw host` (its parent is then launchd), and the dev
    /// watchdog kills such orphans whose folder is under the work folders, as the test's crate folder is.
    pub fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        let path = env::join_paths(
            std::iter::once(self.bin())
                .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
        )
        .expect("a PATH");
        command
            .current_dir(&self.root)
            .env("PATH", path)
            .env("HOME", self.home())
            .env("USERPROFILE", self.home())
            .env("PRW_STATE_DIR", self.state())
            .env("FAKE_GH_WORLD", self.world_file())
            .env("FAKE_GH_LOG", self.gh_log())
            .env("FAKE_INSTALLER_LOG", self.installer_log())
            .env("PRW_BIN", &self.prw)
            .env("PRW_UPDATE_TICK", "off")
            .env("PRW_OPEN_LOG", self.open_log())
            .env("PRW_PLACES", self.root.join("nowhere"))
            .env("CLAUDE_CONFIG_DIR", self.home().join(".claude"))
            .env("PRW_SECURITY_COMMAND", "/usr/bin/false")
            // git reads local folders only (a temp remote by `url.insteadOf`): no clone or fetch reaches a real host
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env_remove("PRW_PLAN_ADDRESS")
            .env_remove("PRW_NOW");
        for name in QUIET_NAMES {
            command.env_remove(name);
        }
        command
    }

    pub fn prw(&self, args: &[&str]) -> Run {
        self.run(self.prw_command(args))
    }

    /// `prw` with the clock fixed at `now` (`PRW_NOW`: a day, or a day and a time).
    pub fn prw_at(&self, now: &str, args: &[&str]) -> Run {
        let mut command = self.prw_command(args);
        command.env("PRW_NOW", now);
        self.run(command)
    }

    /// `prw` with `input` on its standard input and `env` set.
    pub fn prw_with(&self, env: &[(&str, &str)], input: &str, args: &[&str]) -> Run {
        let mut command = self.prw_command(args);
        command.envs(env.iter().copied());
        command.stdin(Stdio::piped());
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program runs");
        child
            .stdin
            .take()
            .expect("a stdin")
            .write_all(input.as_bytes())
            .expect("the input goes in");
        let output = child.wait_with_output().expect("the program ends");
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    /// The fake gh, called as a program finds it on PATH.
    pub fn gh(&self, args: &[&str]) -> Run {
        let mut command = self.command(&self.bin().join(exe("gh")));
        command.args(args);
        self.run(command)
    }

    /// The fake claude playing `script`: one line each, `prw <words>`, or `hook <words> -- <stdin>`.
    pub fn claude(&self, script: &str) -> Run {
        let file = self.root.join("claude-script.txt");
        fs::write(&file, script).expect("a script");
        let mut command = self.command(&self.fake("fake-claude"));
        command.arg(file);
        self.run(command)
    }

    fn prw_command(&self, args: &[&str]) -> Command {
        let mut command = self.command(&self.prw);
        command.args(args);
        command
    }

    fn run(&self, mut command: Command) -> Run {
        let output = command.output().expect("the program runs");
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    /// A fake's file next to prw, built first by a plain `cargo test` (nextest's setup script builds it once).
    pub fn fake(&self, name: &str) -> PathBuf {
        let target = self.prw.parent().expect("prw has a folder");
        BUILT.call_once(|| {
            let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
            let under_nextest = env::var_os("NEXTEST").is_some();
            build_fakes(Path::new(&cargo), &manifest, target, under_nextest);
        });
        target.join(exe(name))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        self.end_sessions();
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Sandbox {
    /// Ends every session host the test left (a pass, a failed assert or a panic): `prw sessions --json` lists them,
    /// the host's own pid and its process group are killed, so no `pr-watch-session` or program in it outlives the test.
    fn end_sessions(&self) {
        if !self.prw.exists() || !self.state().exists() {
            return;
        }
        let Ok(output) = self.prw_command(&["sessions", "--json"]).output() else {
            return;
        };
        let listed: Value = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
        for session in listed["sessions"].as_array().into_iter().flatten() {
            if let Some(pid) = session["pid"].as_u64() {
                kill_group(pid);
            }
        }
    }
}

/// Kills a host and, on unix, the process group it leads (its program and their children).
pub(crate) fn kill_group(pid: u64) {
    #[cfg(unix)]
    let _ = Command::new("kill")
        .args(["-KILL", &format!("-{pid}")])
        .stderr(Stdio::null())
        .status();
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

/// Builds the fakes with cargo, unless nextest runs the test: its setup script has built them once before any test
/// starts. A `cargo build` in every test process links each fake over again (a new file for the system to check, and a
/// moment with no file at all): tests then saw "a fake in bin: No such file", a host killed with SIGKILL, and queued on
/// cargo's build lock for a minute (cargo-78a2fd9, cargo-7b94cfd, cargo-fce3aa9). Returns whether cargo ran.
pub fn build_fakes(cargo: &Path, manifest: &Path, target: &Path, under_nextest: bool) -> bool {
    if under_nextest {
        return false;
    }
    let mut build = Command::new(cargo);
    build
        .args([
            "build",
            "--quiet",
            "-p",
            "testkit",
            "-p",
            "prw-host",
            "--bins",
            "--manifest-path",
        ])
        .arg(manifest)
        .arg("--target-dir")
        .arg(target.parent().expect("a target folder"));
    if target.ends_with("release") {
        build.arg("--release");
    }
    assert!(
        build.status().expect("cargo runs").success(),
        "the fakes build"
    );
    true
}

/// A fake program in a sandbox: a symlink to the built one. cargo makes the built file new at every run, and the
/// system checks a new file at its first run (macOS: up to 40 s on a loaded Mac, past the 30 s the program under test
/// gives a call). macOS sometimes kills a program started through a hard link of a file it has not checked yet (cargo
/// issues 7821 and 10060), and a copy is a new file that it checks again. Where there is no symlink: a hard link,
/// else a copy.
fn put(fake: &Path, to: &Path) {
    let _ = fs::remove_file(to);
    #[cfg(unix)]
    std::os::unix::fs::symlink(fake, to).expect("a fake in bin");
    #[cfg(not(unix))]
    if fs::hard_link(fake, to).is_err() {
        fs::copy(fake, to).expect("a fake in bin");
    }
}

/// A bare git repo in `folder`, as a temp remote: its path is the remote's url.
pub fn git_remote(folder: &Path) -> PathBuf {
    let remote = folder.join("remote.git");
    let status = Command::new("git")
        .args(["init", "--quiet", "--bare", "--initial-branch=main"])
        .arg(&remote)
        .status()
        .expect("git runs");
    assert!(status.success(), "git init --bare");
    remote
}
