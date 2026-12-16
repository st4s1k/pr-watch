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
