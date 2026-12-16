use super::*;
use std::fs;
use std::sync::OnceLock;

fn ensure_host_built() {
    static BUILT: OnceLock<()> = OnceLock::new();
    BUILT.get_or_init(|| {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        let release = repo.join("target/release/pr-watch-session");
        let debug = repo.join("target/debug/pr-watch-session");
        if release.is_file() || debug.is_file() {
            return;
        }
        let status = Command::new(crate::program::Program::cargo())
            .args(["build", "-p", "prw-host", "--manifest-path"])
            .arg(repo.join("Cargo.toml"))
            .status()
            .unwrap();
        assert!(status.success(), "cargo build -p prw-host failed");
    });
}

#[test]
fn a_named_dev_home_goes_into_the_new_session() {
    assert_eq!(
        RealTmux::start_args("a", "run", Some("/h".into())),
        [
            "new-session",
            "-d",
            "-s",
            "a",
            "-e",
            "PR_WATCH_DEV_HOME=/h",
            "run"
        ]
    );
    assert_eq!(
        RealTmux::start_args("a", "run", None),
        ["new-session", "-d", "-s", "a", "run"]
    );
}

#[test]
fn host_sessions_lifecycle_shell_wrap_and_marks_cleared() {
    ensure_host_built();
    let root = std::env::temp_dir().join(format!("prw-hs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let out_file = root.join("env.out");
    let host = HostSessions::direct_at(root.join("h"), root.join("host"));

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
    let root = std::env::temp_dir().join(format!("prw-hs-rst-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let host = HostSessions::direct_at(root.join("h"), root.join("host"));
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
