use crate::common::{ensure_host_built, short_sock_root};
use prw_dev::control::sessionhost::{restart_detached_with, MAX_SOCK_PATH_BYTES};
use prw_dev::control::{HostSessions, SessionHost};
use std::fs;
use std::time::{Duration, Instant};

#[test]
fn host_sessions_lifecycle_shell_wrap_and_marks_cleared() {
    ensure_host_built();
    let root = short_sock_root(&std::env::temp_dir(), "hs");
    let out_file = root.join("env.out");
    let host = HostSessions::direct_at(root.join("h"));

    let cmd = format!(
        "echo \"CC=${{CLAUDECODE:-empty}} HOME_ENV=${{PR_WATCH_DEV_HOME:-unset}}\" > '{}'; sleep 30",
        out_file.display()
    );
    host.start("hs-life", &cmd);
    assert!(host.has("hs-life"), "session should be running");
    assert!(host.check("hs-life").unwrap(), "check should see session");
    assert!(
        host.list().contains(&"hs-life".to_string()),
        "list should include session"
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    while !out_file.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    let said = fs::read_to_string(&out_file).unwrap();
    assert!(
        said.contains("CC=empty"),
        "CLAUDECODE should be cleared: {said}"
    );

    host.kill("hs-life");
    assert!(!host.has("hs-life"), "kill should block until cleared");
    assert!(!host.meta_path("hs-life").exists());
    assert!(!host.sock_path("hs-life").exists());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn detached_restart_replaces_running_session() {
    ensure_host_built();
    let root = short_sock_root(&std::env::temp_dir(), "hs-rst");
    let host = HostSessions::direct_at(root.join("h"));
    let first_mark = root.join("first");
    let second_mark = root.join("second");

    host.start(
        "hs-restart",
        &format!("touch '{}'; sleep 30", first_mark.display()),
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    while !first_mark.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(first_mark.exists());

    let helper = root.join("restarter.sh");
    fs::write(
        &helper,
        format!("#!/bin/sh\ntouch '{}'\n", second_mark.display()),
    )
    .unwrap();
    let mut perms = fs::metadata(&helper).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    fs::set_permissions(&helper, perms).unwrap();

    restart_detached_with(&helper, &root, "hs-restart", "sleep 30");
    let wait_second = Instant::now() + Duration::from_secs(3);
    while !second_mark.exists() && Instant::now() < wait_second {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        second_mark.exists(),
        "detached restarter should run in its own pgid"
    );

    host.kill("hs-restart");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn short_sock_root_keeps_socket_under_limit_for_long_base() {
    ensure_host_built();
    let long_base = std::env::temp_dir().join("a".repeat(100));
    let root = short_sock_root(&long_base, "long");
    let host = HostSessions::direct_at(root.join("h"));
    assert!(
        host.sock_path("hs-restart").as_os_str().len() <= MAX_SOCK_PATH_BYTES,
        "socket path too long: {}",
        host.sock_path("hs-restart").display()
    );
    host.start("hs-x", "sleep 30");
    assert!(host.has("hs-x"), "session should start under short root");
    host.kill("hs-x");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn start_refuses_socket_path_over_limit_without_creating_files() {
    let long_root = std::env::temp_dir().join(format!(
        "prw-long-{}-{}",
        "x".repeat(85),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&long_root);
    let host = HostSessions::direct_at(long_root.join("h"));
    let sock = host.sock_path("hs-too-long");
    assert!(
        sock.as_os_str().len() > MAX_SOCK_PATH_BYTES,
        "test sock path should exceed limit: {}",
        sock.as_os_str().len()
    );
    let msg = host
        .sock_path_refusal("hs-too-long")
        .expect("expected refusal");
    assert!(msg.contains(&sock.as_os_str().len().to_string()), "{msg}");
    assert!(msg.contains(&MAX_SOCK_PATH_BYTES.to_string()), "{msg}");
    host.start("hs-too-long", "sleep 30");
    assert!(!host.has("hs-too-long"), "refused session must not start");
    assert!(!long_root.exists(), "refused start must not create files");
}

#[test]
fn start_exec_passes_structured_env_and_argv_without_shell_interpretation() {
    ensure_host_built();
    let root = short_sock_root(&std::env::temp_dir(), "hs-exec");
    let host = HostSessions::direct_at(root.join("h"));
    let out_file = root.join("exec.out");
    let marker = root.join("pwned");
    let helper = root.join("record.sh");
    fs::write(
        &helper,
        format!(
            "#!/bin/sh\nprintf 'FIRST=%s\\nARG=%s\\n' \"$FIRST\" \"$1\" > '{}'\nsleep 30\n",
            out_file.display()
        ),
    )
    .unwrap();
    let mut perms = fs::metadata(&helper).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    fs::set_permissions(&helper, perms).unwrap();

    let tricky = format!("abc1234; touch {}", marker.display());
    host.start_exec(
        "hs-exec",
        &prw_dev::control::ExecSpec {
            env: vec![prw_dev::control::EnvVar::new("FIRST", &tricky)],
            argv: vec![helper.display().to_string(), tricky.clone()],
        },
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    while !out_file.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    let said = fs::read_to_string(&out_file).unwrap();
    assert!(!marker.exists(), "metachars executed via shell");
    assert_eq!(said, format!("FIRST={tricky}\nARG={tricky}\n"));
    host.kill("hs-exec");
    let _ = fs::remove_dir_all(&root);
}
