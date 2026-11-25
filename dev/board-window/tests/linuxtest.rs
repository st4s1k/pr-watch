// The Linux test command (src/cmds/linuxtest.rs): a normal end, a failure and a timeout each leave no container, the
// container is the one named prw-linux-test-<lane>, and the image is built only when missing. Then the real program with a
// stand-in docker: green, fails, and a SIGTERM that removes the container and the cargo lock before it exits.
use prw_dev::cmds::limited::Ended;
use prw_dev::cmds::linuxtest::{container_name, linux_test, LinuxWorld};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// Docker as made up: a run puts its container in `live`, a remove takes it out
struct Made {
    status: i32,
    timed_out: bool,
    up: bool,
    image: bool,
    lines: Vec<String>,
    live: BTreeSet<String>,
    built: u32,
    name: String,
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
            log: "a\nb".into(),
        }
    }
    fn say(&mut self, line: &str) {
        self.lines.push(line.into());
    }
}

#[test]
fn green_fails_and_timed_out_leave_no_container() {
    let mut w = made();
    assert_eq!(linux_test(&mut w, "refactor"), "Linux: green");
    assert_eq!(w.lines, ["a", "b", "Linux: green"]); // the log's tail first
    assert_eq!(w.name, "prw-linux-test-refactor");
    assert!(w.live.is_empty());

    let mut bad = Made {
        status: 101,
        ..made()
    };
    assert_eq!(linux_test(&mut bad, "refactor"), "Linux: fails");
    assert!(bad.live.is_empty());

    let mut slow = Made {
        timed_out: true,
        status: 137,
        ..made()
    };
    assert_eq!(linux_test(&mut slow, "refactor"), "Linux: timed out");
    assert!(slow.live.is_empty());
}

#[test]
fn the_image_is_built_once_and_docker_down_skips() {
    let mut w = Made {
        image: false,
        ..made()
    };
    linux_test(&mut w, "refactor");
    assert_eq!(w.built, 1);
    let mut there = made();
    linux_test(&mut there, "refactor");
    assert_eq!(there.built, 0); // only when missing
    let mut down = Made {
        up: false,
        ..made()
    };
    assert_eq!(
        linux_test(&mut down, "refactor"),
        "Linux: skipped, Docker not running"
    );
    assert_eq!(down.name, ""); // nothing ran
}

#[test]
fn container_name_of_a_lane() {
    assert_eq!(container_name("Ru st/1"), "prw-linux-test-Ru-st-1");
    assert_eq!(container_name(""), "prw-linux-test-dev");
}

/// A stand-in docker: it keeps each container as a file in live/ holding the pid of its `run`; `rm` ends that `run`, as
/// docker rm -f ends the container and with it the docker run client. HOME is the test's own, so the command takes its own
/// cargo lock (~/.cargo/prw-test.lock), never the one a runner's cargo test holds on this Mac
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

    /// The real program's `run linux-test` on the stand-in's work folder
    fn start(&self) -> Child {
        Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "linux-test"])
            .arg(self.root.join("work"))
            .env("PRW_DOCKER", self.root.join("bin/docker"))
            .env("HOME", &self.root)
            .env("LANE", "refactor")
            .env("PR_WATCH_TOOLS", self.root.join("tools"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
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
    let out = green.start().wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.ends_with("test ok\nLinux: green\n"), "{said}");
    assert!(green.live().is_empty());
    assert!(
        !green.root.join(".cargo/prw-test.lock").exists(),
        "the cargo lock is let go"
    );

    let fails = StandIn::new("fails", "echo boom; exit 101");
    let out = fails.start().wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.ends_with("boom\nLinux: fails\n"), "{said}");
    assert!(fails.live().is_empty());
}

/// A child that is killed when the test leaves it running
struct Kept(Child);

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn sigterm_removes_the_container_and_the_lock() {
    let s = StandIn::new("stop", "exec sleep 30"); // exec: the recorded pid is the sleep itself
    let mut child = Kept(s.start());
    let container = s.root.join("live/prw-linux-test-refactor");
    for _ in 0..200 {
        if container.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(container.exists(), "the container was started and named");
    assert!(
        s.root.join(".cargo/prw-test.lock").exists(),
        "the cargo lock is held while it runs"
    );
    // SAFETY: SIGTERM to the child this test started and still holds
    unsafe { libc::kill(child.0.id() as i32, libc::SIGTERM) };
    let status = child.0.wait().unwrap();
    assert!(s.live().is_empty());
    assert!(!s.root.join(".cargo/prw-test.lock").exists());
    assert_eq!(status.code(), Some(143));
}
