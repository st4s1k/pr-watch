use std::fs::{self, File, TryLockError};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

struct Yard {
    dir: PathBuf,
}

impl Yard {
    fn new(name: &str) -> Yard {
        let dir =
            std::env::temp_dir().join(format!("prw-cargo-slot-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Yard { dir }
    }

    fn wrapper(&self, slots: usize, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_prw-cargo-slot"));
        command
            .env("PRW_RUSTC_SLOT_DIR", self.dir.join("slots"))
            .env("PRW_RUSTC_SLOTS", slots.to_string())
            .env("PRW_TASKPOLICY", self.dir.join("no-taskpolicy"))
            .env_remove("PRW_FIRST")
            .arg(program)
            .args(args);
        command
    }

    fn log(&self) -> PathBuf {
        self.dir.join("log")
    }

    fn held(&self, index: usize) -> bool {
        let Ok(file) = File::options()
            .write(true)
            .open(self.dir.join("slots").join(index.to_string()))
        else {
            return false;
        };
        matches!(file.try_lock(), Err(TryLockError::WouldBlock))
    }

    fn waits_for_a_holder(&self, index: usize) {
        let until = Instant::now() + Duration::from_secs(10);
        while !self.held(index) {
            assert!(Instant::now() < until, "slot {index} was never taken");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Yard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn ends_within(mut child: Child, seconds: u64) -> Option<std::process::ExitStatus> {
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn most_inside(log: &Path) -> (usize, usize) {
    let (mut inside, mut most, mut starts) = (0usize, 0usize, 0usize);
    for line in fs::read_to_string(log).unwrap().lines() {
        if line.starts_with("start") {
            inside += 1;
            starts += 1;
            most = most.max(inside);
        } else if line.starts_with("end") {
            inside -= 1;
        }
    }
    (most, starts)
}

#[test]
fn three_wrappers_with_two_slots_never_have_more_than_two_inside() {
    let yard = Yard::new("three");
    let script = format!(
        "echo start $$ >> {log}; sleep 0.4; echo end $$ >> {log}",
        log = yard.log().display()
    );
    let children: Vec<Child> = (0..3)
        .map(|_| yard.wrapper(2, "sh", &["-c", &script]).spawn().unwrap())
        .collect();
    for child in children {
        let status = ends_within(child, 30).expect("a wrapper never ended");
        assert!(status.success());
    }
    assert_eq!(most_inside(&yard.log()), (2, 3));
}

#[test]
fn a_killed_holder_frees_its_slot() {
    let yard = Yard::new("killed");
    let mut holder = yard.wrapper(1, "sleep", &["60"]).spawn().unwrap();
    yard.waits_for_a_holder(0);
    holder.kill().unwrap();
    holder.wait().unwrap();
    let next = yard.wrapper(1, "true", &[]).spawn().unwrap();
    let status = ends_within(next, 10).expect("the slot stayed taken after the holder was killed");
    assert!(status.success());
}

#[test]
fn a_second_wrapper_waits_while_the_slot_is_held() {
    let yard = Yard::new("waits");
    let mut holder = yard.wrapper(1, "sleep", &["60"]).spawn().unwrap();
    yard.waits_for_a_holder(0);
    let waiting = yard.wrapper(1, "true", &[]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let mut waiting = waiting;
    assert!(
        waiting.try_wait().unwrap().is_none(),
        "it ran with the slot held"
    );
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert!(ends_within(waiting, 10)
        .expect("it never got the slot")
        .success());
}

#[test]
fn asks_pass_when_every_slot_is_taken() {
    let yard = Yard::new("asks");
    let mut holder = yard.wrapper(1, "sleep", &["60"]).spawn().unwrap();
    yard.waits_for_a_holder(0);
    for ask in [
        vec!["-vV"],
        vec!["--version"],
        vec!["--print=cfg"],
        vec!["--print", "sysroot"],
        vec!["-", "--crate-name", "___", "--print=file-names"],
    ] {
        let child = yard.wrapper(1, "true", &ask).spawn().unwrap();
        let status = ends_within(child, 10);
        assert!(
            status.is_some_and(|s| s.success()),
            "the ask {ask:?} waited for a slot"
        );
    }
    holder.kill().unwrap();
    holder.wait().unwrap();
}

#[test]
fn the_exit_code_comes_through() {
    let yard = Yard::new("code");
    let status = yard.wrapper(2, "sh", &["-c", "exit 101"]).status().unwrap();
    assert_eq!(status.code(), Some(101));
}

#[test]
fn stdout_and_stderr_come_through_apart() {
    let yard = Yard::new("streams");
    let out: Output = yard
        .wrapper(2, "sh", &["-c", "echo out; echo err >&2"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "out\n");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "err\n");
}

#[test]
fn a_signal_that_ends_the_compiler_comes_through() {
    let yard = Yard::new("signal");
    let status = yard
        .wrapper(2, "sh", &["-c", "kill -9 $$"])
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(9));
}

#[test]
fn a_missing_compiler_fails_the_call_not_the_wait() {
    let yard = Yard::new("missing");
    let status = yard
        .wrapper(2, "prw-no-such-compiler", &[])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(127));
}

#[test]
fn a_build_that_goes_first_has_a_free_slot_when_the_others_are_all_taken() {
    let yard = Yard::new("first");
    let mut holder = yard.wrapper(1, "sleep", &["60"]).spawn().unwrap();
    yard.waits_for_a_holder(0);
    let mut first = yard.wrapper(1, "true", &[]);
    first.env("PRW_FIRST", "1");
    let status = ends_within(first.spawn().unwrap(), 10);
    assert!(
        status.is_some_and(|s| s.success()),
        "a first build waited behind the others"
    );
    holder.kill().unwrap();
    holder.wait().unwrap();
}

#[test]
fn a_build_that_goes_first_never_has_more_than_two_slots_more() {
    let yard = Yard::new("first-limit");
    let mut holder = yard.wrapper(1, "sleep", &["60"]).spawn().unwrap();
    yard.waits_for_a_holder(0);
    let mut held = Vec::new();
    for index in 1..=2 {
        let mut one = yard.wrapper(1, "sleep", &["60"]);
        held.push(one.env("PRW_FIRST", "1").spawn().unwrap());
        yard.waits_for_a_holder(index);
    }
    let mut third = yard.wrapper(1, "true", &[]);
    let mut third = third.env("PRW_FIRST", "1").spawn().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        third.try_wait().unwrap().is_none(),
        "a third first build ran"
    );
    for mut child in held {
        child.kill().unwrap();
        child.wait().unwrap();
    }
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert!(ends_within(third, 10).is_some_and(|s| s.success()));
}

#[test]
fn the_compiler_runs_in_the_utility_class_when_taskpolicy_is_there() {
    let yard = Yard::new("policy");
    let fake = fake_taskpolicy(&yard);
    let mut wrapper = yard.wrapper(1, "rustc-here", &["--crate-name", "x"]);
    let status = ends_within(wrapper.env("PRW_TASKPOLICY", &fake).spawn().unwrap(), 10);
    assert!(status.is_some_and(|s| s.success()));
    assert_eq!(
        fs::read_to_string(yard.log()).unwrap().trim(),
        "-c utility rustc-here --crate-name x"
    );
}

#[test]
fn the_compiler_runs_as_it_is_when_taskpolicy_is_missing() {
    let yard = Yard::new("no-policy");
    let status = ends_within(yard.wrapper(1, "true", &[]).spawn().unwrap(), 10);
    assert!(status.is_some_and(|s| s.success()));
}

fn fake_taskpolicy(yard: &Yard) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let fake = yard.dir.join("taskpolicy");
    fs::write(
        &fake,
        format!("#!/bin/sh\necho \"$@\" > {}\n", yard.log().display()),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    fake
}

fn without_library_variables(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("DYLD_") {
            command.env_remove(name);
        }
    }
    command
}

#[test]
fn the_library_path_goes_on_through_env_because_taskpolicy_drops_it() {
    let yard = Yard::new("dyld");
    let fake = fake_taskpolicy(&yard);
    let mut wrapper = yard.wrapper(1, "rustc-here", &["--crate-name", "x"]);
    let status = ends_within(
        without_library_variables(&mut wrapper)
            .env("PRW_TASKPOLICY", &fake)
            .env("DYLD_FALLBACK_LIBRARY_PATH", "/lib/here")
            .spawn()
            .unwrap(),
        10,
    );
    assert!(status.is_some_and(|s| s.success()));
    assert_eq!(
        fs::read_to_string(yard.log()).unwrap().trim(),
        "-c utility /usr/bin/env DYLD_FALLBACK_LIBRARY_PATH=/lib/here rustc-here --crate-name x"
    );
}

#[test]
fn env_is_not_there_when_no_library_variable_is_set() {
    let yard = Yard::new("no-dyld");
    let fake = fake_taskpolicy(&yard);
    let mut wrapper = yard.wrapper(1, "rustc-here", &["--crate-name", "x"]);
    let status = ends_within(
        without_library_variables(&mut wrapper)
            .env("PRW_TASKPOLICY", &fake)
            .spawn()
            .unwrap(),
        10,
    );
    assert!(status.is_some_and(|s| s.success()));
    assert_eq!(
        fs::read_to_string(yard.log()).unwrap().trim(),
        "-c utility rustc-here --crate-name x"
    );
}

#[test]
fn this_program_prints_its_library_path_for_the_real_taskpolicy_test() {
    if let Some(out) = std::env::var_os("PRW_PRINT_LIBRARY_PATH_TO") {
        let value = std::env::var("DYLD_FALLBACK_LIBRARY_PATH").unwrap_or_default();
        fs::write(out, value).unwrap();
    }
}

#[test]
fn the_real_taskpolicy_keeps_the_library_path_of_the_compiler() {
    if !Path::new("/usr/sbin/taskpolicy").is_file() {
        return;
    }
    let yard = Yard::new("real-policy");
    let seen = yard.dir.join("seen");
    let mut wrapper = Command::new(env!("CARGO_BIN_EXE_prw-cargo-slot"));
    let status = ends_within(
        without_library_variables(&mut wrapper)
            .env("PRW_RUSTC_SLOT_DIR", yard.dir.join("slots"))
            .env("PRW_RUSTC_SLOTS", "1")
            .env("PRW_PRINT_LIBRARY_PATH_TO", &seen)
            .env("DYLD_FALLBACK_LIBRARY_PATH", "/lib/here")
            .env_remove("PRW_FIRST")
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "this_program_prints_its_library_path_for_the_real_taskpolicy_test",
            ])
            .spawn()
            .unwrap(),
        60,
    );
    assert!(status.is_some_and(|s| s.success()));
    assert_eq!(fs::read_to_string(seen).unwrap(), "/lib/here");
}
