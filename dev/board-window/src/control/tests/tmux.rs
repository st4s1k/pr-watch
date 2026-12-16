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
    let root = short_sock_root(&std::env::temp_dir(), "hs");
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
    let root = short_sock_root(&std::env::temp_dir(), "hs-rst");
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

#[test]
fn mux_selection_honors_prw_dev_mux_fallback() {
    assert!(!use_tmux_val(None));
    assert!(!use_tmux_val(Some("")));
    assert!(!use_tmux_val(Some("host")));
    assert!(use_tmux_val(Some("tmux")));
    assert!(!active_tmux_for(false, true));
    assert!(active_tmux_for(false, false));
    assert!(active_tmux_for(true, true));
    assert!(active_tmux_for(true, false));
    assert_eq!(
        attach_hint_for("pr-watch-queue", false),
        "prw-dev run attach pr-watch-queue"
    );
    assert_eq!(
        attach_hint_for("pr-watch-queue", true),
        "tmux attach -t pr-watch-queue"
    );
}

struct FakeLegacy {
    sessions: Vec<String>,
    killed: std::cell::RefCell<Vec<String>>,
}

impl Tmux for FakeLegacy {
    fn has(&self, name: &str) -> bool {
        self.sessions.iter().any(|s| s == name)
    }
    fn start(&self, _name: &str, _command: &str) {}
    fn kill(&self, name: &str) {
        self.killed.borrow_mut().push(name.to_string());
    }
    fn list(&self) -> Vec<String> {
        self.sessions.clone()
    }
}

#[test]
fn cutover_drains_legacy_tmux_once_and_spares_dev_chat() {
    let dir = std::env::temp_dir().join(format!("prw-cutover-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let legacy = FakeLegacy {
        sessions: vec![
            "pr-watch-queue".into(),
            "pr-watch-watchdog".into(),
            "pr-watch-dev".into(),
            "pr-watch-dev-2".into(),
            crate::watchdog::handover::HANDOVER_SESSION.into(),
            "other-session".into(),
        ],
        killed: std::cell::RefCell::new(Vec::new()),
    };

    let stopped = drain_legacy_tmux_on(&dir, &legacy, "2026-12-16T08:00:00");
    assert_eq!(
        stopped,
        vec![
            "pr-watch-queue".to_string(),
            "pr-watch-watchdog".to_string()
        ]
    );
    assert_eq!(*legacy.killed.borrow(), stopped);
    assert!(dir.join(".mux-cutover-done").exists());

    let again = drain_legacy_tmux_on(&dir, &legacy, "2026-12-16T08:01:00");
    assert_eq!(again, Vec::<String>::new());
    assert_eq!(legacy.killed.borrow().len(), 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn launchd_plist_includes_quiet_telemetry_env_and_escapes_xml() {
    let env = HostSessions::launchd_env_entries();
    for (key, val) in session_env::QUIET {
        assert!(
            env.iter().any(|(k, v)| *k == key && v == val),
            "missing QUIET env {key}={val}"
        );
    }
    let args = vec!["/bin/pr-watch-session".to_string(), "a&b<c>".to_string()];
    let xml = HostSessions::build_launchd_plist("local.pr-watch-host.test", &args, &env);
    assert!(xml.contains("<string>a&amp;b&lt;c&gt;</string>"), "{xml}");
    assert!(xml.contains("<key>DISABLE_TELEMETRY</key>"), "{xml}");
    assert!(xml.contains("<key>DO_NOT_TRACK</key>"), "{xml}");
    let flat: String = xml.split_whitespace().collect();
    assert!(
        flat.contains("<key>ProcessType</key><string>Interactive</string>"),
        "{xml}"
    );
    assert!(!xml.contains("Background"), "{xml}");
}

#[test]
fn launchd_timeout_boots_out_and_removes_plist_without_double_start() {
    let dir = std::env::temp_dir().join(format!("prw-launchd-to-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let plist = dir.join("slow.plist");
    let mut pre_booted = false;
    let mut booted_out = false;
    let outcome = HostSessions::run_launchd_lifecycle(
        &plist,
        "<plist/>",
        Duration::from_millis(50),
        || pre_booted = true,
        Path::exists,
        || false,
        || booted_out = true,
    );
    assert_eq!(outcome, LaunchdOutcome::TimedOut);
    assert!(pre_booted);
    assert!(booted_out, "timeout must bootout loaded launchd job");
    assert!(!plist.exists(), "timeout must remove plist file");

    let mut booted_out_unavail = false;
    let unavail = HostSessions::run_launchd_lifecycle(
        &plist,
        "<plist/>",
        Duration::from_millis(50),
        || {},
        |_| false,
        || false,
        || booted_out_unavail = true,
    );
    assert_eq!(unavail, LaunchdOutcome::Unavailable);
    assert!(!booted_out_unavail);
    assert!(!plist.exists());

    let mut live_pre_bootout = false;
    let mut live_bootstrap = false;
    let live = HostSessions::run_launchd_lifecycle(
        &plist,
        "<plist/>",
        Duration::from_millis(50),
        || live_pre_bootout = true,
        |_| {
            live_bootstrap = true;
            true
        },
        || true,
        || {},
    );
    assert_eq!(live, LaunchdOutcome::Started);
    assert!(
        !live_pre_bootout,
        "already-live session must not be booted out"
    );
    assert!(
        !live_bootstrap,
        "already-live session must not be bootstrapped again"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn short_sock_root_keeps_socket_under_limit_for_long_base() {
    ensure_host_built();
    let long_base = std::env::temp_dir().join("a".repeat(100));
    let root = short_sock_root(&long_base, "long");
    let host = HostSessions::direct_at(root.join("h"), root.join("host"));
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
    let host = HostSessions::direct_at(long_root.join("h"), long_root.join("host"));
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
