use super::{beside_the_check, halt, is_halted, reason, run};
use std::process::Command;
use std::time::Duration;

#[test]
fn a_check_past_its_limit_stops_its_own_programs_but_not_those_of_a_job_beside_it() {
    let program = || run(Command::new("true"), "true", Duration::from_secs(10));
    halt(true);
    assert!(program().is_err(), "the check's own program is stopped");
    let beside = beside_the_check(program);
    assert!(beside.is_ok(), "{beside:?}");
    assert!(is_halted(), "the exemption ends with the job");
}

#[test]
fn the_reason_is_the_error_line_not_the_blank_line_or_usage_after_it() {
    let err = "unknown flag: --hostname\n\nUsage:  gh release download [<tag>] [flags]\n\nFlags:\n  -D, --dir string\n\n";
    assert_eq!(reason(err, "", "gh"), "unknown flag: --hostname");
}

#[test]
fn a_refused_push_keeps_its_to_line_the_bang_line_and_the_remote_lines_on_one_line() {
    let err = "To https://github.com/acme/orders.git\n ! [remote rejected] HEAD -> feature/ABC-7955 (refusing to allow an OAuth App to update workflow `ci.yml` without `workflow` scope)\nerror: failed to push some refs\nremote: error: GH013\nhint: nothing\n";
    let line = reason(err, "", "git");
    assert!(!line.contains('\n'), "{line}");
    assert!(
        line.starts_with("To https://github.com/acme/orders.git ! [remote rejected] HEAD"),
        "{line}"
    );
    assert!(line.ends_with("remote: error: GH013"), "{line}");
    assert!(
        !line.contains("hint:") && !line.contains("failed to push"),
        "{line}"
    );
}

#[test]
fn a_refused_push_is_cut_at_300_characters() {
    let err = format!("To https://x\n ! [remote rejected] {}\n", "a".repeat(400));
    assert_eq!(reason(&err, "", "git").chars().count(), 300);
}

#[test]
fn a_silent_failure_says_the_program_failed() {
    assert_eq!(reason("\n  \n", "", "gh"), "gh failed");
}

#[test]
fn a_422_answer_body_gives_its_message_and_errors() {
    let mut command = Command::new("sh");
    command.args([
            "-c",
            r#"echo '{"message":"Unprocessable Entity","errors":["Line must be part of the diff","Path is invalid"]}'; echo 'gh: Unprocessable Entity (HTTP 422)' >&2; exit 1"#,
        ]);
    let said = match run(command, "gh", Duration::from_secs(10)) {
        Err(super::Failed::Said(line)) => line,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(
            said,
            "gh: Unprocessable Entity (HTTP 422): Unprocessable Entity (Line must be part of the diff; Path is invalid)"
        );
}

#[cfg(unix)]
#[test]
fn sleeper_times_out_and_kills_its_process_group() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    let dir = std::env::temp_dir().join(format!("prw-proc-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tmp_file = dir.join("child.pid.tmp");
    let pid_file = dir.join("child.pid");
    let script = dir.join("hang.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 3600 &\necho $! > '{}' && mv '{}' '{}'\nwait\n",
            tmp_file.display(),
            tmp_file.display(),
            pid_file.display()
        ),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let command = Command::new(&script);
    let result = super::spawn_and_wait_until(
        command,
        "sleeper",
        "",
        |_| pid_file.exists(),
        |_| Duration::from_secs(5),
    );
    assert!(matches!(result, Err(super::Failed::TimedOut)), "{result:?}");

    let pid: u32 = std::fs::read_to_string(&pid_file)
        .expect("child pid written")
        .trim()
        .parse()
        .expect("numeric pid");
    let deadline = Instant::now() + Duration::from_secs(5);
    let alive = loop {
        let mut ps = Command::new("ps");
        ps.args(["-p", &pid.to_string(), "-o", "pid="]);
        let ps_out = super::run_raw(ps, "ps", Duration::from_secs(5)).unwrap();
        if String::from_utf8_lossy(&ps_out.stdout).trim().is_empty() {
            break false;
        }
        if Instant::now() >= deadline {
            break true;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!alive, "descendant process {pid} still alive");
}

#[cfg(unix)]
#[test]
fn run_times_out_past_duration_limit() {
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 3600"]);
    let result = run(command, "sleeper", Duration::from_millis(80));
    assert!(matches!(result, Err(super::Failed::TimedOut)), "{result:?}");
}

#[cfg(unix)]
#[test]
fn piped_child_forking_stdio_helper_times_out_and_kills_group() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    let dir = std::env::temp_dir().join(format!("prw-proc-fork-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tmp_file = dir.join("child.pid.tmp");
    let pid_file = dir.join("child.pid");
    let script = dir.join("fork.sh");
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

    let command = Command::new(&script);
    let result = super::spawn_and_wait_until(
        command,
        "forker",
        "",
        |began| began.elapsed() >= Duration::from_secs(5),
        |_| Duration::from_millis(120),
    );
    assert!(matches!(result, Err(super::Failed::TimedOut)), "{result:?}");

    let pid: u32 = std::fs::read_to_string(&pid_file)
        .expect("child pid written")
        .trim()
        .parse()
        .expect("numeric pid");
    let deadline = Instant::now() + Duration::from_secs(5);
    let alive = loop {
        let mut ps = Command::new("ps");
        ps.args(["-p", &pid.to_string(), "-o", "pid="]);
        let ps_out = super::run_raw(ps, "ps", Duration::from_secs(5)).unwrap();
        if String::from_utf8_lossy(&ps_out.stdout).trim().is_empty() {
            break false;
        }
        if Instant::now() >= deadline {
            break true;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!alive, "forked stdio child {pid} still alive");
}

#[cfg(unix)]
const OVER_STD: Duration = Duration::from_millis(12);

#[cfg(unix)]
fn median(mut all: Vec<Duration>) -> Duration {
    all.sort();
    all[all.len() / 2]
}

#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn assert_ends_as_fast_as_std(mut ours: impl FnMut() -> Duration) {
    use std::time::Instant;

    let mut over_all = Vec::new();
    let mut ours_all = Vec::new();
    let mut std_all = Vec::new();
    for _ in 0..20 {
        let began = Instant::now();
        Command::new("true").status().unwrap();
        let std_took = began.elapsed();
        let ours_took = ours();
        over_all.push(ours_took.saturating_sub(std_took));
        std_all.push(std_took);
        ours_all.push(ours_took);
    }
    let over_median = median(over_all);
    assert!(
        over_median <= OVER_STD,
        "over {over_median:?} (ours {ours_all:?}, std {std_all:?})"
    );
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_at_once_is_seen_ended_at_once() {
    assert_ends_as_fast_as_std(|| {
        super::run_raw(Command::new("true"), "true", Duration::from_secs(5))
            .unwrap()
            .took
    });
}

#[cfg(unix)]
#[test]
fn a_quiet_program_that_ends_at_once_is_seen_ended_at_once() {
    use std::time::Instant;

    assert_ends_as_fast_as_std(|| {
        let began = Instant::now();
        super::run_quiet(Command::new("true"), "true", Duration::from_secs(5)).unwrap();
        began.elapsed()
    });
}

#[cfg(unix)]
fn hanging(name: &str) -> (std::path::PathBuf, std::path::PathBuf, Command) {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("prw-proc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tmp_file = dir.join("child.pid.tmp");
    let pid_file = dir.join("child.pid");
    let script = dir.join("hang.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 3600 &\necho $! > '{}' && mv '{}' '{}'\nwait\n",
            tmp_file.display(),
            tmp_file.display(),
            pid_file.display()
        ),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();
    (dir, pid_file, Command::new(&script))
}

#[cfg(unix)]
fn ran(pid_file: &std::path::Path) -> u32 {
    while !pid_file.exists() {
        std::thread::sleep(Duration::from_millis(1));
    }
    std::fs::read_to_string(pid_file)
        .expect("child pid written")
        .trim()
        .parse()
        .expect("numeric pid")
}

#[cfg(unix)]
fn ends(pid: u32) -> bool {
    use std::time::Instant;

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let mut ps = Command::new("ps");
        ps.args(["-p", &pid.to_string(), "-o", "pid="]);
        let ps_out = super::run_raw(ps, "ps", Duration::from_secs(5)).unwrap();
        if String::from_utf8_lossy(&ps_out.stdout).trim().is_empty() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn a_halt_stops_a_running_program_at_once() {
    let (dir, pid_file, command) = hanging("halt");
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = tx.send(run(command, "sleeper", Duration::from_secs(3600)));
    });
    let pid = ran(&pid_file);
    halt(true);
    let result = rx.recv_timeout(Duration::from_secs(2));
    halt(false);
    let gone = ends(pid);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        matches!(result, Ok(Err(super::Failed::Halted(_)))),
        "{result:?}"
    );
    assert!(gone, "descendant process {pid} still alive");
}

#[cfg(unix)]
#[test]
fn a_quiet_program_past_its_limit_is_stopped_with_its_group() {
    use std::os::unix::process::CommandExt;

    let (dir, pid_file, mut command) = hanging("quiet");
    command.process_group(0);
    let child = command.spawn().unwrap();
    let pid = ran(&pid_file);
    let result = super::wait_child(child, "sleeper", Duration::from_millis(80));
    let gone = ends(pid);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(result, Err(super::Failed::TimedOut)), "{result:?}");
    assert!(gone, "descendant process {pid} still alive");
}

#[cfg(unix)]
#[test]
fn run_raw_reads_five_megabytes_whole_and_returns_exit_code_one() {
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "dd if=/dev/zero bs=1048576 count=5 2>/dev/null; exit 1",
    ]);
    let raw = super::run_raw(command, "dd", Duration::from_secs(10)).unwrap();
    assert_eq!(raw.code, 1);
    assert_eq!(raw.stdout.len(), 5 * 1024 * 1024);
}
