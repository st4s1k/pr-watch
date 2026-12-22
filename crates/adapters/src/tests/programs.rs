use super::*;

#[test]
fn windows_run_check_uses_delayed_errorlevel_expansion() {
    let args = HostPrograms::windows_check_args("git status");
    assert_eq!(args.first().map(String::as_str), Some("/V:ON"));
    assert_eq!(args.get(1).map(String::as_str), Some("/C"));
    let script = args.get(2).expect("cmd script arg");
    assert!(script.contains("!ERRORLEVEL!"), "{script}");
    assert!(!script.contains("%ERRORLEVEL%"), "{script}");
}

#[cfg(unix)]
#[test]
fn verify_signature_team_of_and_mac_name_time_out_on_hanging_program() {
    use std::os::unix::fs::PermissionsExt;

    let dir = prw_types::fresh_dir("prw-programs-timeout");
    let script = dir.join("hang");
    std::fs::write(&script, "#!/bin/sh\nsleep 3600\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();
    let bin = script.to_str().unwrap();
    let limit = Duration::from_millis(100);

    let sig = verify_signature_with(bin, &dir, limit);
    assert!(
        matches!(sig, Err(SignatureFault::NotRun(ref msg)) if msg.contains(process::STOPPED)),
        "{sig:?}"
    );
    assert_eq!(team_of_with(bin, &dir, limit), None);
    let fallback = std::env::var("COMPUTERNAME")
        .ok()
        .unwrap_or_else(|| "this Mac".to_string());
    assert_eq!(mac_name_with(bin, limit), fallback);
    let _ = std::fs::remove_dir_all(&dir);
}

#[ignore = "helper subprocess"]
#[test]
fn bg_child_sleeps() {
    let Some(pid_file) = std::env::var_os("PRW_TEST_PID_FILE") else {
        return;
    };
    std::fs::write(pid_file, std::process::id().to_string()).unwrap();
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

fn kill_test_pid(pid: u32) {
    #[cfg(unix)]
    if let Ok(raw) = i32::try_from(pid) {
        unsafe {
            libc::kill(raw, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, TerminateProcess, PROCESS_TERMINATE,
        };
        let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
        if !handle.is_null() {
            unsafe {
                TerminateProcess(handle, 1);
                CloseHandle(handle);
            }
        }
    }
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
    kill_test_pid(pid);
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        alive,
        "child spawned via Programs::prw should still be running"
    );
}

#[test]
fn spawn_pty_runs_sign_in_program_and_ends() {
    use std::io::{Read, Write};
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
    let mut reader = pty.reader.take().unwrap();
    let mut writer = pty.writer.take().unwrap();
    let screen = Arc::new(Mutex::new(prw_core::session::TermScreen::new(120, 24)));
    let screen_bg = Arc::clone(&screen);
    let reader_handle = std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = reader.read(&mut chunk) {
            if n == 0 {
                break;
            }
            screen_bg.lock().unwrap().process(&chunk[..n]);
        }
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let lines = screen.lock().unwrap().lines().join("\n");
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
    let lines = screen.lock().unwrap().lines().join("\n");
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
                kill_test_pid(pid);
            }
        }
    }
}

#[cfg(unix)]
struct DeafSignIn {
    pty: SpawnedPty,
    pids: DeafPids,
    _output: io::BufReader<Box<dyn io::Read + Send>>,
}

#[cfg(unix)]
impl DeafSignIn {
    const SCRIPT: &str =
        "trap '' HUP TERM; sleep 60 & echo \"ready $$ $!\"; while :; do sleep 0.1; done";
    const LIMIT: Duration = Duration::from_secs(5);

    fn start() -> Self {
        use std::io::BufRead;

        let args = ["-c".to_string(), Self::SCRIPT.to_string()];
        let mut pty = HostPrograms.spawn_pty("/bin/sh", &args, 120, 24).unwrap();
        let mut output = io::BufReader::new(pty.reader.take().unwrap());
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let pids: Vec<u32> = line
            .trim()
            .strip_prefix("ready ")
            .unwrap_or_else(|| panic!("the program is not ready: {line:?}"))
            .split(' ')
            .map(|pid| pid.parse().unwrap())
            .collect();
        Self {
            pty,
            pids: DeafPids {
                program: pids[0],
                helper: pids[1],
            },
            _output: output,
        }
    }
}

#[cfg(unix)]
#[test]
fn the_killer_ends_a_sign_in_that_ignores_soft_signals() {
    let DeafSignIn {
        mut pty,
        pids,
        _output,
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
