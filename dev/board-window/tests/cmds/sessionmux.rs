use crate::common::{ensure_host_built, short_sock_root};
use prw_dev::cmds::sessionmux::SessionMux;
use prw_dev::control::{HostSessions, SessionHost};
use prw_types::statedir::StateDir;
use std::fs;
use std::time::{Duration, Instant};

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
    let root = short_sock_root(&std::env::temp_dir(), "smux-l");
    let state_path = root.join("h");
    let host = HostSessions::direct_at(state_path.clone());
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
