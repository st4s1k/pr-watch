use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;

use serde_json::{json, Value};
use testprograms::{end_hosts_for_state, ProcessGroup, QuietStart, Running};

use crate::github::FakeGithub;

pub const TOKEN: &str = "test-token";

const BUILD_FAKES: &str = "cargo build -p testprograms --bins";

static COUNT: AtomicUsize = AtomicUsize::new(0);
static WORLDS: AtomicUsize = AtomicUsize::new(0);
static BUILT: Once = Once::new();

pub fn assert_quiet_start(start: &Value) {
    let Some(env) = start["env"].as_object() else {
        panic!("an env: {start}");
    };
    assert_eq!(env.len(), QuietStart::ENV.len(), "{start}");
    for (name, value) in QuietStart::ENV {
        assert_eq!(env[name], value, "{name} in {start}");
    }
}

pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Run {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.out)
            .unwrap_or_else(|why| panic!("not JSON ({why}): {}\nstderr: {}", self.out, self.err))
    }
}

pub struct Sandbox {
    root: PathBuf,
    prw: PathBuf,
    github: FakeGithub,
}

impl Sandbox {
    pub fn new(prw: &str) -> Sandbox {
        let sandbox = Self::without_db(prw);
        drop(
            prw_store::store::Store::open_app(&prw_types::statedir::StateDir::new(sandbox.state()))
                .unwrap_or_else(|why| panic!("sandbox db: {why}")),
        );
        sandbox
    }

    pub fn without_db(prw: &str) -> Sandbox {
        let root = Self::unused_root();
        let github = FakeGithub::start(root.join("gh-world.json"), root.join("github-calls.log"));
        let sandbox = Sandbox {
            root,
            prw: PathBuf::from(prw),
            github,
        };
        for folder in [sandbox.state(), sandbox.home(), sandbox.bin()] {
            fs::create_dir_all(folder).unwrap_or_else(|why| panic!("a sandbox folder: {why}"));
        }
        sandbox.github_token("github.com", Some(TOKEN));
        fs::write(sandbox.state().join("config.json"), "{}\n")
            .unwrap_or_else(|why| panic!("config.json: {why}"));
        sandbox.install("fake-tty", "claude");
        sandbox.install("fake-agy", "agy");
        sandbox.world(r#"{"answers": []}"#);
        sandbox
    }

    fn unused_root() -> PathBuf {
        loop {
            let root = env::temp_dir().join(format!(
                "prw-sandbox-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::SeqCst)
            ));
            match fs::create_dir(&root) {
                Ok(()) => return root,
                Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(why) => panic!("the sandbox folder {}: {why}", root.display()),
            }
        }
    }

    pub fn github_token(&self, host: &str, token: Option<&str>) {
        let host = if host.is_empty() { "github.com" } else { host };
        let mut items: serde_json::Map<String, Value> = fs::read_to_string(self.security_store())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let key = format!("pr-watch-github/{host}");
        match token {
            Some(token) => items.insert(key, json!(token)),
            None => items.remove(&key),
        };
        fs::write(self.security_store(), Value::Object(items).to_string())
            .unwrap_or_else(|why| panic!("the keychain store: {why}"));
    }

    pub fn github_tokens(&self) -> serde_json::Map<String, Value> {
        fs::read_to_string(self.security_store())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn security_calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.root.join("security-calls.log"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    pub fn github_seen(&self) -> Vec<String> {
        fs::read_to_string(self.root.join("github-calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| line.trim_end().to_string())
            .collect()
    }

    fn security_store(&self) -> PathBuf {
        self.root.join("security-store.json")
    }

    pub fn answering(answers: &Value) -> Sandbox {
        let sandbox = Sandbox::new("");
        sandbox.world(&serde_json::json!({ "answers": answers }).to_string());
        for (name, value) in sandbox.command(Path::new("git")).get_envs() {
            match value {
                Some(value) => env::set_var(name, value),
                None => env::remove_var(name),
            }
        }
        sandbox
    }

    pub fn alone(prw: &str) -> Sandbox {
        let mut sandbox = Sandbox::new(prw);
        let folder = sandbox.root.join("alone");
        fs::create_dir_all(&folder).unwrap_or_else(|why| panic!("the alone folder: {why}"));
        let Some(file_name) = Path::new(prw).file_name() else {
            panic!("prw has a name: {prw}");
        };
        let Some(built) = Path::new(prw).parent() else {
            panic!("prw has a folder: {prw}");
        };
        for one in fs::read_dir(built)
            .unwrap_or_else(|why| panic!("the built folder: {why}"))
            .flatten()
        {
            let name = one.file_name();
            let text = name.to_string_lossy();
            let stem = text.strip_suffix(env::consts::EXE_SUFFIX);
            if one.path().is_file()
                && !text.starts_with("pr-watch-session")
                && stem.is_some_and(|part| !part.contains('.'))
            {
                let to = folder.join(&name);
                if let Err(why) = fs::hard_link(one.path(), &to)
                    .or_else(|_| fs::copy(one.path(), &to).map(|_| ()))
                {
                    eprintln!(
                        "testkit: copy {} to {}: {why}",
                        one.path().display(),
                        to.display()
                    );
                }
            }
        }
        sandbox.prw = folder.join(file_name);
        sandbox
    }

    pub fn config(&self, json: &str) {
        let json = match serde_json::from_str::<Value>(json) {
            Ok(mut config) if config.is_object() => {
                if !config["auto_review"].is_boolean()
                    && config["auto_review"]["mine"]["on"].is_null()
                {
                    config["auto_review"]["mine"]["on"] = Value::Bool(false);
                }
                for key in [
                    "auto_fix",
                    "auto_push",
                    "post_every_reply",
                    "solve_conflicts",
                    "ask_again",
                ] {
                    if config[key].is_null() {
                        config[key] = json!({"on": true});
                    } else if config[key].is_object() && config[key]["on"].is_null() {
                        config[key]["on"] = Value::Bool(true);
                    }
                }
                if config["tickets"].is_null() {
                    config["tickets"] = json!({"ask_reviewers": true});
                } else if config["tickets"].is_object()
                    && config["tickets"]["ask_reviewers"].is_null()
                {
                    config["tickets"]["ask_reviewers"] = Value::Bool(true);
                }
                config.to_string()
            }
            _ => json.to_string(),
        };
        let json = json.as_str();
        fs::write(self.state().join("config.json"), json)
            .unwrap_or_else(|why| panic!("config.json: {why}"));
        let repos: Vec<String> = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|config| config["repos"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|repo| repo["name"].as_str().map(String::from))
            .collect();
        let hosts: Vec<String> = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|config| config["repos"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|repo| {
                repo["host"]
                    .as_str()
                    .filter(|host| !host.is_empty())
                    .map(String::from)
            })
            .collect();
        for host in hosts {
            self.github_token(&host, Some(TOKEN));
        }
        let repos = serde_json::to_string(&repos).unwrap_or_default();
        fs::write(self.state().join("looked-repos.json"), &repos)
            .unwrap_or_else(|why| panic!("looked-repos.json: {why}"));
        fs::write(self.state().join("tidied-repos.json"), &repos)
            .unwrap_or_else(|why| panic!("tidied-repos.json: {why}"));
    }

    pub fn first_look(&self) {
        remove_if_present(&self.state().join("looked-repos.json"));
    }

    pub fn jira_login(&self) {
        self.security_item(
            "pr-watch-jira",
            "jira",
            r#"{"email":"me@example.test","token":"secret-token"}"#,
        );
    }

    pub fn security_item(&self, service: &str, account: &str, value: &str) {
        let mut items = self.github_tokens();
        items.insert(format!("{service}/{account}"), json!(value));
        fs::write(self.security_store(), Value::Object(items).to_string())
            .unwrap_or_else(|why| panic!("the keychain store: {why}"));
    }

    pub fn old_jira_file(&self) {
        let folder = self.home().join(".config").join("jira");
        fs::create_dir_all(&folder).unwrap_or_else(|why| panic!("the jira folder: {why}"));
        fs::write(
            folder.join("credentials"),
            "JIRA_EMAIL=me@example.test\nJIRA_TOKEN=secret-token\n",
        )
        .unwrap_or_else(|why| panic!("credentials: {why}"));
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

    pub fn world(&self, json: &str) {
        let next = self.root.join(format!(
            ".gh-world.json.tmp.{}.{}",
            std::process::id(),
            WORLDS.fetch_add(1, Ordering::SeqCst)
        ));
        fs::write(&next, json)
            .and_then(|()| fs::rename(&next, self.world_file()))
            .unwrap_or_else(|why| panic!("the world file: {why}"));
    }

    fn open_log(&self) -> PathBuf {
        self.root.join("open-calls.log")
    }

    pub fn open_calls(&self) -> Vec<Value> {
        fs::read_to_string(self.open_log())
            .unwrap_or_default()
            .lines()
            .map(|line| {
                serde_json::from_str(line).unwrap_or_else(|why| panic!("an open line: {why}"))
            })
            .collect()
    }

    fn installer_log(&self) -> PathBuf {
        self.root.join("installer-calls.log")
    }

    pub fn installer_calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.installer_log())
            .unwrap_or_default()
            .lines()
            .map(|line| {
                serde_json::from_str(line).unwrap_or_else(|why| panic!("a call line: {why}"))
            })
            .collect()
    }

    pub fn install(&self, fake: &str, name: &str) {
        let built = self.fake(fake);
        assert!(
            built.is_file(),
            "the stand-in program {fake} is not built ({}): the real {name} would run instead. Build the fakes: {BUILD_FAKES}",
            built.display()
        );
        put(&built, &self.bin().join(exe(name)));
    }

    pub fn remove(&self, name: &str) {
        remove_if_present(&self.bin().join(exe(name)));
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        let path = env::join_paths(
            std::iter::once(self.bin())
                .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
        )
        .unwrap_or_else(|why| panic!("a PATH: {why}"));
        command
            .current_dir(&self.root)
            .env("PATH", path)
            .env("HOME", self.home())
            .env("USERPROFILE", self.home())
            .env("PRW_STATE_DIR", self.state())
            .env("FAKE_INSTALLER_LOG", self.installer_log())
            .env("PRW_BIN", &self.prw)
            .env("PRW_RELEASE_DIR", repo())
            .env("PRW_UPDATE_TICK", "off")
            .env("PRW_OPEN_LOG", self.open_log())
            .env("PRW_PLACES", self.root.join("nowhere"))
            .env("CLAUDE_CONFIG_DIR", self.home().join(".claude"))
            .env("PRW_SECURITY_COMMAND", self.fake("fake-security"))
            .env("FAKE_SECURITY_STORE", self.security_store())
            .env("FAKE_SECURITY_LOG", self.root.join("security-calls.log"))
            .env("PRW_GITHUB_API", &self.github.url)
            .env("FAKE_AGY_LOGGED_OUT", "1")
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env_remove("PRW_PLAN_ADDRESS")
            .env_remove("PRW_NOW")
            .env_remove("PR_WATCH_DEV_HOME");
        for (name, _) in QuietStart::ENV {
            command.env_remove(name);
        }
        for name in [
            "PR_WATCH_BACKGROUND",
            "PRW_SESSION_KIND",
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_SESSION_ID",
            "CLAUDE_CODE_CHILD_SESSION",
            "AI_AGENT",
            "ANTIGRAVITY_AGENT",
            "ANTIGRAVITY_CLI_ALIAS",
            "ANTIGRAVITY_CONVERSATION_ID",
            "ANTIGRAVITY_TRAJECTORY_ID",
        ] {
            command.env_remove(name);
        }
        command.env("PRW_TEST_IGNORE_AGENT_ANCESTORS", "1");
        command.env("PRW_TEST_GIT_CONFIG_GLOBAL", self.home().join(".gitconfig"));
        command.env("PRW_TEST_GIT_ALLOW_PROTOCOL", "file");
        command
    }

    pub fn prw(&self, args: &[&str]) -> Run {
        Self::run(self.prw_command(args))
    }

    pub fn prw_at(&self, now: &str, args: &[&str]) -> Run {
        let mut command = self.prw_command(args);
        command.env("PRW_NOW", now);
        Self::run(command)
    }

    pub fn prw_in(&self, folder: &Path, env: &[(&str, &str)], args: &[&str]) -> Run {
        let mut command = self.prw_command(args);
        command.current_dir(folder).envs(env.iter().copied());
        Self::run(command)
    }

    pub fn prw_with(&self, env: &[(&str, &str)], input: &str, args: &[&str]) -> Run {
        let mut command = self.prw_command(args);
        command.envs(env.iter().copied());
        command.stdin(Stdio::piped());
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|why| panic!("the program runs: {why}"));
        let Some(mut stdin) = child.stdin.take() else {
            panic!("a stdin");
        };
        if let Err(why) = stdin.write_all(input.as_bytes()) {
            assert!(
                why.kind() == std::io::ErrorKind::BrokenPipe,
                "the input goes in: {why}"
            );
        }
        drop(stdin);
        let output = child
            .wait_with_output()
            .unwrap_or_else(|why| panic!("the program ends: {why}"));
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    pub fn claude(&self, script: &str) -> Run {
        let file = self.root.join("claude-script.txt");
        fs::write(&file, script).unwrap_or_else(|why| panic!("a script: {why}"));
        let mut command = self.command(&self.fake("fake-claude"));
        command.arg(file);
        Self::run(command)
    }

    fn prw_command(&self, args: &[&str]) -> Command {
        let mut command = self.command(&self.prw);
        command.args(args);
        command
    }

    fn run(mut command: Command) -> Run {
        let output = command
            .output()
            .unwrap_or_else(|why| panic!("the program runs: {why}"));
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    pub fn fake(&self, name: &str) -> PathBuf {
        let target = self.target();
        BUILT.call_once(|| {
            let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
            let under_nextest = env::var_os("NEXTEST").is_some();
            build_fakes(Path::new(&cargo), &manifest, &target, under_nextest);
        });
        target.join(exe(name))
    }

    fn target(&self) -> PathBuf {
        match self.prw.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder.to_path_buf(),
            _ => env::current_exe()
                .ok()
                .and_then(|test| test.parent()?.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| panic!("the test program sits in the target folder")),
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        self.end_sessions();
        match fs::remove_dir_all(&self.root) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                eprintln!("testkit: remove {}: {why}", self.root.display());
            }
            _ => {}
        }
    }
}

impl Sandbox {
    pub fn may_hold_sessions(&self) -> bool {
        fs::read_dir(self.state().join("sessions"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().ends_with(".sock"))
    }

    fn end_hosts_by_state_folder(&self) {
        if let Some(running) = Running::read() {
            end_hosts_for_state(&self.state(), &running);
        }
    }

    fn end_sessions(&self) {
        if self.prw.is_file() && self.may_hold_sessions() {
            if let Ok(output) = self.prw_command(&["sessions", "--json"]).output() {
                let listed: Value = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
                for session in listed["sessions"].as_array().into_iter().flatten() {
                    if let Some(pid) = session["pid"]
                        .as_u64()
                        .and_then(|pid| u32::try_from(pid).ok())
                    {
                        ProcessGroup(pid).kill();
                    }
                }
            }
        }
        self.end_hosts_by_state_folder();
        self.end_session_files();
    }

    fn end_session_files(&self) {
        for entry in fs::read_dir(self.state().join("sessions"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name();
            let text_name = name.to_string_lossy();
            if text_name.ends_with(".meta.json") {
                if let Ok(body) = fs::read_to_string(entry.path()) {
                    if let Ok(meta) = serde_json::from_str::<Value>(&body) {
                        for key in ["pid", "host_pid"] {
                            if let Some(pid) =
                                meta[key].as_u64().and_then(|pid| u32::try_from(pid).ok())
                            {
                                ProcessGroup(pid).kill();
                            }
                        }
                    }
                }
            } else if text_name.ends_with(".pid") {
                if let Ok(body) = fs::read_to_string(entry.path()) {
                    if let Ok(pid) = body.trim().parse::<u32>() {
                        ProcessGroup(pid).kill();
                    }
                }
            }
        }
    }
}

fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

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
            "testprograms",
            "-p",
            "prw-host",
            "--bins",
            "--manifest-path",
        ])
        .arg(manifest)
        .arg("--target-dir")
        .arg(
            target
                .parent()
                .unwrap_or_else(|| panic!("a target folder: {}", target.display())),
        );
    if target.ends_with("release") {
        build.arg("--release");
    }
    assert!(
        build
            .status()
            .unwrap_or_else(|why| panic!("cargo runs: {why}"))
            .success(),
        "the fakes build"
    );
    true
}

fn repo() -> PathBuf {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::canonicalize(&repo).unwrap_or_else(|why| panic!("the repo at {}: {why}", repo.display()))
}

fn remove_if_present(path: &Path) {
    if let Err(why) = fs::remove_file(path) {
        assert!(
            why.kind() == std::io::ErrorKind::NotFound,
            "remove {}: {why}",
            path.display()
        );
    }
}

fn put(fake: &Path, to: &Path) {
    remove_if_present(to);
    #[cfg(unix)]
    std::os::unix::fs::symlink(fake, to).unwrap_or_else(|why| panic!("a fake in bin: {why}"));
    #[cfg(not(unix))]
    if fs::hard_link(fake, to).is_err() {
        fs::copy(fake, to).unwrap_or_else(|why| panic!("a fake in bin: {why}"));
    }
}

pub fn git_remote(folder: &Path) -> PathBuf {
    let remote = folder.join("remote.git");
    let status = Command::new("git")
        .args(["init", "--quiet", "--bare", "--initial-branch=main"])
        .arg(&remote)
        .status()
        .unwrap_or_else(|why| panic!("git runs: {why}"));
    assert!(status.success(), "git init --bare");
    remote
}

pub fn sibling_bin(beside: &Path, package: &str, bin: &str) -> PathBuf {
    let sibling = beside.with_file_name(exe(bin));
    if sibling.is_file() {
        return sibling;
    }
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut build = Command::new(cargo);
    build
        .current_dir(repo)
        .args(["build", "-p", package, "--bin", bin]);
    if beside.parent().and_then(Path::file_name) == Some("release".as_ref()) {
        build.arg("--release");
    }
    let out = build
        .output()
        .unwrap_or_else(|why| panic!("cargo build {package} runs: {why}"));
    assert!(
        out.status.success(),
        "{package} failed to build: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        sibling.is_file(),
        "missing built binary at {}",
        sibling.display()
    );
    sibling
}
