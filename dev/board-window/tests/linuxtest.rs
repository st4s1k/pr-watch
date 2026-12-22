use prw_dev::cmds::limited::Ended;
use prw_dev::cmds::linuxtest::{
    awaited, container_name, linux_test, log_path, parse_docker_size_gb, script, volume_size_gb,
    zone_of, LinuxJob, LinuxWorld,
};
use prw_dev::ship::cargo::Cargo;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

#[derive(PartialEq, Eq)]
enum Containers {
    Idle,
    Running,
}

struct Made {
    status: i32,
    timed_out: bool,
    up: bool,
    image: bool,
    lines: Vec<String>,
    live: BTreeSet<String>,
    built: u32,
    name: String,
    log: String,
    volume_gb: Option<f64>,
    containers: Containers,
    removed_volume: u32,
}

fn made() -> Made {
    Made {
        status: 0,
        timed_out: false,
        up: true,
        image: true,
        lines: vec![],
        live: BTreeSet::new(),
        built: 0,
        name: String::new(),
        log: "a\nb".into(),
        volume_gb: None,
        containers: Containers::Idle,
        removed_volume: 0,
    }
}

impl LinuxWorld for Made {
    fn docker_up(&mut self) -> bool {
        self.up
    }
    fn has_image(&mut self) -> bool {
        self.image
    }
    fn build_image(&mut self) -> Result<(), prw_dev::Error> {
        self.built += 1;
        Ok(())
    }
    fn remove(&mut self, name: &str) {
        self.live.remove(name);
    }
    fn run(&mut self, name: &str, _: u64) -> Ended {
        self.live.insert(name.into());
        self.name = name.into();
        Ended {
            status: self.status,
            timed_out: self.timed_out,
            stopped: false,
            log: self.log.clone(),
        }
    }
    fn say(&mut self, line: &str) {
        self.lines.push(line.into());
    }
    fn target_volume_gb(&mut self) -> Option<f64> {
        self.volume_gb
    }
    fn linux_test_running(&mut self) -> bool {
        self.containers == Containers::Running
    }
    fn remove_target_volume(&mut self) -> Result<(), prw_dev::Error> {
        self.removed_volume += 1;
        self.volume_gb = None;
        Ok(())
    }
}

#[derive(Default)]
struct Job {
    running: bool,
    ends: bool,
    log: Option<String>,
    starts: u32,
    forgets: u32,
    lines: Vec<String>,
}

impl LinuxJob for Job {
    fn running(&mut self) -> bool {
        self.running
    }
    fn start(&mut self) {
        self.starts += 1;
        self.running = true;
    }
    fn wait(&mut self) -> bool {
        self.running = !self.ends;
        self.ends
    }
    fn log(&mut self) -> Option<String> {
        self.log.clone()
    }
    fn forget(&mut self) {
        self.forgets += 1;
        self.log = None;
    }
    fn say(&mut self, line: &str) {
        self.lines.push(line.into());
    }
}

#[test]
fn a_first_call_starts_the_run_and_says_it_still_runs() {
    let mut j = Job::default();
    assert_eq!(awaited(&mut j, "Linux"), 3);
    assert_eq!(j.starts, 1);
    let last = j.lines.last().unwrap();
    assert!(last.starts_with("Linux: still running"), "{last}");
}

#[test]
fn a_call_while_the_run_runs_starts_nothing_and_reports_its_end() {
    let mut j = Job {
        running: true,
        ends: true,
        log: Some("a\nLinux: green\n".into()),
        ..Job::default()
    };
    assert_eq!(awaited(&mut j, "Linux"), 0);
    assert_eq!(j.starts, 0);
    assert_eq!(j.lines, ["a", "Linux: green"]);
    assert_eq!(j.log, None);
}

#[test]
fn a_call_after_the_run_ended_reports_its_log_once() {
    let mut j = Job {
        ends: true,
        log: Some("a\nb\nLinux: fails\n".into()),
        ..Job::default()
    };
    assert_eq!(awaited(&mut j, "Linux"), 1);
    assert_eq!(j.starts, 0);
    assert_eq!(j.lines, ["a", "b", "Linux: fails"]);
    assert_eq!(j.log, None);
}

#[test]
fn a_log_with_no_result_starts_a_new_run() {
    let mut j = Job {
        log: Some("Compiling prw\n".into()),
        ..Job::default()
    };
    assert_eq!(awaited(&mut j, "Linux"), 3);
    assert_eq!((j.forgets, j.starts), (1, 1));
}

#[test]
fn a_run_that_ends_with_no_result_is_never_green() {
    let mut j = Job {
        ends: true,
        ..Job::default()
    };
    assert_eq!(awaited(&mut j, "Linux"), 1);
    let last = j.lines.last().unwrap();
    assert!(last.starts_with("Linux: skipped"), "{last}");
}

#[test]
fn the_copy_gets_a_git_index_and_the_zone_is_the_macs() {
    assert!(
        script().contains("git init -q . && git add -A"),
        "{}",
        script()
    );
    assert_eq!(
        zone_of(Path::new("/var/db/timezone/zoneinfo/Europe/Athens")).as_deref(),
        Some("Europe/Athens")
    );
    assert_eq!(zone_of(Path::new("/etc/UTC")), None);
}

#[test]
fn the_script_runs_every_step_of_the_cloud_check_and_ends_with_the_red_flag() {
    let script = script();
    let steps = Cargo::cloud_steps();
    assert!(
        steps
            .iter()
            .any(|step| step.contains("--manifest-path dev/board-window/Cargo.toml")),
        "{steps:?}"
    );
    for step in &steps {
        assert!(
            script.contains(&format!("{step} || red=1\n")),
            "{step} not in {script}"
        );
    }
    assert!(script.starts_with("mkdir /w && "), "{script}");
    assert!(script.ends_with("exit $red\n"), "{script}");
}

#[test]
fn a_red_run_names_each_failed_test() {
    let mut w = Made {
        status: 1,
        log: "        FAIL [   0.1s] prw-dev::all x::y\n        FAIL [   0.1s] prw-dev::all x::z\n"
            .into(),
        ..made()
    };
    let folder = Path::new("/w/work");
    assert_eq!(linux_test(&mut w, "refactor", folder), "Linux: fails");
    for line in [
        "Linux red: prw-dev::all x::y",
        "Linux red: prw-dev::all x::z",
    ] {
        assert!(w.lines.iter().any(|l| l == line), "{line}: {:?}", w.lines);
    }
}

#[test]
fn green_fails_and_timed_out_leave_no_container() {
    let folder = Path::new("/w/work");
    let mut w = made();
    assert_eq!(linux_test(&mut w, "refactor", folder), "Linux: green");
    assert_eq!(w.lines, ["a", "b", "Linux: green"]);
    assert_eq!(w.name, container_name("refactor", folder));
    assert!(w.live.is_empty());

    let mut bad = Made {
        status: 101,
        ..made()
    };
    assert_eq!(linux_test(&mut bad, "refactor", folder), "Linux: fails");
    assert!(bad.live.is_empty());

    let mut slow = Made {
        timed_out: true,
        status: 137,
        ..made()
    };
    assert_eq!(
        linux_test(&mut slow, "refactor", folder),
        "Linux: timed out"
    );
    assert!(slow.live.is_empty());
}

#[test]
fn the_image_is_built_once_and_docker_down_skips() {
    let folder = Path::new("/w/work");
    let mut w = Made {
        image: false,
        ..made()
    };
    linux_test(&mut w, "refactor", folder);
    assert_eq!(w.built, 1);
    let mut there = made();
    linux_test(&mut there, "refactor", folder);
    assert_eq!(there.built, 0);
    let mut down = Made {
        up: false,
        ..made()
    };
    assert_eq!(
        linux_test(&mut down, "refactor", folder),
        "Linux: skipped, Docker not running"
    );
    assert_eq!(down.name, "");
}

#[test]
fn parse_docker_size_and_volume_json() {
    assert_eq!(parse_docker_size_gb("0B"), Some(0.0));
    assert!((parse_docker_size_gb("500MB").unwrap() - 0.5).abs() < 1e-6);
    assert!((parse_docker_size_gb("16.2GB").unwrap() - 16.2).abs() < 1e-6);
    assert!((parse_docker_size_gb("1.5TB").unwrap() - 1500.0).abs() < 1e-3);
    assert!((parse_docker_size_gb("1GiB").unwrap() - 1.073_741_824).abs() < 1e-6);
    assert!((parse_docker_size_gb("1MiB").unwrap() - 0.001_048_576).abs() < 1e-9);
    assert!((parse_docker_size_gb("1024KiB").unwrap() - 0.001_048_576).abs() < 1e-9);
    assert_eq!(parse_docker_size_gb("bad"), None);

    let json = r#"[{"Name":"prw-linux-registry","Size":"1.2GB"},{"Name":"prw-linux-target","Size":"16.2GB"}]"#;
    assert!((volume_size_gb(json, "prw-linux-target").unwrap() - 16.2).abs() < 1e-6);
    assert_eq!(volume_size_gb(json, "missing"), None);
    assert_eq!(volume_size_gb("not json", "prw-linux-target"), None);
}

#[test]
fn target_volume_cap_removes_over_15_gb_unless_container_running() {
    let folder = Path::new("/w/work");
    let mut over = Made {
        volume_gb: Some(18.0),
        ..made()
    };
    assert_eq!(linux_test(&mut over, "refactor", folder), "Linux: green");
    assert_eq!(over.removed_volume, 1);
    assert_eq!(over.lines.last().map(String::as_str), Some("Linux: green"));
    assert!(
        over.lines
            .iter()
            .any(|l| l.contains("removed prw-linux-target volume")),
        "{:?}",
        over.lines
    );

    let mut under = Made {
        volume_gb: Some(12.0),
        ..made()
    };
    assert_eq!(linux_test(&mut under, "refactor", folder), "Linux: green");
    assert_eq!(under.removed_volume, 0);

    let mut running = Made {
        volume_gb: Some(18.0),
        containers: Containers::Running,
        ..made()
    };
    assert_eq!(linux_test(&mut running, "refactor", folder), "Linux: green");
    assert_eq!(running.removed_volume, 0);
}

#[test]
fn container_name_of_a_lane() {
    let clean = container_name("Ru.st:1", Path::new("/w/tools.1"));
    assert!(
        clean.starts_with("prw-linux-test-Ru-st-1-tools-1-"),
        "{clean}"
    );
    assert!(!clean.contains('.') && !clean.contains(':'), "{clean}");
    let dev = container_name("", Path::new("/w/work"));
    assert!(dev.starts_with("prw-linux-test-dev-work-"), "{dev}");
}

#[test]
fn two_folders_on_the_same_lane_get_separate_sessions_and_logs() {
    let tools_2 = container_name("tools", Path::new("/w/tools-2"));
    let tools_3 = container_name("tools", Path::new("/w/tools-3"));
    assert_ne!(tools_2, tools_3);
    assert_ne!(
        container_name("tools", Path::new("/a/work")),
        container_name("tools", Path::new("/b/work"))
    );
    assert_ne!(
        log_path(Path::new("/t"), &tools_2),
        log_path(Path::new("/t"), &tools_3)
    );
}

struct StandIn {
    root: PathBuf,
}

impl StandIn {
    fn new(name: &str, run_body: &str) -> StandIn {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("linuxtest-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["bin", "live", "work/rust", "tools/state"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let live = root.join("live").display().to_string();
        let script = format!(
            "#!/bin/bash\ncase \"$1\" in\n  info|image) exit 0 ;;\n  rm) kill \"$(cat \"{live}/$3\" 2>/dev/null)\" 2>/dev/null; rm -f \"{live}/$3\"; exit 0 ;;\n  run) shift; [ \"$1\" = --rm ] || {{ echo no --rm >&2; exit 9; }}; echo $$ > \"{live}/$3\"\n       {run_body} ;;\nesac\n"
        );
        let docker = root.join("bin/docker");
        fs::write(&docker, script).unwrap();
        fs::set_permissions(&docker, fs::Permissions::from_mode(0o755)).unwrap();
        StandIn { root }
    }

    fn start(&self) -> Child {
        Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "linux-test"])
            .arg(self.root.join("work"))
            .arg("--here")
            .arg(self.log())
            .env("PRW_DOCKER", self.root.join("bin/docker"))
            .env("HOME", &self.root)
            .env("LANE", "refactor")
            .env("PR_WATCH_TOOLS", self.root.join("tools"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    fn log(&self) -> PathBuf {
        self.root.join("linux.log")
    }

    fn ended(&self) -> (Option<i32>, String) {
        let status = self.start().wait().unwrap();
        (status.code(), fs::read_to_string(self.log()).unwrap())
    }

    fn live(&self) -> Vec<String> {
        fs::read_dir(self.root.join("live"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect()
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_command_ends_green_or_fails_with_no_container_left() {
    let green = StandIn::new("green", "echo test ok; exit 0");
    let (code, said) = green.ended();
    assert_eq!(code, Some(0), "{said}");
    assert!(said.ends_with("test ok\nLinux: green\n"), "{said}");
    assert_eq!(green.live(), Vec::<String>::new());
    assert!(
        !green.root.join(".cargo/prw-test.lock").exists(),
        "the cargo lock is let go"
    );

    let fails = StandIn::new("fails", "echo boom; exit 101");
    let (code, said) = fails.ended();
    assert_eq!(code, Some(1), "{said}");
    assert!(said.ends_with("boom\nLinux: fails\n"), "{said}");
    assert_eq!(fails.live(), Vec::<String>::new());
    let whole = fs::read_to_string(fails.log().with_extension("out")).unwrap();
    assert_eq!(whole, "boom\n", "the whole output is kept");
}

struct Kept(Child);

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn sigterm_removes_the_container_and_the_lock() {
    let s = StandIn::new("stop", "exec sleep 30");
    let mut child = Kept(s.start());
    let work = fs::canonicalize(s.root.join("work")).unwrap();
    let container = s.root.join("live").join(container_name("refactor", &work));
    for _ in 0..200 {
        if container.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(container.exists(), "the container was started and named");
    assert!(
        !s.root.join(".cargo/prw-test.lock").exists(),
        "linux-test takes no Mac cargo slot"
    );
    unsafe { libc::kill(child.0.id().cast_signed(), libc::SIGTERM) };
    let status = child.0.wait().unwrap();
    assert_eq!(s.live(), Vec::<String>::new());
    assert!(!s.root.join(".cargo/prw-test.lock").exists());
    assert_eq!(status.code(), Some(143));
}
