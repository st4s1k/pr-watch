// `prw-dev run target-sweep` (src/cmds/targetsweep/): a build's files deleted once the build that used them ends, an ended
// worktree's `target/` gone, and the watchdog's net by idle time and free disk. Test 1 runs the real cargo and cargo-sweep
// on a tiny workspace; the others stand in for the processes, the free disk and the clock.
use prw_dev::cmds::targetsweep::{TargetSweep, World};
use prw_dev::reader::procs::Proc;
use prw_dev::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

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
    w.iter().map(|s| s.to_string()).collect()
}

fn log(tools: &Path) -> Vec<String> {
    fs::read_to_string(tools.join("state/queue.log")).unwrap_or_default().lines().map(String::from).collect()
}

/// A made-up Mac: its processes, their folders, the free disk and the clock
struct Fake {
    procs: Result<Vec<Proc>, String>,
    cwds: Result<Vec<(String, PathBuf)>, String>,
    free: f64,
    now: SystemTime,
}

impl World for Fake {
    fn procs(&self) -> Result<Vec<Proc>, Error> {
        self.procs.clone().map_err(Error::Failed)
    }
    fn cwds(&self) -> Result<Vec<(String, PathBuf)>, Error> {
        self.cwds.clone().map_err(Error::Failed)
    }
    fn free_gb(&self, _at: &Path) -> f64 {
        self.free
    }
    fn now(&self) -> SystemTime {
        self.now
    }
}

/// Nothing runs, 100 GB free, the clock `hours` ahead of the files just written
fn idle(hours: u64) -> Fake {
    Fake { procs: Ok(vec![]), cwds: Ok(vec![]), free: 100.0, now: SystemTime::now() + Duration::from_secs(hours * HOUR) }
}

fn proc(pid: &str, command: &str) -> Proc {
    Proc { pid: pid.into(), ppid: "1".into(), secs: 10, command: command.into() }
}

/// A work folder with build files in its own `target/` and in dev/board-window's
fn folder(at: &Path) -> PathBuf {
    put(&at.join("src/main.rs"), "fn main() {}\n");
    put(&at.join("target/debug/deps/libx.rlib"), "x");
    put(&at.join("dev/board-window/target/debug/deps/liby.rlib"), "y");
    at.to_path_buf()
}

fn cargo(ws: &Path, what: &[&str]) {
    let cargo = PathBuf::from(std::env::var("HOME").unwrap()).join(".cargo/bin/cargo");
    let ran = Command::new(cargo).args(what).current_dir(ws).env("CARGO_INCREMENTAL", "0").env_remove("CARGO_TARGET_DIR").output().unwrap();
    assert!(ran.status.success(), "cargo {what:?}: {}", String::from_utf8_lossy(&ran.stderr));
}

fn rlib(ws: &Path, name: &str) -> bool {
    fs::read_dir(ws.join("target/debug/deps")).unwrap().flatten().any(|e| {
        let file = e.file_name().to_string_lossy().into_owned();
        file.starts_with(&format!("lib{name}-")) && file.ends_with(".rlib")
    })
}

/// The app with its two path dependencies; `gone`: whether it still uses `gone`
fn app(ws: &Path, gone: bool) {
    let dep = if gone { "gone = { path = \"../gone\" }\n" } else { "" };
    put(&ws.join("app/Cargo.toml"), &format!("[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nkept = {{ path = \"../kept\" }}\n{dep}"));
    let call = if gone { "    gone::two();\n" } else { "" };
    put(&ws.join("app/src/main.rs"), &format!("fn main() {{\n    kept::one();\n{call}}}\n"));
}

#[test]
fn a_dependency_three_builds_used_stays_and_a_dropped_one_goes() {
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    assert!(home.join(".cargo/bin/cargo-sweep").exists(), "cargo-sweep is not installed: prw-dev run setup rust");
    let dir = temp("real");
    let tools = dir.join("clone/dev");
    let ws = dir.join("ws");
    put(&ws.join("Cargo.toml"), "[workspace]\nmembers = [\"app\", \"kept\", \"gone\"]\nresolver = \"2\"\n");
    for (name, f) in [("kept", "one"), ("gone", "two")] {
        put(&ws.join(format!("{name}/Cargo.toml")), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"));
        put(&ws.join(format!("{name}/src/lib.rs")), &format!("pub fn {f}() {{}}\n"));
    }
    app(&ws, true);
    let folder = ws.display().to_string();
    let item = |change: &dyn Fn()| {
        std::thread::sleep(Duration::from_millis(1100)); // the stamp may keep whole seconds
        TargetSweep::run(&tools, &args(&["stamp", &folder])).unwrap();
        change();
        TargetSweep::run(&tools, &args(&["used", &folder])).unwrap();
    };
    cargo(&ws, &["build", "-q", "-p", "app"]);
    item(&|| cargo(&ws, &["build", "-q", "-p", "app"]));
    assert!(rlib(&ws, "kept") && rlib(&ws, "gone"), "a build that changed nothing keeps what it read");
    app(&ws, false);
    item(&|| cargo(&ws, &["build", "-q", "-p", "app"]));
    assert!(rlib(&ws, "kept"), "a dependency the third build used is kept");
    assert!(!rlib(&ws, "gone"), "a dependency the build no longer uses is gone");
    item(&|| ());
    assert!(rlib(&ws, "kept"), "an item with no build deletes nothing");
    assert!(!ws.join("sweep.timestamp").exists() && !ws.join("target/sweep.timestamp").exists(), "no stamp is left");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_ended_worktree_keeps_no_target() {
    let dir = temp("drop");
    let tools = dir.join("clone/dev");
    let tree = folder(&dir.join("clone/.claude/worktrees/agent-a1"));
    put(&tree.join("target.gone/debug/old.rlib"), "o"); // a delete cut off before
    assert_eq!(TargetSweep::hook_tree(&tools, r#"{"agent_id": "a1", "hook_event_name": "SubagentStop"}"#), Some(tree.clone()));
    assert_eq!(TargetSweep::hook_tree(&tools, r#"{"agent_id": "../../x"}"#), None);
    let me = format!("prw-dev run target-sweep drop {}", tree.display()); // this process names it only to sweep it
    let w = Fake { procs: Ok(vec![Proc { pid: std::process::id().to_string(), ppid: "1".into(), secs: 1, command: me }]), ..idle(0) };
    TargetSweep::drop_at(&w, &tools, &tree);
    assert!(!tree.join("target").exists() && !tree.join("dev/board-window/target").exists() && !tree.join("target.gone").exists());
    assert!(tree.join("src/main.rs").exists());
    assert_eq!(log(&tools).len(), 2, "one line per target/, the leftover in its own: {:?}", log(&tools));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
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
    assert!(young.join("target").exists(), "idle 23 h, 100 GB free: kept");
    TargetSweep::net_at(&Fake { free: 20.0, ..idle(23) }, &tools, &roots);
    assert!(!young.join("target").exists(), "idle 23 h, 20 GB free: deleted");
    let said = log(&tools);
    assert_eq!(said.len(), 4, "one line per delete: {said:?}");
    assert!(said[0].contains(&format!("target-sweep: deleted {}", old.join("target").display())), "{said:?}");
    assert!(said[..2].iter().all(|l| l.contains(" GB freed (idle 25 h)")), "{said:?}");
    assert!(said[2..].iter().all(|l| l.contains(" GB freed (free disk 20 GB)")), "{said:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_check_that_fails_keeps_the_folder() {
    let dir = temp("inuse");
    let tools = dir.join("clone/dev");
    let work = dir.join("pr-watch-work");
    let roots = [work.clone()];
    let one = folder(&work.join("one"));
    TargetSweep::net_at(&Fake { procs: Err("ps: exit 1".into()), ..idle(25) }, &tools, &roots);
    assert!(one.join("target").exists(), "ps failed: kept");
    TargetSweep::net_at(&Fake { cwds: Err("lsof: exit 1".into()), ..idle(25) }, &tools, &roots);
    assert!(one.join("target").exists(), "lsof failed: kept");
    TargetSweep::net_at(&Fake { cwds: Ok(vec![("41".into(), one.join("target/debug"))]), ..idle(72) }, &tools, &roots);
    assert!(one.join("target").exists(), "a process works in it, 3 days old: kept");
    let named = format!("cargo nextest run --manifest-path {}/dev/board-window/Cargo.toml", one.display());
    TargetSweep::net_at(&Fake { procs: Ok(vec![proc("42", &named)]), ..idle(72) }, &tools, &roots);
    assert!(one.join("target").exists(), "a process names it, 3 days old: kept");
    fs::set_permissions(&one, fs::Permissions::from_mode(0o000)).unwrap();
    TargetSweep::net_at(&idle(25), &tools, &roots);
    fs::set_permissions(&one, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(one.join("target").exists(), "a folder it cannot enter: kept");
    assert!(log(&tools).is_empty(), "{:?}", log(&tools));
    let _ = fs::remove_dir_all(&dir);
}
