use super::devhome::DevHome;
use super::devsetup::NEXTEST;
use super::limited::{self, Ended};
use crate::control::{mux, Tmux};
use crate::error::{Error, IoAt};
use crate::program::UTILITY;
use crate::ship::cargo::Cargo;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

pub const IMAGE: &str = "prw-linux-test:6";
pub const TARGET_VOLUME: &str = "prw-linux-target";
pub const CONTAINER_PREFIX: &str = "prw-linux-test-";
pub const TARGET_CAP_GB: f64 = 15.0;
pub const LIMIT_MINUTES: u64 = 60;
pub const TAIL_LINES: usize = 25;
const LEAF_LETTERS: usize = 20;
const ASK: Duration = Duration::from_secs(30);
const BUILD: Duration = Duration::from_mins(15);
pub const WAIT: Duration = Duration::from_mins(8);
const LOOK: Duration = Duration::from_secs(10);
const STILL: i32 = 3;
const COPY: &str = "mkdir /w && tar -C /src --exclude=target --exclude=.git -cf - . | tar -C /w -xmf - && cd /w && git init -q . && git add -A || exit 1\nexport PR_WATCH_TOOLS=/w/dev\nred=0\n";

pub fn script() -> String {
    let mut script = String::from(COPY);
    for step in Cargo::cloud_steps() {
        script.push_str(&step);
        script.push_str(" || red=1\n");
    }
    script.push_str("exit $red\n");
    script
}

static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn signalled(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
}

pub fn trap_signals() {
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        unsafe {
            libc::signal(
                signal,
                signalled as extern "C" fn(libc::c_int) as libc::sighandler_t,
            )
        };
    }
}

pub fn signal_seen() -> i32 {
    SIGNAL.load(Ordering::SeqCst)
}

pub fn parse_docker_size_gb(size: &str) -> Option<f64> {
    let s = size.trim();
    if s.is_empty() {
        return None;
    }
    let split = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let (num_str, unit_raw) = s.split_at(split);
    let num: f64 = num_str.parse().ok()?;
    if !num.is_finite() || num < 0.0 {
        return None;
    }
    let bytes = match unit_raw.trim() {
        "B" => num,
        "kB" | "KB" => num * 1e3,
        "MB" => num * 1e6,
        "GB" => num * 1e9,
        "TB" => num * 1e12,
        "KiB" => num * 1024.0,
        "MiB" => num * 1024.0 * 1024.0,
        "GiB" => num * 1024.0 * 1024.0 * 1024.0,
        "TiB" => num * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some(bytes / 1e9)
}

pub fn volume_size_gb(volumes_json: &str, name: &str) -> Option<f64> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(volumes_json.trim()).ok()?;
    let row = rows
        .iter()
        .find(|row| row.get("Name").and_then(serde_json::Value::as_str) == Some(name))?;
    let size = row.get("Size").and_then(serde_json::Value::as_str)?;
    parse_docker_size_gb(size)
}

pub fn should_remove_target_volume(
    size_gb: Option<f64>,
    free_gb: Option<f64>,
    low_gb: f64,
    running: bool,
) -> Option<String> {
    if running {
        return None;
    }
    let gb = size_gb?;
    if gb > TARGET_CAP_GB {
        return Some(format!("over {TARGET_CAP_GB:.0} GB cap ({gb:.1} GB)"));
    }
    if let Some(free) = free_gb.filter(|free| *free < low_gb) {
        return Some(format!("free disk {free:.0} GB ({gb:.1} GB)"));
    }
    None
}

pub struct DockerTarget {
    docker: PathBuf,
}

impl DockerTarget {
    pub fn here() -> Self {
        let docker = std::env::var_os("PRW_DOCKER")
            .map_or_else(|| PathBuf::from("/usr/local/bin/docker"), PathBuf::from);
        Self { docker }
    }

    pub fn new(docker: PathBuf) -> Self {
        Self { docker }
    }

    fn run(&self, args: &[&str]) -> Ended {
        let mut cmd = Command::new(&self.docker);
        cmd.args(args).stdin(Stdio::null());
        limited::run(&mut cmd, ASK, &|| false, &mut kill)
    }

    pub fn size_gb(&self) -> Option<f64> {
        let ended = self.run(&["system", "df", "-v", "--format", "{{json .Volumes}}"]);
        if ended.timed_out || ended.status != 0 {
            return None;
        }
        volume_size_gb(&ended.log, TARGET_VOLUME).or_else(|| {
            ended
                .log
                .lines()
                .find_map(|line| volume_size_gb(line, TARGET_VOLUME))
        })
    }

    pub fn running(&self) -> bool {
        let filter = format!("name={CONTAINER_PREFIX}");
        let ended = self.run(&["ps", "--format", "{{.Names}}", "--filter", &filter]);
        if ended.timed_out || ended.status != 0 {
            return true;
        }
        ended
            .log
            .lines()
            .any(|line| line.trim().starts_with(CONTAINER_PREFIX))
    }

    pub fn remove(&self) -> Result<(), Error> {
        let ended = self.run(&["volume", "rm", TARGET_VOLUME]);
        if !ended.timed_out && ended.status == 0 {
            return Ok(());
        }
        let tail = ended.log.trim().lines().last().unwrap_or("failed");
        Err(Error::Failed(format!(
            "docker volume rm {TARGET_VOLUME}: {tail}"
        )))
    }
}

pub trait LinuxWorld {
    fn docker_up(&mut self) -> bool;
    fn has_image(&mut self) -> bool;
    fn build_image(&mut self) -> Result<(), Error>;
    fn remove(&mut self, name: &str);
    fn run(&mut self, name: &str, limit_minutes: u64) -> Ended;
    fn say(&mut self, line: &str);
    fn target_volume_gb(&mut self) -> Option<f64> {
        None
    }
    fn linux_test_running(&mut self) -> bool {
        false
    }
    fn remove_target_volume(&mut self) -> Result<(), Error> {
        Ok(())
    }
}

pub trait LinuxJob {
    fn running(&mut self) -> bool;
    fn start(&mut self);
    fn wait(&mut self) -> bool;
    fn log(&mut self) -> Option<String>;
    fn forget(&mut self);
    fn say(&mut self, line: &str);
}

fn result_of<'a>(log: &'a str, ended: &str) -> Option<&'a str> {
    log.lines().last().filter(|line| line.starts_with(ended))
}

pub fn awaited(j: &mut dyn LinuxJob) -> i32 {
    awaited_as(j, "Linux")
}

pub fn awaited_as(j: &mut dyn LinuxJob, word: &str) -> i32 {
    let ended = format!("{word}: ");
    if !j.running()
        && j.log()
            .as_deref()
            .and_then(|log| result_of(log, &ended))
            .is_none()
    {
        j.forget();
        j.start();
    }
    if !j.wait() {
        j.say(&format!(
            "{word}: still running, run the same command again to wait"
        ));
        return STILL;
    }
    let log = j.log().unwrap_or_default();
    for line in log.lines() {
        j.say(line);
    }
    let last = result_of(&log, &ended);
    if last.is_none() {
        j.say(&format!("{word}: skipped, the run ended with no result"));
    }
    j.forget();
    i32::from(last != Some(format!("{word}: green").as_str()))
}

fn safe_part(text: &str) -> String {
    let mut out = String::new();
    let mut dashed = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            dashed = false;
        } else if !dashed && !out.is_empty() {
            out.push('-');
            dashed = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn path_tag(folder: &Path) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in folder.as_os_str().as_encoded_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

pub fn container_name(lane: &str, folder: &Path) -> String {
    named(CONTAINER_PREFIX, lane, folder)
}

pub fn named(prefix: &str, lane: &str, folder: &Path) -> String {
    let lane = safe_part(lane);
    let lane = if lane.is_empty() { "dev" } else { &lane };
    let leaf = folder
        .file_name()
        .and_then(|name| name.to_str())
        .map(safe_part)
        .map(|leaf| {
            leaf[..leaf.len().min(LEAF_LETTERS)]
                .trim_end_matches('-')
                .to_string()
        })
        .unwrap_or_default();
    let tag = path_tag(folder);
    if leaf.is_empty() {
        format!("{prefix}{lane}-{tag}")
    } else {
        format!("{prefix}{lane}-{leaf}-{tag}")
    }
}

pub fn log_path(tools: &Path, name: &str) -> PathBuf {
    DevHome::of(tools).join("state").join(format!("{name}.log"))
}

pub fn linux_test(w: &mut dyn LinuxWorld, lane: &str, folder: &Path) -> String {
    if !w.docker_up() {
        return said(w, "Linux: skipped, Docker not running".into());
    }
    let name = container_name(lane, folder);
    let last = ran(w, &name).unwrap_or_else(|why| {
        format!(
            "Linux: skipped, {}",
            why.to_string().lines().next().unwrap_or("")
        )
    });
    w.remove(&name);
    sweep_target_volume(w);
    said(w, last)
}

fn sweep_target_volume(w: &mut dyn LinuxWorld) {
    let Some(why) =
        should_remove_target_volume(w.target_volume_gb(), None, 0.0, w.linux_test_running())
    else {
        return;
    };
    let line = match w.remove_target_volume() {
        Ok(()) => format!("Linux: removed {TARGET_VOLUME} volume ({why})"),
        Err(e) => format!("Linux: could not remove {TARGET_VOLUME}: {e}"),
    };
    w.say(&line);
}

fn said(w: &mut dyn LinuxWorld, last: String) -> String {
    w.say(&last);
    last
}

fn ran(w: &mut dyn LinuxWorld, name: &str) -> Result<String, Error> {
    if !w.has_image() {
        w.build_image()?;
    }
    w.remove(name);
    sweep_target_volume(w);
    let ended = w.run(name, LIMIT_MINUTES);
    let lines: Vec<&str> = ended.log.lines().filter(|l| !l.is_empty()).collect();
    for line in &lines[lines.len().saturating_sub(TAIL_LINES)..] {
        w.say(line);
    }
    for name in Cargo::failed_tests(&ended.log) {
        w.say(&format!("Linux red: {name}"));
    }
    Ok(if ended.timed_out {
        "Linux: timed out"
    } else if ended.status == 0 {
        "Linux: green"
    } else {
        "Linux: fails"
    }
    .into())
}

pub fn zone_of(link: &Path) -> Option<String> {
    let text = link.to_string_lossy();
    let (_, zone) = text.split_once("zoneinfo/")?;
    Some(zone.to_string())
}

fn dockerfile() -> String {
    let rust = Cargo::RUST_VERSION;
    format!(
        "FROM rust:{rust}\nRUN apt-get update && apt-get install -y --no-install-recommends git pkg-config libssl-dev curl lld lsof procps zsh rsync && rm -rf /var/lib/apt/lists/*\n\
         RUN mkdir -p /opt/claude-stub/bin && printf '#!/bin/sh\\nexit 0\\n' > /opt/claude-stub/bin/claude && chmod +x /opt/claude-stub/bin/claude\n\
         ENV PATH=/opt/claude-stub/bin:$PATH\n\
         RUN git config --system init.defaultBranch main && git config --system user.name linux-test && git config --system user.email linux-test@example.invalid\n\
         RUN rustup component add clippy rustfmt\n\
         RUN case \"$(uname -m)\" in aarch64) p=linux-arm ;; *) p=linux ;; esac && curl -LsSf https://get.nexte.st/{NEXTEST}/$p | tar zxf - -C /usr/local/cargo/bin && cargo nextest --version\n"
    )
}

struct Real {
    docker: PathBuf,
    rust: PathBuf,
    name: String,
    log: PathBuf,
}

impl Real {
    fn docker(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.docker);
        cmd.args(args).stdin(Stdio::null());
        cmd
    }

    fn limited(&self, mut cmd: Command, limit: Duration, end: &mut dyn FnMut(&mut Child)) -> Ended {
        let ended = limited::run(&mut cmd, limit, &|| SIGNAL.load(Ordering::SeqCst) != 0, end);
        self.leave_if_stopped();
        ended
    }

    fn ask(&self, args: &[&str]) -> bool {
        self.limited(self.docker(args), ASK, &mut kill).status == 0
    }

    fn rm(&self, name: &str) {
        limited::run(
            &mut self.docker(&["rm", "-f", name]),
            ASK,
            &|| false,
            &mut kill,
        );
    }

    fn leave_if_stopped(&self) {
        let signal = SIGNAL.load(Ordering::SeqCst);
        if signal != 0 {
            self.rm(&self.name);
            std::process::exit(128 + signal);
        }
    }
}

fn kill(child: &mut Child) {
    let _ = child.kill();
}

impl LinuxWorld for Real {
    fn docker_up(&mut self) -> bool {
        self.ask(&["info"])
    }
    fn has_image(&mut self) -> bool {
        self.ask(&["image", "inspect", IMAGE])
    }
    fn build_image(&mut self) -> Result<(), Error> {
        let path =
            std::env::temp_dir().join(format!("prw-linux-test-{}.dockerfile", std::process::id()));
        let file = fs::write(&path, dockerfile()).and_then(|()| File::open(&path));
        let _ = fs::remove_file(&path);
        let mut cmd = self.docker(&["build", "-t", IMAGE, "-"]);
        cmd.stdin(file.at("image build failed")?);
        let ended = self.limited(cmd, BUILD, &mut kill);
        if ended.status == 0 {
            Ok(())
        } else {
            Err(Error::Failed(format!(
                "image build failed: {}",
                ended.log.trim().lines().last().unwrap_or("")
            )))
        }
    }
    fn remove(&mut self, name: &str) {
        self.rm(name);
        self.leave_if_stopped();
    }
    fn run(&mut self, name: &str, limit_minutes: u64) -> Ended {
        let mount = format!("{}:/src:ro", self.rust.display());
        let volume = format!("{TARGET_VOLUME}:/target");
        let mut run: Vec<String> = [
            "run",
            "--rm",
            "--name",
            name,
            "-v",
            &mount,
            "-v",
            &volume,
            "-v",
            "prw-linux-registry:/usr/local/cargo/registry",
            "-e",
            "CARGO_TARGET_DIR=/target",
            "-e",
            "RUSTFLAGS=-C link-arg=-fuse-ld=lld",
            "-e",
            "CARGO_BUILD_JOBS=4",
        ]
        .map(String::from)
        .into();
        if let Some(zone) = fs::read_link("/etc/localtime")
            .ok()
            .and_then(|link| zone_of(&link))
        {
            run.extend(["-e".into(), format!("TZ={zone}")]);
        }
        run.extend(["-w", "/src", IMAGE, "sh", "-c"].map(String::from));
        run.push(script());
        let run: Vec<&str> = run.iter().map(String::as_str).collect();
        let ended = self.limited(
            self.docker(&run),
            Duration::from_secs(limit_minutes * 60),
            &mut |client| {
                self.rm(name);
                kill(client);
            },
        );
        let _ = fs::write(self.log.with_extension("out"), &ended.log);
        ended
    }
    fn say(&mut self, line: &str) {
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log);
        let _ = file.and_then(|mut file| writeln!(file, "{line}"));
    }
    fn target_volume_gb(&mut self) -> Option<f64> {
        DockerTarget::new(self.docker.clone()).size_gb()
    }
    fn linux_test_running(&mut self) -> bool {
        DockerTarget::new(self.docker.clone()).running()
    }
    fn remove_target_volume(&mut self) -> Result<(), Error> {
        DockerTarget::new(self.docker.clone()).remove()
    }
}

pub struct InMux {
    pub mux: Box<dyn Tmux>,
    pub name: String,
    pub lane: String,
    pub folder: PathBuf,
    pub log: PathBuf,
    pub command: String,
    pub rest: Vec<String>,
}

pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

impl LinuxJob for InMux {
    fn running(&mut self) -> bool {
        self.mux.has(&self.name)
    }
    fn start(&mut self) {
        let _ = self.log.parent().map(fs::create_dir_all);
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let mut words = vec![shell_quote(&self.folder.display().to_string())];
        words.extend(self.rest.iter().map(|word| shell_quote(word)));
        let command = format!(
            "LANE={} {UTILITY} {} run {} {} --here {}",
            shell_quote(&self.lane),
            shell_quote(&exe.display().to_string()),
            self.command,
            words.join(" "),
            shell_quote(&self.log.display().to_string()),
        );
        self.mux.start(&self.name, &command);
    }
    fn wait(&mut self) -> bool {
        let until = Instant::now() + WAIT;
        while self.running() {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(LOOK);
        }
        true
    }
    fn log(&mut self) -> Option<String> {
        fs::read_to_string(&self.log).ok()
    }
    fn forget(&mut self) {
        let _ = fs::remove_file(&self.log);
    }
    fn say(&mut self, line: &str) {
        println!("{line}");
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let lane = std::env::var("LANE").unwrap_or_default();
    match args {
        [folder] => {
            let folder = resolved(folder);
            let name = container_name(&lane, &folder);
            let log = log_path(tools, &name);
            awaited(&mut InMux {
                mux: mux(tools),
                name,
                lane,
                folder,
                log,
                command: "linux-test".to_string(),
                rest: vec![],
            })
        }
        [folder, here, log] if here == "--here" => {
            run_here(tools, &resolved(folder), &lane, PathBuf::from(log))
        }
        _ => {
            eprintln!("usage: prw-dev run linux-test <worktree>");
            2
        }
    }
}

pub fn resolved(folder: &str) -> PathBuf {
    let path = std::path::absolute(folder).unwrap_or_else(|_| PathBuf::from(folder));
    fs::canonicalize(&path).unwrap_or(path)
}

fn run_here(_tools: &Path, folder: &Path, lane: &str, log: PathBuf) -> i32 {
    let docker = DockerTarget::here().docker;
    trap_signals();
    let mut world = Real {
        docker,
        rust: Cargo::rust_root(folder),
        name: container_name(lane, folder),
        log,
    };
    let last = linux_test(&mut world, lane, folder);
    match SIGNAL.load(Ordering::SeqCst) {
        0 if last == "Linux: green" => 0,
        0 => 1,
        signal => 128 + signal,
    }
}

#[cfg(test)]
#[path = "tests/linuxtest.rs"]
mod tests;
