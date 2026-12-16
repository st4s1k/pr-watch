use super::*;
use crate::control::{HostSessions, Tmux};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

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
fn attach_and_screen_reject_bad_usage_and_missing_session() {
    let root = std::env::temp_dir().join(format!("prw-smux-u-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();

    assert_eq!(attach(&root, &[]), 2);
    assert_eq!(screen(&root, &[]), 2);
    assert_eq!(screen(&root, &["a".into(), "b".into()]), 2);
    assert_eq!(attach(&root, &["no-such-session".into()]), 1);
    assert_eq!(screen(&root, &["no-such-session".into()]), 1);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn screen_prints_live_host_lines() {
    ensure_host_built();
    let root = std::env::temp_dir().join(format!("prw-smux-l-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let state_path = root.join("h");
    let host = HostSessions::direct_at(state_path.clone(), root.join("host"));
    let state = StateDir::new(state_path);

    host.start("screen-live", "echo HELLO_SCREEN_OK; sleep 30");
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut got = String::new();
    while Instant::now() < deadline {
        if let Ok(text) = screen_in(&state, "screen-live") {
            if text.contains("HELLO_SCREEN_OK") {
                got = text;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    host.kill("screen-live");
    let _ = fs::remove_dir_all(&root);
    assert!(
        got.contains("HELLO_SCREEN_OK"),
        "expected screen output, got: {got:?}"
    );
}
