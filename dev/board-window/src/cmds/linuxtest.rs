use super::devhome::DevHome;
use super::devsetup::NEXTEST;
use super::limited::{self, Ended};
use crate::control::{RealTmux, Tmux};
use crate::error::{Error, IoAt};
use crate::ship::cargo::Cargo;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

pub const IMAGE: &str = "prw-linux-test:6";
const RUST: &str = "1.99.1";
pub const LIMIT_MINUTES: u64 = 60;
pub const TAIL_LINES: usize = 25;
const ASK: Duration = Duration::from_secs(30);
const BUILD: Duration = Duration::from_mins(15);
pub const WAIT: Duration = Duration::from_mins(8);
const LOOK: Duration = Duration::from_secs(10);
const ENDED: &str = "Linux: ";
const STILL: i32 = 3;
pub const SCRIPT: &str = "\
mkdir /w && tar -C /src --exclude=target --exclude=.git -cf - . | tar -C /w -xmf - && cd /w && git init -q . && git add -A || exit 1
export PR_WATCH_TOOLS=/w/dev
red=0
cargo nextest run --no-fail-fast || red=1
cargo test --doc || red=1
cargo clippy -p prw-window --features dev --all-targets -- -D warnings -A clippy::unwrap_used -A clippy::expect_used || red=1
cargo nextest run --no-fail-fast -p prw-window --features dev || red=1
cargo clippy --manifest-path dev/board-window/Cargo.toml --all-targets -- -D warnings -A clippy::unwrap_used -A clippy::expect_used || red=1
cargo nextest run --no-fail-fast --manifest-path dev/board-window/Cargo.toml || red=1
exit $red
";

static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn signalled(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
}

pub trait LinuxWorld {
    fn docker_up(&mut self) -> bool;
    fn has_image(&mut self) -> bool;
    fn build_image(&mut self) -> Result<(), Error>;
    fn remove(&mut self, name: &str);
    fn run(&mut self, name: &str, limit_minutes: u64) -> Ended;
    fn say(&mut self, line: &str);
}

pub trait LinuxJob {
    fn running(&mut self) -> bool;
    fn start(&mut self);
    fn wait(&mut self) -> bool;
    fn log(&mut self) -> Option<String>;
    fn forget(&mut self);
    fn say(&mut self, line: &str);
}

fn result_of(log: &str) -> Option<&str> {
    log.lines().last().filter(|line| line.starts_with(ENDED))
}

pub fn awaited(j: &mut dyn LinuxJob) -> i32 {
    if !j.running() && j.log().as_deref().and_then(result_of).is_none() {
        j.forget();
        j.start();
    }
    if !j.wait() {
        j.say("Linux: still running, run the same command again to wait");
        return STILL;
    }
    let log = j.log().unwrap_or_default();
    for line in log.lines() {
        j.say(line);
    }
    let last = result_of(&log);
    if last.is_none() {
        j.say("Linux: skipped, the run ended with no result");
    }
    j.forget();
    i32::from(last != Some("Linux: green"))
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
    let lane = safe_part(lane);
    let lane = if lane.is_empty() { "dev" } else { &lane };
    let leaf = folder
        .file_name()
        .and_then(|name| name.to_str())
        .map(safe_part)
        .unwrap_or_default();
    let tag = path_tag(folder);
    if leaf.is_empty() {
        format!("prw-linux-test-{lane}-{tag}")
    } else {
        format!("prw-linux-test-{lane}-{leaf}-{tag}")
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
    let last = said(w, last);
    w.remove(&name);
    last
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
    format!(
        "FROM rust:{RUST}\nRUN apt-get update && apt-get install -y --no-install-recommends git pkg-config libssl-dev curl lld lsof procps zsh rsync && rm -rf /var/lib/apt/lists/*\n\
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
    lock: PathBuf,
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
            let _ = fs::remove_dir_all(&self.lock);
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
        let mut run: Vec<String> = [
            "run",
            "--rm",
            "--name",
            name,
            "-v",
            &mount,
            "-v",
            "prw-linux-target:/target",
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
        run.extend(["-w", "/src", IMAGE, "sh", "-c", SCRIPT].map(String::from));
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
}

struct InTmux {
    name: String,
    lane: String,
    folder: PathBuf,
    log: PathBuf,
}

impl LinuxJob for InTmux {
    fn running(&mut self) -> bool {
        RealTmux.has(&self.name)
    }
    fn start(&mut self) {
        let _ = self.log.parent().map(fs::create_dir_all);
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let _ = Command::new("tmux")
            .args(["new-session", "-d", "-s", &self.name, "-e"])
            .arg(format!("LANE={}", self.lane))
            .arg(exe)
            .args(["run", "linux-test"])
            .arg(&self.folder)
            .arg("--here")
            .arg(&self.log)
            .stdin(Stdio::null())
            .status();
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
            awaited(&mut InTmux {
                name,
                lane,
                folder,
                log,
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

fn resolved(folder: &str) -> PathBuf {
    let path = std::path::absolute(folder).unwrap_or_else(|_| PathBuf::from(folder));
    fs::canonicalize(&path).unwrap_or(path)
}

fn run_here(tools: &Path, folder: &Path, lane: &str, log: PathBuf) -> i32 {
    let docker = std::env::var_os("PRW_DOCKER")
        .map_or_else(|| PathBuf::from("/usr/local/bin/docker"), PathBuf::from);
    let what = format!(
        "Linux tests of {}",
        folder
            .file_name()
            .unwrap_or(folder.as_os_str())
            .to_string_lossy()
    );
    let slot = crate::ship::world::Real::at(tools, "").take_slot(
        &Cargo::slots_in(&Cargo::home())[0],
        &what,
        &format!("runs {what}"),
        None,
    );
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        unsafe {
            libc::signal(
                signal,
                signalled as extern "C" fn(libc::c_int) as libc::sighandler_t,
            )
        };
    }
    let mut world = Real {
        docker,
        rust: Cargo::rust_root(folder),
        name: container_name(lane, folder),
        lock: slot.0.clone(),
        log,
    };
    let last = linux_test(&mut world, lane, folder);
    match SIGNAL.load(Ordering::SeqCst) {
        0 if last == "Linux: green" => 0,
        0 => 1,
        signal => 128 + signal,
    }
}
