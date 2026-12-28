use super::*;

#[test]
fn windows_run_check_uses_direct_exit_status_without_sentinel() {
    let args = HostPrograms::windows_check_args("git status");
    assert_eq!(args.first().map(String::as_str), Some("/C"));
    let script = args.get(1).expect("cmd script arg");
    assert!(script.contains("git status"), "{script}");
    assert!(!script.contains("prw-exit:"), "{script}");
}

#[cfg(unix)]
#[test]
fn run_check_reads_exit_status_not_stdout_marker() {
    let dir = prw_types::fresh_dir("prw-run-check-exit");
    let (ok, out) = HostPrograms
        .run_check(&dir, "echo prw-exit:0; exit 1", Duration::from_secs(5))
        .unwrap();
    assert!(!ok, "stdout marker must not fake exit 0: {out:?}");
    assert!(out.contains("prw-exit:0"), "{out:?}");

    let (ok, out) = HostPrograms
        .run_check(&dir, "echo ok; exit 0", Duration::from_secs(5))
        .unwrap();
    assert!(ok, "{out:?}");
    assert!(out.contains("ok"), "{out:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mac_name_reads_linux_hostname_and_falls_back_to_this_computer() {
    let dir = prw_types::fresh_dir("prw-linux-hostname");
    let host_file = dir.join("hostname");
    std::fs::write(&host_file, "workstation-01\n").unwrap();

    assert_eq!(
        mac_name_with(
            prw_types::System::Linux,
            "/nonexistent/scutil",
            &host_file,
            Some("env-host".into()),
            None,
            Duration::from_millis(50),
        ),
        "workstation-01"
    );
    assert_eq!(
        mac_name_with(
            prw_types::System::Linux,
            "/nonexistent/scutil",
            &dir.join("missing"),
            Some("env-host".into()),
            None,
            Duration::from_millis(50),
        ),
        "env-host"
    );
    assert_eq!(
        mac_name_with(
            prw_types::System::Linux,
            "/nonexistent/scutil",
            &dir.join("missing"),
            None,
            None,
            Duration::from_millis(50),
        ),
        "this computer"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn verify_signature_team_of_and_mac_name_time_out_on_hanging_program() {
    let dir = prw_types::fresh_dir("prw-programs-timeout");
    let script = dir.join("hang");
    prw_types::program_file(&script, "#!/bin/sh\nsleep 3600\n");
    let bin = script.to_str().unwrap();
    let limit = Duration::from_millis(100);

    let sig = verify_signature_with(bin, &dir, limit);
    assert!(
        matches!(sig, Err(SignatureFault::NotRun(ref msg)) if msg.contains(process::STOPPED)),
        "{sig:?}"
    );
    assert_eq!(team_of_with(bin, &dir, limit), None);
    assert_eq!(
        mac_name_with(
            prw_types::System::Mac,
            bin,
            Path::new("/nonexistent"),
            None,
            None,
            limit,
        ),
        "this Mac"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[ignore = "helper subprocess"]
#[test]
fn bg_child_sleeps() {
    let Some(pid_file) = std::env::var_os("PRW_TEST_PID_FILE") else {
        return;
    };
    let pid_file = PathBuf::from(pid_file);
    let tmp_file = pid_file.with_extension("tmp");
    std::fs::write(&tmp_file, std::process::id().to_string()).unwrap();
    std::fs::rename(&tmp_file, &pid_file).unwrap();
    std::thread::sleep(Duration::from_secs(30));
}

#[ignore = "helper subprocess"]
#[test]
fn bg_parent_spawns_prw() {
    let Some(empty_dir) = std::env::var_os("PRW_TEST_EMPTY_DIR") else {
        return;
    };
    prw_core::session::start::use_program(PathBuf::from(empty_dir).join("self"));
    let args = [
        "--exact".to_string(),
        "programs::tests::bg_child_sleeps".to_string(),
        "--ignored".to_string(),
    ];
    let child = HostPrograms.prw(Tool::TicketWorkflow, &args).unwrap();
    std::mem::forget(child);
}

#[test]
fn a_piped_caller_of_programs_prw_ends_while_the_child_runs_on() {
    use std::time::Instant;

    let root = std::env::temp_dir().join(format!("prw-piped-prw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let empty_dir = root.join("empty");
    std::fs::create_dir_all(&empty_dir).unwrap();
    let pid_file = root.join("child.pid");

    let exe = std::env::current_exe().unwrap();
    let child = Command::new(exe)
        .args([
            "--exact",
            "programs::tests::bg_parent_spawns_prw",
            "--ignored",
        ])
        .env("PRW_TEST_EMPTY_DIR", &empty_dir)
        .env("PRW_TEST_PID_FILE", &pid_file)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = done_tx.send(child.wait_with_output());
    });
    let output = done_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("piped parent must exit within 10 s")
        .unwrap();
    assert!(
        output.status.success(),
        "status={} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    while !pid_file.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    let pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let alive = prw_types::computer::Computer::alive(pid);
    crate::pid::kill_pid(pid);
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        alive,
        "child spawned via Programs::prw should still be running"
    );
}

#[test]
fn spawn_pty_runs_sign_in_program_and_ends() {
    use std::io::Write;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    let s = testkit::Sandbox::without_db("");
    let agy = s.fake("fake-agy");
    let mut pty = HostPrograms
        .spawn_pty(
            agy.to_str().unwrap(),
            &["acp".to_string(), "--login".to_string()],
            120,
            24,
        )
        .expect("spawn_pty starts fake-agy");
    let mut screen_reader = pty.screen.take().unwrap();
    let mut writer = pty.writer.take().unwrap();
    let latest = Arc::new(Mutex::new(Vec::<String>::new()));
    let latest_bg = Arc::clone(&latest);
    let reader_handle = std::thread::spawn(move || {
        while let Ok(Some(lines)) = screen_reader.next_lines() {
            *latest_bg.lock().unwrap() = lines;
        }
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let lines = latest.lock().unwrap().join("\n");
        if lines.contains("Paste verification code:") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for prompt: {lines}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    writer.write_all(b"agy-code-456\r").unwrap();
    writer.flush().unwrap();
    let ok = pty.wait().expect("pty wait");
    assert!(ok);
    pty.close();

    let (eof_tx, eof_rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = eof_tx.send(reader_handle.join().is_ok());
    });
    assert_eq!(eof_rx.recv_timeout(Duration::from_secs(5)), Ok(true));
    let lines = latest.lock().unwrap().join("\n");
    assert!(lines.contains("Signed in"), "lines={lines}");
}

#[cfg(unix)]
struct DeafPids {
    program: u32,
    helper: u32,
}

#[cfg(unix)]
impl DeafPids {
    fn end_leftovers(&self) {
        for pid in [self.program, self.helper] {
            if prw_types::computer::Computer::alive(pid) {
                crate::pid::kill_pid(pid);
            }
        }
    }
}

#[cfg(unix)]
struct DeafSignIn {
    pty: SpawnedPty,
    pids: DeafPids,
    _screen: Box<dyn prw_core::session::ScreenLines>,
}

#[cfg(unix)]
impl DeafSignIn {
    const SCRIPT: &str =
        "trap '' HUP TERM; sleep 60 & echo \"ready $$ $!\"; while :; do sleep 0.1; done";
    const LIMIT: Duration = Duration::from_secs(5);

    fn start() -> Self {
        let args = ["-c".to_string(), Self::SCRIPT.to_string()];
        let mut pty = HostPrograms.spawn_pty("/bin/sh", &args, 120, 24).unwrap();
        let mut screen = pty.screen.take().unwrap();
        let pids = loop {
            let lines = screen
                .next_lines()
                .unwrap()
                .expect("the program is not ready");
            if let Some(ready) = lines
                .iter()
                .find_map(|line| line.trim().strip_prefix("ready "))
            {
                let pids: Vec<u32> = ready
                    .split_whitespace()
                    .filter_map(|pid| pid.parse().ok())
                    .collect();
                if pids.len() >= 2 {
                    break pids;
                }
            }
        };
        Self {
            pty,
            pids: DeafPids {
                program: pids[0],
                helper: pids[1],
            },
            _screen: screen,
        }
    }
}

#[cfg(unix)]
#[test]
fn the_killer_ends_a_sign_in_that_ignores_soft_signals() {
    let DeafSignIn {
        mut pty,
        pids,
        _screen,
    } = DeafSignIn::start();
    let (ended_tx, ended_rx) = std::sync::mpsc::sync_channel(1);

    let killed_at = std::time::Instant::now();
    (pty.killer)();
    std::thread::spawn(move || {
        let _ = ended_tx.send(pty.wait());
    });
    let ended = ended_rx.recv_timeout(DeafSignIn::LIMIT);
    println!("killer to end of wait: {:?}", killed_at.elapsed());

    pids.end_leftovers();
    let success = ended.expect("wait ends after the killer").unwrap();
    assert!(!success, "a killed sign-in is no success");
}

#[cfg(unix)]
#[test]
fn the_killer_ends_the_programs_a_sign_in_started() {
    let sign_in = DeafSignIn::start();

    (sign_in.pty.killer)();
    let deadline = std::time::Instant::now() + DeafSignIn::LIMIT;
    while prw_types::computer::Computer::alive(sign_in.pids.helper)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(25));
    }

    let left = prw_types::computer::Computer::alive(sign_in.pids.helper);
    sign_in.pids.end_leftovers();
    assert!(!left, "the helper still runs after the killer");
}

#[test]
fn codesign_is_run_by_its_absolute_path() {
    #[cfg(unix)]
    assert!(Path::new(CODESIGN).is_absolute());
    assert_eq!(CODESIGN, "/usr/bin/codesign");
    #[cfg(target_os = "macos")]
    assert!(Path::new(CODESIGN).is_file());
}
