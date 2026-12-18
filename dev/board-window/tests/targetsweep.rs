use prw_dev::buildsdisk::{BuildsDisk, CompactReport, COMPACTED_MARK};
use prw_dev::cmds::targetsweep::{TargetSweep, World};
use prw_dev::reader::procs::Proc;
use prw_dev::reader::stuck::{self, Tone};
use prw_dev::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

fn failed_row(key: &str, state: &std::path::Path) -> Option<stuck::StuckRow> {
    stuck::failed_marks(state)
        .into_iter()
        .find(|row| row.key == key)
}

const HOUR: u64 = 3600;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("target-sweep-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("clone/dev/state")).unwrap();
    dir
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn args(w: &[&str]) -> Vec<String> {
    w.iter().map(std::string::ToString::to_string).collect()
}

fn log(tools: &Path) -> Vec<String> {
    fs::read_to_string(tools.join("state/queue.log"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

#[derive(PartialEq, Eq)]
enum Containers {
    Idle,
    Running,
}

struct Gives {
    target: PathBuf,
    gb: f64,
    on_builds: bool,
}

impl Gives {
    fn back(gives: &[Gives], on_builds: bool) -> f64 {
        gives
            .iter()
            .filter(|g| g.on_builds == on_builds && !g.target.exists())
            .map(|g| g.gb)
            .sum()
    }
}

struct Fake {
    gives: Vec<Gives>,
    procs: Result<Vec<Proc>, String>,
    cwds: Result<Vec<(String, PathBuf)>, String>,
    free: f64,
    now: SystemTime,
    builds: PathBuf,
    compacted: std::cell::Cell<u32>,
    image: std::cell::Cell<f64>,
    used: f64,
    want: PathBuf,
    refused: bool,
    stuck: bool,
    forced: bool,
    recreate_err: Option<&'static str>,
    rebuilt: std::cell::Cell<u32>,
    want_at_recreate: std::cell::Cell<bool>,
    builds_free: Option<f64>,
    starts_later: Option<PathBuf>,
    cwd_reads: std::cell::Cell<u32>,
    shrink_by: Option<f64>,
    linux_target_gb: Option<f64>,
    containers: Containers,
    linux_removed: std::cell::Cell<u32>,
}

impl World for Fake {
    fn builds_disk(&self) -> PathBuf {
        self.builds.clone()
    }
    fn builds_mounted(&self) -> bool {
        self.builds.is_dir()
    }
    fn compact_builds(&self) -> Result<CompactReport, Error> {
        self.compacted.set(self.compacted.get() + 1);
        if self.refused {
            return Err(Error::Failed("hdiutil detach: busy".into()));
        }
        let before_gb = self.image.get();
        if let Some(by) = self.shrink_by {
            self.image.set((before_gb - by).max(self.used));
        } else if !self.stuck {
            self.image.set(self.used + 1.0);
        }
        Ok(CompactReport {
            before_gb,
            after_gb: self.image.get(),
            forced_detach: self.forced,
            ..CompactReport::default()
        })
    }
    fn recreate_builds(&self) -> Result<CompactReport, Error> {
        self.want_at_recreate.set(self.want.exists());
        self.rebuilt.set(self.rebuilt.get() + 1);
        if let Some(why) = self.recreate_err {
            return Err(Error::Failed(why.into()));
        }
        let before_gb = self.image.get();
        self.image.set(self.used + 1.0);
        Ok(CompactReport {
            before_gb,
            after_gb: self.image.get(),
            forced_detach: self.forced,
            rebuilt: true,
            ..CompactReport::default()
        })
    }
    fn builds_used_gb(&self) -> f64 {
        self.used
    }
    fn builds_free_gb(&self) -> Option<f64> {
        self.builds_free
            .map(|gb| gb + Gives::back(&self.gives, true))
    }
    fn builds_waste_gb(&self) -> f64 {
        if !self.builds_mounted() {
            return 0.0;
        }
        (self.image.get() - self.used).max(0.0)
    }
    fn builds_image_gb(&self) -> f64 {
        self.image.get()
    }
    fn builds_want(&self) -> PathBuf {
        self.want.clone()
    }
    fn procs(&self) -> Result<Vec<Proc>, Error> {
        self.procs.clone().map_err(Error::Failed)
    }
    fn cwds(&self) -> Result<Vec<(String, PathBuf)>, Error> {
        let mut cwds = self.cwds.clone().map_err(Error::Failed)?;
        if self.cwd_reads.replace(self.cwd_reads.get() + 1) > 0 {
            cwds.extend(self.starts_later.clone().map(|cwd| ("7".into(), cwd)));
        }
        Ok(cwds)
    }
    fn free_gb(&self, at: &Path) -> f64 {
        let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if real(at).starts_with(real(&self.builds)) {
            return self.builds_free_gb().unwrap_or(100.0);
        }
        self.free + Gives::back(&self.gives, false) + Gives::back(&self.gives, true)
    }
    fn now(&self) -> SystemTime {
        self.now
    }
    fn linux_target_gb(&self) -> Option<f64> {
        self.linux_target_gb
    }
    fn linux_test_running(&self) -> bool {
        self.containers == Containers::Running
    }
    fn remove_linux_target(&self) -> Result<(), Error> {
        self.linux_removed.set(self.linux_removed.get() + 1);
        Ok(())
    }
}

fn idle(hours: u64) -> Fake {
    Fake {
        gives: vec![],
        procs: Ok(vec![]),
        cwds: Ok(vec![]),
        free: 100.0,
        now: SystemTime::now() + Duration::from_secs(hours * HOUR),
        builds: PathBuf::from("/var/empty"),
        compacted: std::cell::Cell::default(),
        image: std::cell::Cell::default(),
        used: 0.0,
        want: PathBuf::from("/var/empty/no-want"),
        refused: false,
        stuck: false,
        forced: false,
        recreate_err: None,
        rebuilt: std::cell::Cell::default(),
        want_at_recreate: std::cell::Cell::default(),
        builds_free: Some(50.0),
        starts_later: None,
        cwd_reads: std::cell::Cell::default(),
        shrink_by: None,
        linux_target_gb: None,
        containers: Containers::Idle,
        linux_removed: std::cell::Cell::default(),
    }
}

fn proc(pid: &str, command: &str) -> Proc {
    Proc {
        pid: pid.into(),
        ppid: "1".into(),
        secs: 10,
        command: command.into(),
    }
}

fn folder(at: &Path) -> PathBuf {
    put(&at.join("src/main.rs"), "fn main() {}\n");
    put(&at.join("target/debug/deps/libx.rlib"), "x");
    put(
        &at.join("dev/board-window/target/debug/deps/liby.rlib"),
        "y",
    );
    at.to_path_buf()
}

fn cargo(ws: &Path, what: &[&str]) {
    let cargo = PathBuf::from(std::env::var("HOME").unwrap()).join(".cargo/bin/cargo");
    let ran = Command::new(cargo)
        .args(what)
        .current_dir(ws)
        .env("CARGO_INCREMENTAL", "0")
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "cargo {what:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

fn rlib(ws: &Path, name: &str) -> bool {
    fs::read_dir(ws.join("target/debug/deps"))
        .unwrap()
        .flatten()
        .any(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            file.starts_with(&format!("lib{name}-"))
                && e.path().extension().is_some_and(|ext| ext == "rlib")
        })
}

fn app(ws: &Path, gone: bool) {
    let dep = if gone {
        "gone = { path = \"../gone\" }\n"
    } else {
        ""
    };
    put(&ws.join("app/Cargo.toml"), &format!("[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nkept = {{ path = \"../kept\" }}\n{dep}"));
    let call = if gone { "    gone::two();\n" } else { "" };
    put(
        &ws.join("app/src/main.rs"),
        &format!("fn main() {{\n    kept::one();\n{call}}}\n"),
    );
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: cargo-sweep is installed on the Mac only"
)]
fn a_dependency_three_builds_used_stays_and_a_dropped_one_goes() {
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    assert!(
        home.join(".cargo/bin/cargo-sweep").exists(),
        "cargo-sweep is not installed: prw-dev run setup rust"
    );
    let dir = temp("real");
    let tools = dir.join("clone/dev");
    let ws = dir.join("ws");
    put(
        &ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\", \"kept\", \"gone\"]\nresolver = \"2\"\n",
    );
    for (name, f) in [("kept", "one"), ("gone", "two")] {
        put(
            &ws.join(format!("{name}/Cargo.toml")),
            &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        );
        put(
            &ws.join(format!("{name}/src/lib.rs")),
            &format!("pub fn {f}() {{}}\n"),
        );
    }
    app(&ws, true);
    let folder = ws.display().to_string();
    let item = |change: &dyn Fn()| {
        std::thread::sleep(Duration::from_millis(1100));
        TargetSweep::run(&tools, &args(&["stamp", &folder])).unwrap();
        change();
        TargetSweep::run(&tools, &args(&["used", &folder])).unwrap();
    };
    cargo(&ws, &["build", "-q", "-p", "app"]);
    item(&|| cargo(&ws, &["build", "-q", "-p", "app"]));
    assert!(
        rlib(&ws, "kept") && rlib(&ws, "gone"),
        "a build that changed nothing keeps what it read"
    );
    app(&ws, false);
    item(&|| cargo(&ws, &["build", "-q", "-p", "app"]));
    assert!(
        rlib(&ws, "kept"),
        "a dependency the third build used is kept"
    );
    assert!(
        !rlib(&ws, "gone"),
        "a dependency the build no longer uses is gone"
    );
    item(&|| ());
    assert!(rlib(&ws, "kept"), "an item with no build deletes nothing");
    assert!(
        !ws.join("sweep.timestamp").exists() && !ws.join("target/sweep.timestamp").exists(),
        "no stamp is left"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_target_being_deleted_is_not_uncommitted_work() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for target in [
        "target",
        "dev/board-window/target",
        "rust/target",
        "dev/ticketboard/crates/ticketboard/target",
    ] {
        let left = format!("{target}.gone/debug/old.rlib");
        let ignored = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["check-ignore", "-q", &left])
            .status()
            .unwrap();
        assert!(ignored.success(), "git shows {left}");
    }
}

#[test]
fn an_ended_worktree_keeps_no_target() {
    let dir = temp("drop");
    let tools = dir.join("clone/dev");
    let tree = folder(&dir.join("clone/.claude/worktrees/agent-a1"));
    put(&tree.join("target.gone/debug/old.rlib"), "o");
    assert_eq!(
        TargetSweep::hook_tree(
            &tools,
            r#"{"agent_id": "a1", "hook_event_name": "SubagentStop"}"#
        ),
        Some(tree.clone())
    );
    assert_eq!(
        TargetSweep::hook_tree(&tools, r#"{"agent_id": "../../x"}"#),
        None
    );
    let me = format!("prw-dev run target-sweep drop {}", tree.display());
    let w = Fake {
        procs: Ok(vec![Proc {
            pid: std::process::id().to_string(),
            ppid: "1".into(),
            secs: 1,
            command: me,
        }]),
        ..idle(0)
    };
    TargetSweep::drop_at(&w, &tools, &tree);
    assert!(
        !tree.join("target").exists()
            && !tree.join("dev/board-window/target").exists()
            && !tree.join("target.gone").exists()
    );
    assert!(tree.join("src/main.rs").exists());
    assert_eq!(
        log(&tools).len(),
        2,
        "one line per target/, the leftover in its own: {:?}",
        log(&tools)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_build_that_starts_while_the_net_deletes_keeps_its_folder() {
    let dir = temp("starts-later");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let first = folder(&work.join("first"));
    let second = folder(&work.join("second"));
    let w = Fake {
        starts_later: Some(fs::canonicalize(&second).unwrap()),
        ..idle(25)
    };
    TargetSweep::net_at(&w, &tools, &[work]);
    assert!(!first.join("target").exists());
    assert!(second.join("target").exists());
    assert!(second.join("dev/board-window/target").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: the builds disk is the Mac's"
)]
fn the_net_deletes_by_idle_time_and_free_disk() {
    let dir = temp("net");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let roots = [work.clone(), dir.join("clone/.claude/worktrees")];
    let old = folder(&work.join("old"));
    TargetSweep::net_at(&idle(25), &tools, &roots);
    assert!(!old.join("target").exists(), "idle 25 h: deleted");
    let young = folder(&work.join("young"));
    TargetSweep::net_at(&idle(23), &tools, &roots);
    assert!(
        young.join("target").exists(),
        "idle 23 h, 100 GB free: kept"
    );
    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            ..idle(23)
        },
        &tools,
        &roots,
    );
    assert!(
        !young.join("target").exists(),
        "idle 23 h, 20 GB free: deleted"
    );
    let said = log(&tools);
    assert_eq!(said.len(), 4, "one line per delete: {said:?}");
    assert!(
        said[0].contains(&format!(
            "target-sweep: deleted {}",
            old.join("target").display()
        )),
        "{said:?}"
    );
    assert!(
        said[..2]
            .iter()
            .all(|l| l.contains(" GB freed (idle 25 h)")),
        "{said:?}"
    );
    assert!(
        said[2..]
            .iter()
            .all(|l| l.contains(" GB freed (free disk 20 GB)")),
        "{said:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs a user that is not root")]
fn a_check_that_fails_keeps_the_folder() {
    let dir = temp("inuse");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let roots = [work.clone()];
    let one = folder(&work.join("one"));
    TargetSweep::net_at(
        &Fake {
            procs: Err("ps: exit 1".into()),
            ..idle(25)
        },
        &tools,
        &roots,
    );
    assert!(one.join("target").exists(), "ps failed: kept");
    TargetSweep::net_at(
        &Fake {
            cwds: Err("lsof: exit 1".into()),
            ..idle(25)
        },
        &tools,
        &roots,
    );
    assert!(one.join("target").exists(), "lsof failed: kept");
    TargetSweep::net_at(
        &Fake {
            cwds: Ok(vec![("41".into(), one.join("target/debug"))]),
            ..idle(72)
        },
        &tools,
        &roots,
    );
    assert!(
        one.join("target").exists(),
        "a process works in it, 3 days old: kept"
    );
    let named = format!(
        "cargo nextest run --manifest-path {}/dev/board-window/Cargo.toml",
        one.display()
    );
    TargetSweep::net_at(
        &Fake {
            procs: Ok(vec![proc("42", &named)]),
            ..idle(72)
        },
        &tools,
        &roots,
    );
    assert!(
        one.join("target").exists(),
        "a process names it, 3 days old: kept"
    );
    fs::set_permissions(&one, fs::Permissions::from_mode(0o000)).unwrap();
    TargetSweep::net_at(&idle(25), &tools, &roots);
    fs::set_permissions(&one, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        one.join("target").exists(),
        "a folder it cannot enter: kept"
    );
    assert!(log(&tools).is_empty(), "{:?}", log(&tools));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_ended_worktree_keeps_no_target_on_the_builds_disk_either() {
    let dir = temp("droptwin");
    let tools = dir.join("clone/dev");
    let tree = folder(&dir.join("pr-watch-work/dev"));
    let twin = folder(&dir.join("builds/dev"));
    TargetSweep::drop_at(
        &Fake {
            builds: dir.join("builds"),
            ..idle(0)
        },
        &tools,
        &tree,
    );
    assert!(
        !tree.join("target").exists()
            && !twin.join("target").exists()
            && !twin.join("dev/board-window/target").exists()
    );
    assert_eq!(
        log(&tools).len(),
        4,
        "one line per target/: {:?}",
        log(&tools)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_net_sweeps_a_twin_with_its_work_folder_and_one_without_only_when_idle() {
    let dir = temp("nettwin");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let roots = [work.clone()];
    let work_dev = folder(&work.join("dev"));
    let twin = folder(&builds.join("dev"));
    let alone = folder(&builds.join("gone"));
    let w = |hours: u64, free: f64| Fake {
        builds: builds.clone(),
        free,
        ..idle(hours)
    };
    TargetSweep::net_at(&w(23, 100.0), &tools, &roots);
    assert!(work_dev.join("target").exists(), "100 GB free, 23 h idle");
    assert!(
        twin.join("target").exists(),
        "100 GB free, 23 h idle: builds-disk twin stays"
    );
    assert!(
        alone.join("target").exists(),
        "100 GB free, 23 h idle: orphan twin stays"
    );
    TargetSweep::net_at(&w(25, 100.0), &tools, &roots);
    assert!(
        !twin.join("target").exists()
            && !alone.join("target").exists()
            && !alone.join("dev/board-window/target").exists(),
        "idle 25 h: deleted"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_net_deletes_a_stale_target_beside_a_fresh_one() {
    let dir = temp("net-stale");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let roots = [work.clone(), dir.join("clone/.claude/worktrees")];
    let both = folder(&work.join("both"));
    let fresh = fs::File::options()
        .append(true)
        .open(both.join("target/debug/deps/libx.rlib"))
        .unwrap();
    fresh
        .set_modified(SystemTime::now() + Duration::from_secs(25 * HOUR))
        .unwrap();
    TargetSweep::net_at(&idle(25), &tools, &roots);
    assert!(
        !both.join("dev/board-window/target").exists(),
        "the old target goes"
    );
    assert!(both.join("target").exists(), "the fresh one stays");
    let _ = fs::remove_dir_all(&dir);
}

fn wasting(dir: &Path, image: f64, free: f64) -> Fake {
    let builds = dir.join("builds");
    fs::create_dir_all(&builds).unwrap();
    Fake {
        free,
        builds,
        image: std::cell::Cell::new(image),
        used: 6.9,
        want: dir.join("want"),
        ..idle(0)
    }
}

#[test]
fn the_state_of_2026_11_30_compacts() {
    let dir = temp("waste-1130");
    let tools = dir.join("clone/dev");
    let work = folder(&dir.join("work/dev"));
    let w = Fake {
        cwds: Ok(vec![("7".into(), fs::canonicalize(&work).unwrap())]),
        ..wasting(&dir, 200.0, 15.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(
        w.compacted.get(),
        1,
        "a session in a work folder is no build"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn waste_over_50_gb_compacts_with_room_on_the_main_disk() {
    let dir = temp("waste-room");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 200.0, 200.0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    assert!(tools.join("state").join(COMPACTED_MARK).exists());
    assert!(
        log(&tools).iter().any(|l| l.contains(
            "builds disk: compacted, main disk 200 GB free, 192 of 193 GB waste given back"
        )),
        "{:?}",
        log(&tools)
    );
    assert!(!w.want.exists(), "the builds go on");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_build_on_the_disk_sets_the_want_and_waits() {
    let dir = temp("waste-busy");
    let tools = dir.join("clone/dev");
    let mut w = wasting(&dir, 200.0, 200.0);
    let rustc = format!("rustc --out-dir {}/dev/target", w.builds.display());
    w.procs = Ok(vec![proc("42", &rustc)]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 0, "a running build is never stopped");
    assert!(w.want.exists(), "new builds wait");
    w.procs = Ok(vec![]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1, "a want does not wait for the hour");
    assert!(!w.want.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_cargo_run_that_names_no_path_on_the_disk_holds_the_compact() {
    let dir = temp("waste-cargo");
    let tools = dir.join("clone/dev");
    let mut w = wasting(&dir, 200.0, 200.0);
    let nextest = "/Users/x/.cargo/bin/cargo-nextest nextest run --no-fail-fast";
    w.procs = Ok(vec![proc("42", nextest)]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(
        w.compacted.get(),
        0,
        "a running test run keeps its binaries"
    );
    assert!(w.want.exists(), "new builds wait");
    w.procs = Ok(vec![]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_live_runner_session_holds_the_compact_even_between_cargo_calls() {
    let dir = temp("waste-live-session");
    let tools = dir.join("clone/dev");
    let mut w = wasting(&dir, 200.0, 200.0);
    w.procs = Ok(vec![proc(
        "42",
        "/w/prw-dev run live /t/sessions/20261213-120000-build.txt build",
    )]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 0, "live build session holds compact");
    assert!(w.want.exists());
    w.procs = Ok(vec![]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);

    let dir2 = temp("waste-live-pid");
    let tools2 = dir2.join("clone/dev");
    put(&tools2.join("sessions/20261213-120000-fix.txt.pid"), "55\n");
    let mut w2 = wasting(&dir2, 200.0, 200.0);
    w2.procs = Ok(vec![proc("55", "agy -p task")]);
    TargetSweep::net_at(&w2, &tools2, &[dir2.join("work")]);
    assert_eq!(w2.compacted.get(), 0, "live .pid for fix holds compact");
    assert!(w2.want.exists());
    w2.procs = Ok(vec![]);
    TargetSweep::net_at(&w2, &tools2, &[dir2.join("work")]);
    assert_eq!(w2.compacted.get(), 1, "stale .pid does not hold compact");

    let dir3 = temp("waste-doctor-pid");
    let tools3 = dir3.join("clone/dev");
    put(
        &tools3.join("sessions/20261213-120000-doctor.txt.pid"),
        "66\n",
    );
    let w3 = Fake {
        procs: Ok(vec![
            proc("66", "agy -p doc"),
            proc(
                "67",
                "/w/prw-dev run live /t/sessions/20261213-120000-doctor.txt doctor",
            ),
        ]),
        ..wasting(&dir3, 200.0, 200.0)
    };
    TargetSweep::net_at(&w3, &tools3, &[dir3.join("work")]);
    assert_eq!(
        w3.compacted.get(),
        1,
        "doctor session does not hold compact"
    );

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
    let _ = fs::remove_dir_all(&dir3);
}

fn aged(path: &Path, hours: u64) {
    fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(hours * HOUR))
        .unwrap();
}

#[test]
fn a_disk_held_for_an_hour_lets_the_builds_go() {
    let dir = temp("waste-held");
    let tools = dir.join("clone/dev");
    let disk = BuildsDisk::of(&dir.join("home"));
    fs::create_dir_all(disk.want().parent().unwrap()).unwrap();
    let mut w = Fake {
        want: disk.want(),
        ..wasting(&dir, 200.0, 200.0)
    };
    let shell = format!("{}/dev/target/debug/deps/hung", w.builds.display());
    w.procs = Ok(vec![proc("42", &shell)]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(
        log(&tools).iter().any(|l| l.contains("new builds wait")),
        "{:?}",
        log(&tools)
    );
    aged(&w.want, 2);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    let mut pauses = 0;
    disk.ready(Path::new("/w/prw-dev"), &|_| {}, || {
        pauses += 1;
        fs::remove_file(disk.want()).unwrap();
    });
    assert_eq!(pauses, 0, "a look does not start the hour again");
    assert!(
        log(&tools).iter().any(|l| l.contains("builds go on")),
        "{:?}",
        log(&tools)
    );
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(!w.want.exists(), "the next wait is an hour off");
    assert_eq!(w.compacted.get(), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failing_compact_still_shows_in_health_after_a_day() {
    let dir = temp("waste-refused");
    let tools = dir.join("clone/dev");
    let mark = tools.join("state").join(COMPACTED_MARK);
    aged(&mark, 48);
    let w = Fake {
        refused: true,
        ..wasting(&dir, 200.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    assert_eq!(BuildsDisk::age_of(&mark).map(|age| age / HOUR), Some(48));
    fs::remove_file(&mark).unwrap();
    aged(&tools.join("state/builds-compact.at"), 2);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(BuildsDisk::age_of(&mark), None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn waste_under_20_gb_does_nothing() {
    let dir = temp("waste-small");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 20.0, 50.0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 0);
    assert!(!w.want.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn waste_over_20_gb_compacts() {
    let dir = temp("waste-over-20");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 30.0, 100.0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn urgent_low_main_disk_bypasses_hour_throttle_at_10_gb_waste() {
    let dir = temp("waste-urgent");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 20.0, 20.0);
    aged(&tools.join("state/builds-compact.at"), 0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn urgent_give_up_and_error_cool_down_for_an_hour() {
    let dir = temp("urgent-cooldown-giveup");
    let tools = dir.join("clone/dev");
    let mut w = wasting(&dir, 20.0, 20.0);
    w.procs = Ok(vec![proc("42", "rustc --version")]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(w.want.exists());
    aged(&w.want, 2);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(!w.want.exists());
    assert!(
        log(&tools).iter().any(|l| l.contains("builds go on")),
        "{:?}",
        log(&tools)
    );
    w.procs = Ok(vec![]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(!w.want.exists(), "urgent give-up cools down for an hour");
    assert_eq!(w.compacted.get(), 0);
    let _ = fs::remove_dir_all(&dir);

    let dir2 = temp("urgent-cooldown-err");
    let tools2 = dir2.join("clone/dev");
    let w2 = Fake {
        refused: true,
        ..wasting(&dir2, 20.0, 20.0)
    };
    TargetSweep::net_at(&w2, &tools2, &[dir2.join("work")]);
    assert_eq!(w2.compacted.get(), 1);
    TargetSweep::net_at(&w2, &tools2, &[dir2.join("work")]);
    assert_eq!(w2.compacted.get(), 1, "urgent error cools down for an hour");
    let errs = log(&tools2)
        .into_iter()
        .filter(|l| l.contains("not compacted: hdiutil"))
        .count();
    assert_eq!(errs, 1, "no 60s error log spam");

    let later = Fake {
        now: w2.now + Duration::from_secs(2 * HOUR),
        refused: true,
        ..wasting(&dir2, 20.0, 20.0)
    };
    TargetSweep::net_at(&later, &tools2, &[dir2.join("work")]);
    assert_eq!(later.compacted.get(), 1, "retries after cooldown hour");
    let _ = fs::remove_dir_all(&dir2);
}

#[test]
fn two_looks_without_a_want_compact_once_an_hour() {
    let dir = temp("waste-hour");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 200.0, 50.0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    w.image.set(156.9);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    let _ = fs::remove_dir_all(&dir);
}

fn logging_sweeper(cargo: &Path) {
    let program = cargo.join("bin/cargo-sweep");
    put(
        &program,
        "#!/bin/sh\necho \"$* $CARGO_TARGET_DIR\" >> \"$(dirname \"$0\")/../said\"\n",
    );
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_folder_outside_the_work_folder_gets_no_twin() {
    let dir = temp("no-twin");
    let tools = dir.join("clone/dev");
    let (cargo, builds) = (dir.join("cargo"), dir.join("builds"));
    let tree = folder(&dir.join("elsewhere/test"));
    let twin = folder(&builds.join("test"));
    for at in [&tree, &twin] {
        put(&at.join("Cargo.toml"), "[workspace]\n");
    }
    logging_sweeper(&cargo);
    TargetSweep::stamp(&cargo, &builds, &tools, &tree).unwrap();
    TargetSweep::used(&tools, &cargo, &builds, &tree).unwrap();
    TargetSweep::drop_at(
        &Fake {
            builds: builds.clone(),
            ..idle(0)
        },
        &tools,
        &tree,
    );
    let said = fs::read_to_string(cargo.join("said")).unwrap();
    assert!(
        said.contains("elsewhere/test/target"),
        "its own target is stamped: {said}"
    );
    assert!(!said.contains("builds/test"), "{said}");
    assert!(twin.join("target").exists(), "the twin is not its own");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_state_of_2026_12_01_compacts_at_once() {
    let dir = temp("waste-1201");
    let tools = dir.join("clone/dev");
    let w = Fake {
        used: 8.3,
        ..wasting(&dir, 199.0, 0.1)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1);
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("builds disk: compacted")),
        "{:?}",
        log(&tools)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_old_main_disk_folder_is_a_sweep_place_while_it_drains() {
    let dir = temp("draining");
    let tools = dir.join("clone/dev");
    let root = dir.join("volume/pr-watch-work.noindex");
    let old = dir.join("pr-watch-work.noindex");
    let work = dir.join("pr-watch-work");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&old).unwrap();
    std::os::unix::fs::symlink(&old, &work).unwrap();
    assert!(
        !TargetSweep::places(&tools).contains(&old),
        "the link still names it: it is the work folder itself"
    );
    fs::remove_file(&work).unwrap();
    std::os::unix::fs::symlink(&root, &work).unwrap();
    let places = TargetSweep::places(&tools);
    assert!(places.contains(&old), "{places:?}");
    assert_eq!(places.first(), Some(&work));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_detached_image_stays_detached_and_the_net_says_nothing_of_it() {
    let dir = temp("image-detached");
    let tools = dir.join("clone/dev");
    let w = Fake {
        builds: PathBuf::from("/var/empty/no-builds-disk"),
        image: std::cell::Cell::new(199.0),
        ..idle(0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 0);
    let said = log(&tools);
    assert!(said.is_empty(), "{said:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_full_builds_disk_deletes_builds_disk_targets_only() {
    let dir = temp("builds-full");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let one = folder(&work.join("one"));
    let twin = folder(&builds.join("one"));
    TargetSweep::net_at(
        &Fake {
            free: 32.0,
            builds,
            builds_free: Some(2.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(one.join("target").exists(), "main-disk target stays");
    assert!(!twin.join("target").exists(), "builds-disk target deleted");
    let said = log(&tools);
    assert!(
        said.iter().any(|l| l.contains("builds disk 2 GB free")),
        "{said:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_full_builds_disk_keeps_a_target_held_by_a_running_build() {
    let dir = temp("builds-full-busy");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let one = folder(&work.join("one"));
    let twin = folder(&builds.join("one"));
    TargetSweep::net_at(
        &Fake {
            free: 32.0,
            builds,
            builds_free: Some(2.0),
            cwds: Ok(vec![("41".into(), one.join("target/debug"))]),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(one.join("target").exists(), "held target kept");
    assert!(twin.join("target").exists(), "held twin kept");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_stamp_write_does_not_stop_the_deletion() {
    let dir = temp("builds-full-stamp");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let one = folder(&work.join("one"));
    fs::create_dir_all(tools.join("state/target-sweep.at")).unwrap();
    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            builds,
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(
        !one.join("target").exists(),
        "deleted despite stamp write failure"
    );
    let said = log(&tools);
    assert!(
        said.iter().any(|l| l.contains("target-sweep.at")),
        "{said:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_builds_disk_with_room_acts_as_before() {
    let dir = temp("builds-room");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let one = folder(&work.join("one"));
    TargetSweep::net_at(
        &Fake {
            free: 32.0,
            builds,
            builds_free: Some(50.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(one.join("target").exists(), "recent target kept");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_compact_tried_an_hour_ago_says_so_once_an_hour() {
    let dir = temp("waste-tried");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 200.0, 50.0);
    aged(&tools.join("state/builds-compact.at"), 0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    let said = log(&tools);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("tried under an hour ago, 193 GB waste"),
        "{said:?}"
    );
    assert_eq!(w.compacted.get(), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_look_under_20_gb_writes_no_line() {
    let dir = temp("waste-quiet");
    let tools = dir.join("clone/dev");
    let w = wasting(&dir, 20.0, 50.0);
    aged(&tools.join("state/builds-compact.at"), 0);
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(log(&tools).is_empty(), "{:?}", log(&tools));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_net_that_panics_shows_in_errors_until_a_clean_net() {
    let dir = temp("net-failed");
    let tools = dir.join("clone/dev");
    let state = tools.join("state");
    assert_eq!(failed_row("net-failed", &state), None);
    TargetSweep::net_kept(&tools, || panic!("no cargo-sweep"));
    let row = failed_row("net-failed", &state).unwrap();
    assert_eq!(row.key, "net-failed");
    assert_eq!(row.tone, Tone::Error);
    assert_eq!(row.what, "target-sweep net failed: no cargo-sweep");
    TargetSweep::net_kept(&tools, || Err(Error::Failed("hdiutil: busy".into())));
    assert_eq!(
        failed_row("net-failed", &state).unwrap().what,
        "target-sweep net failed: hdiutil: busy"
    );
    TargetSweep::net_kept(&tools, || Ok(String::new()));
    assert_eq!(failed_row("net-failed", &state), None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn zero_gain_compact_logs_gave_back_without_compacted_or_mark() {
    let dir = temp("zero-gain");
    let tools = dir.join("clone/dev");
    let w = Fake {
        stuck: true,
        ..wasting(&dir, 149.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    let lines = log(&tools);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("compact gave back 0 of 142 GB waste")),
        "{lines:?}"
    );
    assert!(lines.iter().all(|l| !l.contains("compacted")), "{lines:?}");
    assert!(!tools.join("state").join(COMPACTED_MARK).exists());
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.compacted.get(), 1, "no second try within the hour");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compact_error_logs_not_compacted_and_shows_in_errors() {
    let dir = temp("compact-error");
    let tools = dir.join("clone/dev");
    let w = Fake {
        refused: true,
        ..wasting(&dir, 200.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("not compacted: hdiutil detach: busy")),
        "{:?}",
        log(&tools)
    );
    let row = failed_row("compact-failed", &tools.join("state")).unwrap();
    assert!(row.what.contains("busy"), "{}", row.what);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn two_no_gain_compacts_rebuild_a_fresh_image() {
    let dir = temp("rebuild");
    let tools = dir.join("clone/dev");
    let w = Fake {
        stuck: true,
        ..wasting(&dir, 149.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.rebuilt.get(), 0);
    let later = Fake {
        now: w.now + Duration::from_secs(2 * HOUR),
        stuck: true,
        ..wasting(&dir, 149.0, 200.0)
    };
    TargetSweep::net_at(&later, &tools, &[dir.join("work")]);
    assert_eq!(later.rebuilt.get(), 1);
    assert!(
        later.want_at_recreate.get(),
        "want stays held during recreate_builds"
    );
    assert!(!later.want.exists());
    assert!(tools.join("state").join(COMPACTED_MARK).exists());
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("compacted by a fresh image, 141 GB given back")),
        "{:?}",
        log(&tools)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failed_recreate_logs_even_when_skip_said_recently() {
    let dir = temp("recreate-fail");
    let tools = dir.join("clone/dev");
    put(&tools.join("state/builds-compact.stuck"), "1");
    put(&tools.join("state/builds-skip-said.at"), "");
    let w = Fake {
        stuck: true,
        recreate_err: Some("hdiutil create: no space"),
        ..wasting(&dir, 149.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    let lines = log(&tools);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("not compacted: fresh image failed: hdiutil create: no space")),
        "{lines:?}"
    );
    assert!(failed_row("compact-failed", &tools.join("state")).is_some());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn forced_detach_is_logged_on_compact_and_recreate() {
    let dir = temp("forced-log");
    let tools = dir.join("clone/dev");
    let w = Fake {
        forced: true,
        ..wasting(&dir, 200.0, 15.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("compacted, ") && l.contains(", forced detach")),
        "{:?}",
        log(&tools)
    );

    let dir2 = temp("forced-recreate");
    let tools2 = dir2.join("clone/dev");
    put(&tools2.join("state/builds-compact.stuck"), "1");
    let w2 = Fake {
        stuck: true,
        forced: true,
        ..wasting(&dir2, 149.0, 200.0)
    };
    TargetSweep::net_at(&w2, &tools2, &[dir2.join("work")]);
    assert!(
        log(&tools2)
            .iter()
            .any(|l| l.contains("compacted by a fresh image,") && l.contains(", forced detach")),
        "{:?}",
        log(&tools2)
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
}

#[test]
fn no_gain_and_compact_error_leave_compacted_mark_untouched() {
    let dir = temp("keep-mark");
    let tools = dir.join("clone/dev");
    put(&tools.join("state").join(COMPACTED_MARK), "");
    let w = Fake {
        stuck: true,
        ..wasting(&dir, 149.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(tools.join("state").join(COMPACTED_MARK).exists());

    let w2 = Fake {
        now: w.now + Duration::from_secs(2 * HOUR),
        refused: true,
        ..wasting(&dir, 149.0, 200.0)
    };
    TargetSweep::net_at(&w2, &tools, &[dir.join("work")]);
    assert!(tools.join("state").join(COMPACTED_MARK).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn low_main_disk_takes_volume_targets_too_and_active_state_protects_worktrees() {
    let dir = temp("low-main-state");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let state = tools.join("state");
    let dev = folder(&work.join("dev"));
    let dev_twin = folder(&builds.join("dev"));
    let bugfix = folder(&work.join("bugfix"));
    let bugfix_twin = folder(&builds.join("bugfix"));
    let bugs2 = folder(&work.join("bugs-2-fix"));
    let bugs2_twin = folder(&builds.join("bugs-2-fix"));
    let tools_wt = folder(&work.join("tools"));
    let ship_wt = folder(&work.join("ship"));
    let train_wt = folder(&work.join("train"));
    put(&state.join("shipping-bugs.json"), "{}");
    put(&state.join("tools-flight.json"), r#"{"stage":"build"}"#);
    put(&state.join(".ship.lock"), "");
    put(&state.join(".train.lock"), "");
    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            builds,
            builds_free: Some(50.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(!dev.join("target").exists(), "main-disk target deleted");
    assert!(
        !dev_twin.join("target").exists(),
        "the volume shares the main disk's space, so a target there frees it too"
    );
    assert!(
        bugfix.join("target").exists() && bugfix_twin.join("target").exists(),
        "shipping-bugs.json protects bugfix"
    );
    assert!(
        bugs2.join("target").exists() && bugs2_twin.join("target").exists(),
        "shipping-bugs.json protects bugs-2-fix"
    );
    assert!(
        tools_wt.join("target").exists(),
        "tools-flight.json protects tools"
    );
    assert!(ship_wt.join("target").exists(), ".ship.lock protects ship");
    assert!(
        train_wt.join("target").exists(),
        ".train.lock protects train"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn idle_train_worktree_without_lock_is_swept() {
    let dir = temp("train-unlocked");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let train_wt = folder(&work.join("train"));
    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(!train_wt.join("target").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn done_tools_flight_does_not_protect_tools_worktrees() {
    let dir = temp("done-tools-flight");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let state = tools.join("state");
    let tools_wt = folder(&work.join("tools"));
    let tools2_wt = folder(&work.join("tools-2"));
    put(&state.join("tools-flight.json"), r#"{"stage":"done"}"#);
    put(&state.join("tools-flight-2.json"), r#"{"stage":"done"}"#);
    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert!(
        !tools_wt.join("target").exists(),
        "done tools-flight.json does not protect tools"
    );
    assert!(
        !tools2_wt.join("target").exists(),
        "done tools-flight-2.json does not protect tools-2"
    );
    let _ = fs::remove_dir_all(&dir);
}

fn main_checkout_caches(clone: &Path) -> Vec<PathBuf> {
    let caches = vec![
        clone.join("target"),
        clone.join("rust/target"),
        clone.join("dev/ticketboard/crates/ticketboard/target"),
        clone.join("dev/board-window/target/debug"),
        clone.join("dev/board-window/target/tmp"),
    ];
    for cache in &caches {
        put(&cache.join("artifact.rlib"), "x");
    }
    put(
        &clone.join("dev/board-window/target/release/prw-dev"),
        "bin",
    );
    caches
}

#[test]
fn the_net_sweeps_main_checkout_caches_and_preserves_release() {
    let dir = temp("main-checkout-idle");
    let clone = dir.join("clone");
    let tools = clone.join("dev");
    let caches = main_checkout_caches(&clone);
    let release = clone.join("dev/board-window/target/release/prw-dev");
    let prw_dev = proc("42", &release.display().to_string());
    let chat_cwd = vec![("43".into(), fs::canonicalize(&clone).unwrap())];

    TargetSweep::net_at(
        &Fake {
            procs: Ok(vec![prw_dev.clone()]),
            cwds: Ok(chat_cwd.clone()),
            ..idle(23)
        },
        &tools,
        &[dir.join("work")],
    );
    for cache in &caches {
        assert!(cache.exists(), "23 h idle keeps {}", cache.display());
    }
    assert!(release.exists());

    TargetSweep::net_at(
        &Fake {
            procs: Ok(vec![prw_dev.clone()]),
            cwds: Ok(chat_cwd.clone()),
            ..idle(25)
        },
        &tools,
        &[dir.join("work")],
    );
    for cache in &caches {
        assert!(!cache.exists(), "25 h idle sweeps {}", cache.display());
    }
    assert!(release.exists(), "release binary stays after idle sweep");

    let caches = main_checkout_caches(&clone);
    TargetSweep::net_at(
        &Fake {
            procs: Ok(vec![prw_dev]),
            cwds: Ok(chat_cwd),
            free: 20.0,
            ..idle(0)
        },
        &tools,
        &[dir.join("work")],
    );
    for cache in &caches {
        assert!(!cache.exists(), "20 GB free sweeps {}", cache.display());
    }
    assert!(
        release.exists(),
        "release binary stays after low-disk sweep"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_net_keeps_main_checkout_caches_while_cargo_runs() {
    let dir = temp("main-checkout-busy");
    let clone = dir.join("clone");
    let tools = clone.join("dev");
    let caches = main_checkout_caches(&clone);

    TargetSweep::net_at(
        &Fake {
            procs: Ok(vec![proc("42", "cargo build")]),
            free: 20.0,
            ..idle(25)
        },
        &tools,
        &[dir.join("work")],
    );
    for cache in &caches {
        assert!(
            !cache.exists(),
            "unrelated cargo sweeps {}",
            cache.display()
        );
    }

    let caches = main_checkout_caches(&clone);
    let cmd = format!(
        "cargo build --target-dir {}",
        clone.join("target").display()
    );
    TargetSweep::net_at(
        &Fake {
            procs: Ok(vec![proc("42", &cmd)]),
            free: 20.0,
            ..idle(25)
        },
        &tools,
        &[dir.join("work")],
    );
    assert!(clone.join("target").exists(), "named target keeps it");
    for cache in &caches[1..] {
        assert!(
            !cache.exists(),
            "other clone caches still sweep: {}",
            cache.display()
        );
    }

    let caches = main_checkout_caches(&clone);
    let in_target = clone.join("target/debug");
    fs::create_dir_all(&in_target).unwrap();
    TargetSweep::net_at(
        &Fake {
            cwds: Ok(vec![("43".into(), fs::canonicalize(&in_target).unwrap())]),
            free: 20.0,
            ..idle(25)
        },
        &tools,
        &[dir.join("work")],
    );
    assert!(clone.join("target").exists(), "cwd inside target keeps it");
    for cache in &caches[1..] {
        assert!(
            !cache.exists(),
            "other clone caches still sweep on cwd: {}",
            cache.display()
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

fn git_ok(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_hand_ships_folder_is_busy_while_it_runs_and_goes_once_its_process_is_gone() {
    let dir = temp("hand-ship");
    let clone = dir.join("clone");
    let (tools, work, builds) = (
        clone.join("dev"),
        dir.join("pr-watch-work"),
        dir.join("builds"),
    );
    fs::create_dir_all(&work).unwrap();
    put(&clone.join("README.md"), "hi\n");
    git_ok(&clone, &["init", "-b", "main"]);
    git_ok(&clone, &["config", "user.name", "test"]);
    git_ok(&clone, &["config", "user.email", "test@example.invalid"]);
    git_ok(&clone, &["add", "README.md"]);
    git_ok(&clone, &["commit", "-m", "init"]);
    let names = [
        format!("hand-abc1234-{}", std::process::id()),
        "hand-abc1234-99999999".to_string(),
        "hand-ship-own-folder".to_string(),
    ];
    let [runs, gone, builder] = names.map(|name| {
        let at = work.join(&name);
        let shown = at.to_string_lossy().to_string();
        git_ok(&clone, &["worktree", "add", "--detach", &shown, "HEAD"]);
        (folder(&at), folder(&builds.join(&name)))
    });

    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            builds,
            builds_free: Some(50.0),
            ..idle(0)
        },
        &tools,
        std::slice::from_ref(&work),
    );

    assert!(runs.0.join("target").exists() && runs.1.join("target").exists());
    assert!(
        !gone.0.exists() && !gone.1.exists(),
        "its process is gone: folder and build folder go, files left in them too"
    );
    assert!(builder.0.exists(), "a builder's worktree is no hand ship");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_net_prunes_clean_detached_idle_non_runner_worktrees_only() {
    let dir = temp("prune-worktrees");
    let clone = dir.join("clone");
    let tools = clone.join("dev");
    let work = dir.join("work");
    fs::create_dir_all(&work).unwrap();
    put(&clone.join("README.md"), "hi\n");
    git_ok(&clone, &["init", "-b", "main"]);
    git_ok(&clone, &["config", "user.name", "test"]);
    git_ok(&clone, &["config", "user.email", "test@example.invalid"]);
    git_ok(&clone, &["add", "README.md"]);
    git_ok(&clone, &["commit", "-m", "init"]);

    for name in [
        "stale",
        "dev",
        "tools-2",
        "dirty",
        "unbranched",
        "young",
        "busy",
    ] {
        let wt = work.join(name);
        git_ok(
            &clone,
            &["worktree", "add", "--detach", &wt.to_string_lossy(), "HEAD"],
        );
    }
    let named = work.join("named");
    git_ok(
        &clone,
        &[
            "worktree",
            "add",
            "-b",
            "feature-x",
            &named.to_string_lossy(),
            "HEAD",
        ],
    );
    put(&work.join("dirty/untracked.txt"), "dirty\n");
    let unbranched = work.join("unbranched");
    put(&unbranched.join("extra.txt"), "extra\n");
    git_ok(&unbranched, &["add", "extra.txt"]);
    git_ok(&unbranched, &["commit", "-m", "unbranched"]);
    fs::File::options()
        .write(true)
        .open(work.join("young/README.md"))
        .unwrap()
        .set_modified(SystemTime::now() + Duration::from_secs(2 * HOUR))
        .unwrap();

    let busy_cwd = fs::canonicalize(work.join("busy")).unwrap();
    TargetSweep::net_at(
        &Fake {
            cwds: Ok(vec![("77".into(), busy_cwd)]),
            ..idle(25)
        },
        &tools,
        std::slice::from_ref(&work),
    );

    assert!(
        !work.join("stale").exists(),
        "stale detached worktree pruned"
    );
    for kept in [
        "dev",
        "tools-2",
        "named",
        "dirty",
        "unbranched",
        "young",
        "busy",
    ] {
        assert!(work.join(kept).exists(), "{kept} worktree must stay");
    }
    let said = log(&tools);
    assert!(
        said.iter().any(|l| l.contains(&format!(
            "target-sweep: pruned worktree {}",
            work.join("stale").display()
        ))),
        "{said:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn partial_compact_leaving_48_gb_waste_routes_to_no_gain_and_recreates() {
    let dir = temp("partial-compact");
    let tools = dir.join("clone/dev");
    let state = tools.join("state");
    let w = Fake {
        used: 26.0,
        shrink_by: Some(8.0),
        ..wasting(&dir, 82.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert_eq!(w.rebuilt.get(), 0);
    assert!(!state.join(COMPACTED_MARK).exists());
    assert_eq!(
        fs::read_to_string(state.join("builds-compact.stuck")).unwrap_or_default(),
        "1"
    );
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("compact gave back 8 of 56 GB waste")),
        "{:?}",
        log(&tools)
    );

    let later = Fake {
        now: w.now + Duration::from_secs(2 * HOUR),
        used: 26.0,
        shrink_by: Some(0.0),
        ..wasting(&dir, 74.0, 200.0)
    };
    TargetSweep::net_at(&later, &tools, &[dir.join("work")]);
    assert_eq!(later.rebuilt.get(), 1);
    assert!(state.join(COMPACTED_MARK).exists());
    assert!(!state.join("builds-compact.stuck").exists());
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("compacted by a fresh image")),
        "{:?}",
        log(&tools)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compact_leaving_waste_over_50_gb_routes_to_no_gain() {
    let dir = temp("partial-over-50");
    let tools = dir.join("clone/dev");
    let state = tools.join("state");
    let w = Fake {
        used: 26.0,
        shrink_by: Some(60.0),
        ..wasting(&dir, 146.0, 200.0)
    };
    TargetSweep::net_at(&w, &tools, &[dir.join("work")]);
    assert!(!state.join(COMPACTED_MARK).exists());
    assert_eq!(
        fs::read_to_string(state.join("builds-compact.stuck")).unwrap_or_default(),
        "1"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn net_sweeps_linux_target_volume_by_cap_or_low_disk_and_respects_running_container() {
    let dir = temp("linux-target-net");
    let tools = dir.join("clone/dev");

    let over_cap = Fake {
        linux_target_gb: Some(18.0),
        free: 100.0,
        ..idle(0)
    };
    TargetSweep::net_at(&over_cap, &tools, &[dir.join("work")]);
    assert_eq!(over_cap.linux_removed.get(), 1);
    assert!(
        log(&tools)
            .iter()
            .any(|l| l.contains("target-sweep: removed prw-linux-target")),
        "{:?}",
        log(&tools)
    );

    let low_disk = Fake {
        linux_target_gb: Some(8.0),
        free: 20.0,
        ..idle(0)
    };
    TargetSweep::net_at(&low_disk, &tools, &[dir.join("work")]);
    assert_eq!(low_disk.linux_removed.get(), 1);

    let _ = fs::remove_file(tools.join("state/target-sweep.at"));
    let healthy = Fake {
        linux_target_gb: Some(8.0),
        free: 50.0,
        ..idle(0)
    };
    TargetSweep::net_at(&healthy, &tools, &[dir.join("work")]);
    assert_eq!(healthy.linux_removed.get(), 0);

    let _ = fs::remove_file(tools.join("state/target-sweep.at"));
    let running_cap = Fake {
        linux_target_gb: Some(18.0),
        free: 100.0,
        containers: Containers::Running,
        ..idle(0)
    };
    TargetSweep::net_at(&running_cap, &tools, &[dir.join("work")]);
    assert_eq!(running_cap.linux_removed.get(), 0);

    let running_low = Fake {
        linux_target_gb: Some(8.0),
        free: 20.0,
        containers: Containers::Running,
        ..idle(0)
    };
    TargetSweep::net_at(&running_low, &tools, &[dir.join("work")]);
    assert_eq!(running_low.linux_removed.get(), 0);
    let _ = fs::remove_dir_all(&dir);
}

fn full_folder(at: &Path, hours: u64) -> PathBuf {
    folder(at);
    put(&at.join("target/debug/.fingerprint/unit-1/lib"), "f");
    age_tree(&at.join("target"), hours);
    at.to_path_buf()
}

fn age_tree(path: &Path, hours: u64) {
    let at = SystemTime::now() - Duration::from_secs(hours * HOUR);
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap().flatten() {
            age_tree(&entry.path(), hours);
        }
    }
    fs::File::open(path).unwrap().set_modified(at).unwrap();
}

fn gives(folders: &[PathBuf], gb: f64, on_builds: bool) -> Vec<Gives> {
    folders
        .iter()
        .map(|f| Gives {
            target: f.join("target"),
            gb,
            on_builds,
        })
        .collect()
}

fn alive(folders: &[PathBuf]) -> Vec<bool> {
    folders.iter().map(|f| f.join("target").exists()).collect()
}

#[test]
fn a_full_builds_disk_deletes_the_oldest_until_the_goal_and_no_more() {
    let dir = temp("builds-goal");
    let tools = dir.join("clone/dev");
    let builds = dir.join("builds");
    let five: Vec<PathBuf> = (1..=5)
        .map(|n| full_folder(&builds.join(format!("f{n}")), 10 - n))
        .collect();
    TargetSweep::net_at(
        &Fake {
            builds: builds.clone(),
            builds_free: Some(9.0),
            gives: gives(&five, 6.0, true),
            ..idle(0)
        },
        &tools,
        &[dir.join("work")],
    );
    assert_eq!(alive(&five), [false, false, true, true, true]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deletes_that_free_nothing_still_leave_the_newest_full_target() {
    let dir = temp("builds-nothing");
    let tools = dir.join("clone/dev");
    let builds = dir.join("builds");
    let five: Vec<PathBuf> = (1..=5)
        .map(|n| full_folder(&builds.join(format!("f{n}")), 10 - n))
        .collect();
    TargetSweep::net_at(
        &Fake {
            builds: builds.clone(),
            builds_free: Some(9.0),
            ..idle(0)
        },
        &tools,
        &[dir.join("work")],
    );
    assert_eq!(alive(&five), [false, false, false, false, true]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_low_main_disk_deletes_the_oldest_until_its_goal_and_no_more() {
    let dir = temp("main-goal");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let five: Vec<PathBuf> = (1..=5)
        .map(|n| full_folder(&work.join(format!("f{n}")), 10 - n))
        .collect();
    TargetSweep::net_at(
        &Fake {
            free: 25.0,
            gives: gives(&five, 8.0, false),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert_eq!(alive(&five), [false, false, true, true, true]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn idle_targets_go_but_the_newest_full_one_of_the_disk_stays() {
    let dir = temp("idle-seed");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let main: Vec<PathBuf> = (1..=3)
        .map(|n| full_folder(&work.join(format!("m{n}")), n))
        .collect();
    let twins: Vec<PathBuf> = (1..=3)
        .map(|n| full_folder(&builds.join(format!("b{n}")), n))
        .collect();
    TargetSweep::net_at(&Fake { builds, ..idle(25) }, &tools, &[work]);
    assert_eq!(alive(&main), [true, false, false]);
    assert_eq!(alive(&twins), [true, false, false]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_full_builds_disk_leaves_a_main_disk_target_alone() {
    let dir = temp("builds-low-main-room");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let on_main = [
        full_folder(&work.join("m1"), 5),
        full_folder(&work.join("m2"), 4),
    ];
    let on_builds = [
        full_folder(&builds.join("b1"), 5),
        full_folder(&builds.join("b2"), 4),
    ];
    TargetSweep::net_at(
        &Fake {
            builds,
            builds_free: Some(2.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert_eq!(alive(&on_main), [true, true]);
    assert_eq!(alive(&on_builds), [false, true]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_hand_builds_folder_between_two_cargo_calls_keeps_its_target() {
    let dir = temp("hand-between");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let builds = dir.join("builds");
    let hand = full_folder(&work.join("mine"), 9);
    let twins = [
        full_folder(&builds.join("mine"), 9),
        full_folder(&builds.join("other"), 8),
        full_folder(&builds.join("newest"), 1),
    ];
    let folder = hand.display().to_string();
    assert!(prw_dev::loops::handholds::HandHolds::put(
        &tools.join("state"),
        "mine",
        &folder
    ));
    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            builds,
            builds_free: Some(2.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert_eq!(alive(&twins), [true, false, true]);
    assert!(hand.join("target").exists(), "the work folder's own target");
    let _ = fs::remove_dir_all(&dir);
}

fn on_the_volume(dir: &Path) -> (PathBuf, PathBuf) {
    let volume = dir.join("volume");
    let root = volume.join("pr-watch-work.noindex");
    fs::create_dir_all(&root).unwrap();
    let work = dir.join("pr-watch-work");
    std::os::unix::fs::symlink(&root, &work).unwrap();
    (volume, work)
}

#[test]
fn a_low_volume_deletes_its_oldest_targets_to_the_goal_and_leaves_the_main_disk_alone() {
    let dir = temp("volume-low");
    let tools = dir.join("clone/dev");
    let (volume, work) = on_the_volume(&dir);
    let old = dir.join("pr-watch-work.noindex");
    let five: Vec<PathBuf> = (1..=5)
        .map(|n| full_folder(&work.join(format!("v{n}")), 9 - n))
        .collect();
    let main = [
        full_folder(&old.join("m1"), 20),
        full_folder(&old.join("m2"), 19),
    ];
    TargetSweep::net_at(
        &Fake {
            builds: volume,
            builds_free: Some(9.0),
            gives: gives(&five, 6.0, true),
            ..idle(0)
        },
        &tools,
        &[work, old],
    );
    assert_eq!(alive(&five), [false, false, true, true, true]);
    assert_eq!(alive(&main), [true, true]);
    let said = log(&tools);
    assert!(
        said.iter().any(|l| l.contains("builds disk 9 GB free")),
        "{said:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_low_main_disk_deletes_oldest_first_across_the_disk_and_the_volume() {
    let dir = temp("main-low-volume");
    let tools = dir.join("clone/dev");
    let (volume, work) = on_the_volume(&dir);
    let old = dir.join("pr-watch-work.noindex");
    let on_volume: Vec<PathBuf> = (1..=4)
        .map(|n| full_folder(&work.join(format!("v{n}")), 9 - n))
        .collect();
    let main = [
        full_folder(&old.join("m1"), 10),
        full_folder(&old.join("m2"), 1),
    ];
    let mut gives = gives(&on_volume, 8.0, true);
    gives.extend(self::gives(&main, 8.0, false));
    TargetSweep::net_at(
        &Fake {
            free: 25.0,
            builds: volume,
            builds_free: Some(50.0),
            gives,
            ..idle(0)
        },
        &tools,
        &[work, old],
    );
    assert_eq!(alive(&main), [false, true], "the newest full one stays");
    assert_eq!(
        alive(&on_volume),
        [false, true, true, true],
        "one volume target frees the main disk to its goal"
    );
    let said = log(&tools);
    assert!(
        said.iter().any(|l| l.contains("free disk 25 GB")),
        "{said:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_main_disk_with_room_leaves_the_volume_targets_alone() {
    let dir = temp("main-room-volume");
    let tools = dir.join("clone/dev");
    let (volume, work) = on_the_volume(&dir);
    let three: Vec<PathBuf> = (1..=3)
        .map(|n| full_folder(&work.join(format!("v{n}")), 9 - n))
        .collect();
    TargetSweep::net_at(
        &Fake {
            free: 31.0,
            builds: volume,
            builds_free: Some(40.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert_eq!(alive(&three), [true, true, true]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_low_volume_keeps_the_target_of_a_held_hand_build() {
    let dir = temp("volume-hand");
    let tools = dir.join("clone/dev");
    let (volume, work) = on_the_volume(&dir);
    let three = [
        full_folder(&work.join("mine"), 9),
        full_folder(&work.join("other"), 8),
        full_folder(&work.join("newest"), 1),
    ];
    let real = fs::canonicalize(&three[0]).unwrap().display().to_string();
    assert!(prw_dev::loops::handholds::HandHolds::put(
        &tools.join("state"),
        "mine",
        &real
    ));
    TargetSweep::net_at(
        &Fake {
            builds: volume,
            builds_free: Some(2.0),
            ..idle(0)
        },
        &tools,
        &[work],
    );
    assert_eq!(alive(&three), [true, false, true]);
    let _ = fs::remove_dir_all(&dir);
}

fn parented(pid: &str, ppid: &str, command: &str) -> Proc {
    Proc {
        ppid: ppid.into(),
        ..proc(pid, command)
    }
}

struct Waiting {
    dir: PathBuf,
    tools: PathBuf,
    work: PathBuf,
    asleep: PathBuf,
    seed: PathBuf,
}

impl Waiting {
    fn new(name: &str) -> Waiting {
        let dir = temp(name);
        let tools = dir.join("clone/dev");
        let work = dir.join("pr-watch-work");
        let asleep = full_folder(&work.join("asleep"), 9);
        put(
            &asleep.join("dev/board-window/target/release/prw-dev"),
            "bin",
        );
        put(&asleep.join(".gitignore"), "target\n");
        git_ok(&asleep, &["init", "-b", "main"]);
        git_ok(&asleep, &["config", "user.name", "test"]);
        git_ok(&asleep, &["config", "user.email", "test@example.invalid"]);
        git_ok(&asleep, &["add", "."]);
        git_ok(&asleep, &["commit", "-m", "init"]);
        let seed = full_folder(&work.join("seed"), 1);
        let hold = prw_dev::loops::handholds::HandHolds::put(
            &tools.join("state"),
            "asleep",
            &asleep.display().to_string(),
        );
        assert!(hold);
        Waiting {
            dir,
            tools,
            work,
            asleep,
            seed,
        }
    }

    fn world(free: f64, procs: Vec<Proc>, folder_users: &[(&str, &Path)]) -> Fake {
        Fake {
            free,
            procs: Ok(procs),
            cwds: Ok(folder_users
                .iter()
                .map(|(pid, at)| ((*pid).to_string(), at.to_path_buf()))
                .collect()),
            ..idle(0)
        }
    }

    fn head(&self) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.asleep)
            .args(["rev-parse", "--short", "HEAD"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn ship(&self) -> Vec<Proc> {
        self.ship_of(&self.head())
    }

    fn ship_of(&self, sha: &str) -> Vec<Proc> {
        let ship = format!(
            "{}/dev/board-window/target/release/prw-dev run ship {sha} /x/answer title",
            self.asleep.display()
        );
        vec![
            parented("49", "1", "/bin/zsh -c build"),
            parented("50", "49", &ship),
        ]
    }

    fn run(&self, w: &Fake) {
        TargetSweep::net_at(w, &self.tools, std::slice::from_ref(&self.work));
    }
}

#[test]
fn a_folder_where_only_a_ship_waits_goes_on_a_low_disk_but_keeps_its_release() {
    let t = Waiting::new("ship-waits");
    let users = [("50", t.asleep.as_path()), ("49", t.asleep.as_path())];
    t.run(&Waiting::world(20.0, t.ship(), &users));
    assert!(!t.asleep.join("target").exists());
    let board = t.asleep.join("dev/board-window/target");
    assert!(
        board.join("release/prw-dev").exists(),
        "a red ship starts again"
    );
    assert!(!board.join("debug").exists());
    assert!(
        t.seed.join("target").exists(),
        "the newest full target stays"
    );
    let _ = fs::remove_dir_all(&t.dir);
}

#[test]
fn a_hand_hold_keeps_its_folder_on_a_low_disk_when_no_ship_waits() {
    let t = Waiting::new("hand-held");
    t.run(&Waiting::world(20.0, vec![], &[]));
    assert!(t.asleep.join("target").exists());
    let _ = fs::remove_dir_all(&t.dir);
}

#[test]
fn a_ship_waiting_folder_stays_while_the_disk_has_room() {
    let t = Waiting::new("ship-room");
    let users = [("50", t.asleep.as_path())];
    t.run(&Waiting::world(100.0, t.ship(), &users));
    assert!(t.asleep.join("target").exists());
    let _ = fs::remove_dir_all(&t.dir);
}

#[test]
fn a_cargo_in_a_ship_waiting_folder_keeps_it() {
    let t = Waiting::new("ship-and-cargo");
    let mut procs = t.ship();
    procs.push(parented("60", "1", "cargo test"));
    let users = [("50", t.asleep.as_path()), ("60", t.asleep.as_path())];
    t.run(&Waiting::world(20.0, procs, &users));
    assert!(t.asleep.join("target").exists());
    let _ = fs::remove_dir_all(&t.dir);
}

#[test]
fn a_folder_with_edits_not_in_the_waiting_commit_stays() {
    let t = Waiting::new("ship-dirty");
    put(&t.asleep.join("src/main.rs"), "fn main() { more(); }\n");
    let users = [("50", t.asleep.as_path()), ("49", t.asleep.as_path())];
    t.run(&Waiting::world(20.0, t.ship(), &users));
    assert!(t.asleep.join("target").exists(), "the agent still edits");
    let _ = fs::remove_dir_all(&t.dir);
}

#[test]
fn a_ship_of_another_commit_does_not_free_the_folder() {
    let t = Waiting::new("ship-other");
    let users = [("50", t.asleep.as_path()), ("49", t.asleep.as_path())];
    t.run(&Waiting::world(20.0, t.ship_of("deadbee"), &users));
    assert!(t.asleep.join("target").exists(), "the agent builds on");
    let _ = fs::remove_dir_all(&t.dir);
}

#[test]
fn deleting_a_clone_that_frees_nothing_reports_zero_gb_freed() {
    let dir = temp("clone-zero-gb");
    let tools = dir.join("clone/dev");
    let builds = dir.join("builds");
    let old = full_folder(&builds.join("f1"), 10);
    let _seed = full_folder(&builds.join("f2"), 1);
    fs::write(old.join("target/big.bin"), vec![1u8; 2_000_000]).unwrap();
    let said = TargetSweep::net_at(
        &Fake {
            builds: builds.clone(),
            builds_free: Some(9.0),
            ..idle(0)
        },
        &tools,
        &[dir.join("work")],
    );
    assert!(
        said.contains("0.0 GB freed (builds disk 9 GB free)"),
        "{said}"
    );
    let _ = fs::remove_dir_all(&dir);
}
