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

    assert_eq!(SessionMux::attach(&root, &[]), 2);
    assert_eq!(SessionMux::screen(&root, &[]), 2);
    assert_eq!(SessionMux::screen(&root, &["a".into(), "b".into()]), 2);
    assert_eq!(SessionMux::attach(&root, &["no-such-session".into()]), 1);
    assert_eq!(SessionMux::screen(&root, &["no-such-session".into()]), 1);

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
        if let Ok(text) = SessionMux::screen_in(&state, "screen-live") {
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

#[test]
fn screen_via_tmux_reads_pane_and_handles_missing_session() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("prw-smux-tmux-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let fake = root.join("fake-tmux");
    fs::write(
        &fake,
        "#!/bin/sh\nif [ \"$4\" = \"=pr-watch-queue\" ]; then echo \"line1\"; echo \"line2\"; exit 0; fi\necho \"can't find session\" >&2\nexit 1\n",
    )
    .unwrap();
    let mut perms = fs::metadata(&fake).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&fake, perms).unwrap();

    let got = SessionMux::screen_via_tmux(fake.to_str().unwrap(), "pr-watch-queue").unwrap();
    assert_eq!(got, "line1\nline2");

    let err = SessionMux::screen_via_tmux(fake.to_str().unwrap(), "missing").unwrap_err();
    assert!(err.to_string().contains("can't find session"), "{err}");

    let _ = fs::remove_dir_all(&root);
}
