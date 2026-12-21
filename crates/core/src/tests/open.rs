#[cfg(unix)]
#[test]
fn run_opener_times_out_with_timed_out_error() {
    use std::path::Path;
    use std::process::Command;
    use std::time::Duration;

    let mut command = Command::new("sh");
    command.args(["-c", "sleep 3600"]);
    let target = Path::new("/tmp/example");
    let err = super::run_opener(command, target, Duration::from_millis(100)).unwrap_err();
    assert!(matches!(err, super::OpenError::TimedOut(ref p) if p == target));
    assert!(err.to_string().contains(crate::process::STOPPED), "{err}");
}

#[cfg(unix)]
#[test]
fn run_opener_does_not_hang_when_child_forks_stdio_helper() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join(format!("prw-open-fork-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tmp_file = dir.join("child.pid.tmp");
    let pid_file = dir.join("child.pid");
    let script = dir.join("opener.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 3600 &\necho $! > '{}' && mv '{}' '{}'\nexit 0\n",
            tmp_file.display(),
            tmp_file.display(),
            pid_file.display()
        ),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let started = Instant::now();
    let command = Command::new(&script);
    let done = super::run_opener(command, Path::new("/tmp/example"), Duration::from_secs(5));
    let elapsed = started.elapsed();

    if let Ok(pid) = std::fs::read_to_string(&pid_file) {
        let pid = pid.trim();
        if !pid.is_empty() {
            let mut kill = Command::new("kill");
            kill.args(["-9", pid]);
            let _ = crate::process::run_quiet(kill, "kill", Duration::from_secs(5));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert!(done.is_ok(), "{done:?}");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn waiter_command_names_the_old_pid_and_window() {
    use std::ffi::OsStr;
    use std::path::Path;
    let command = crate::open::Target(Path::new("/A/PR Watch.app")).waiter_command(
        prw_types::window::Window::Hidden,
        42,
        OsStr::new("PR Watch"),
    );
    assert_eq!(
        command.get_program(),
        "/A/PR Watch.app/Contents/MacOS/PR Watch"
    );
    let args: Vec<_> = command
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        ["window", "--after-pid", "42", "--relaunched", "hidden"]
    );
}

#[test]
fn bundle_of_walks_up_from_the_executable() {
    use std::path::Path;
    assert_eq!(
        super::bundle_of(Path::new("/A/PR Watch.app/Contents/MacOS/PR Watch")),
        Some(Path::new("/A/PR Watch.app").to_path_buf())
    );
}

#[test]
fn open_waits_until_the_old_pid_is_gone() {
    use std::cell::Cell;
    let polls = Cell::new(0u32);
    let paused = Cell::new(0u32);
    let alive = |_: u32| {
        polls.set(polls.get() + 1);
        polls.get() <= 3
    };
    let pause = |_: std::time::Duration| paused.set(paused.get() + 1);
    let paused_at_open = super::wait_then(7, &alive, &pause, || paused.get());
    assert_eq!(paused_at_open, 3);
}

#[test]
fn open_runs_after_the_limit_when_the_pid_never_goes() {
    use std::cell::Cell;
    let paused = Cell::new(0u128);
    let pause = |_: std::time::Duration| paused.set(paused.get() + 1);
    let at_open = super::wait_then(7, &|_| true, &pause, || paused.get());
    assert_eq!(at_open, 150);
}
