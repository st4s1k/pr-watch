use super::limited::{self, Ended};
use super::sonarcheck::dashes;
use crate::error::{Error, IoAt};
use crate::ship::cargo::Cargo;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

pub const IMAGE: &str = "prw-linux-test:1";
pub const LIMIT_MINUTES: u64 = 30;
pub const TAIL_LINES: usize = 25;
const ASK: Duration = Duration::from_secs(30);
const BUILD: Duration = Duration::from_secs(15 * 60);
const NEXTEST: &str = "0.9.150";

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

pub fn container_name(lane: &str) -> String {
    let lane = dashes(lane);
    format!(
        "prw-linux-test-{}",
        if lane.is_empty() { "dev" } else { &lane }
    )
}

pub fn linux_test(w: &mut dyn LinuxWorld, lane: &str) -> String {
    if !w.docker_up() {
        return said(w, "Linux: skipped, Docker not running".into());
    }
    let name = container_name(lane);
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
    Ok(if ended.timed_out {
        "Linux: timed out"
    } else if ended.status == 0 {
        "Linux: green"
    } else {
        "Linux: fails"
    }
    .into())
}

fn dockerfile() -> String {
    format!(
        "FROM rust:1\nRUN apt-get update && apt-get install -y --no-install-recommends git pkg-config libssl-dev curl && rm -rf /var/lib/apt/lists/*\n\
         RUN curl -LsSf https://get.nexte.st/{NEXTEST}/linux | tar zxf - -C /usr/local/cargo/bin\n"
    )
}

struct Real {
    docker: PathBuf,
    rust: PathBuf,
    name: String,
    lock: PathBuf,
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
        let run = [
            "run",
            "--rm",
            "--name",
            name,
            "-v",
            &mount,
            "-e",
            "CARGO_TARGET_DIR=/target",
            "-w",
            "/src",
            IMAGE,
            "sh",
            "-c",
            "cargo nextest run && cargo test --doc",
        ];
        self.limited(
            self.docker(&run),
            Duration::from_secs(limit_minutes * 60),
            &mut |client| {
                self.rm(name);
                kill(client);
            },
        )
    }
    fn say(&mut self, line: &str) {
        println!("{line}");
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let [folder] = args else {
        eprintln!("usage: prw-dev run linux-test <worktree>");
        return 2;
    };
    let lane = std::env::var("LANE").unwrap_or_default();
    let folder = std::path::absolute(folder).unwrap_or_else(|_| PathBuf::from(folder));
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
        rust: Cargo::rust_root(&folder),
        name: container_name(&lane),
        lock: slot.0.clone(),
    };
    let last = linux_test(&mut world, &lane);
    match SIGNAL.load(Ordering::SeqCst) {
        0 if last == "Linux: green" => 0,
        0 => 1,
        signal => 128 + signal,
    }
}
