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
    builds_free: Option<f64>,
    starts_later: Option<PathBuf>,
    cwd_reads: std::cell::Cell<u32>,
    linux_target_gb: Option<f64>,
    containers: Containers,
    linux_removed: std::cell::Cell<u32>,
}

impl World for Fake {
    fn builds_disk(&self) -> PathBuf {
        self.builds.clone()
    }
    fn builds_free_gb(&self) -> Option<f64> {
        self.builds_free
            .map(|gb| gb + Gives::back(&self.gives, true))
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
        builds_free: Some(50.0),
        starts_later: None,
        cwd_reads: std::cell::Cell::default(),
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
    let cargo = prw_dev::ship::cargo::Cargo::home().join("bin/cargo");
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
    assert!(
        prw_dev::ship::cargo::Cargo::home()
            .join("bin/cargo-sweep")
            .exists(),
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
    TargetSweep::net_kept(&tools, || Err(Error::Failed("lsof: busy".into())));
    assert_eq!(
        failed_row("net-failed", &state).unwrap().what,
        "target-sweep net failed: lsof: busy"
    );
    TargetSweep::net_kept(&tools, || Ok(String::new()));
    assert_eq!(failed_row("net-failed", &state), None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_low_main_disk_takes_volume_targets_and_active_state_protects_worktrees() {
    let dir = temp("low-main-state");
    let tools = dir.join("clone/dev");
    let (builds, work) = on_the_volume(&dir);
    let state = tools.join("state");
    let dev = folder(&work.join("dev"));
    let bugfix = folder(&work.join("bugfix"));
    let bugs2 = folder(&work.join("bugs-2-fix"));
    let tools_wt = folder(&work.join("tools"));
    let ship_wt = folder(&work.join("ship"));
    let train_wt = folder(&work.join("train"));
    put(&state.join("shipping-bugs.json"), "{}");
    put(
        &state.join("standing-tools.json"),
        r#"{"version":1,"lane":"tools","worker":"tools","item":"Tools one.","stage":"build","since":1,"pid":0,"at":1}"#,
    );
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
    assert!(
        !dev.join("target").exists(),
        "the volume shares the main disk's space, so a target there frees it too"
    );
    assert!(
        bugfix.join("target").exists(),
        "shipping-bugs.json protects bugfix"
    );
    assert!(
        bugs2.join("target").exists(),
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
    put(
        &state.join("standing-tools.json"),
        r#"{"version":1,"lane":"tools","worker":"tools","item":"","stage":"idle","since":1,"pid":0,"at":1}"#,
    );
    put(
        &state.join("standing-tools2.json"),
        r#"{"version":1,"lane":"tools","worker":"tools2","item":"","stage":"idle","since":1,"pid":0,"at":1}"#,
    );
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
    let (tools, work) = (clone.join("dev"), dir.join("pr-watch-work"));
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
        folder(&at)
    });

    TargetSweep::net_at(
        &Fake {
            free: 20.0,
            ..idle(0)
        },
        &tools,
        std::slice::from_ref(&work),
    );

    assert!(runs.join("target").exists());
    assert!(
        !gone.exists(),
        "its process is gone: the folder goes, files left in it too"
    );
    assert!(builder.exists(), "a builder's worktree is no hand ship");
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
        &[builds],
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
        &[builds],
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
    let on_builds: Vec<PathBuf> = (1..=3)
        .map(|n| full_folder(&builds.join(format!("b{n}")), n))
        .collect();
    let places = [work, builds.clone()];
    TargetSweep::net_at(&Fake { builds, ..idle(25) }, &tools, &places);
    assert_eq!(alive(&main), [true, false, false]);
    assert_eq!(alive(&on_builds), [true, false, false]);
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
    let places = [work, builds.clone()];
    TargetSweep::net_at(
        &Fake {
            builds,
            builds_free: Some(2.0),
            ..idle(0)
        },
        &tools,
        &places,
    );
    assert_eq!(alive(&on_main), [true, true]);
    assert_eq!(alive(&on_builds), [false, true]);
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
        &[builds],
    );
    assert!(
        said.contains("0.0 GB freed (builds disk 9 GB free)"),
        "{said}"
    );
    let _ = fs::remove_dir_all(&dir);
}
