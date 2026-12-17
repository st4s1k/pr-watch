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
