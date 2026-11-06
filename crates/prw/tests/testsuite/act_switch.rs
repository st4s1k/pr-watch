//! The switch's two acts that cannot be taken back, each on its own: the old LaunchAgent is booted out and its plist
//! removed, and the old app's tmux server is ended, but only once no session of it is at work.
use crate::common;

use common::switchworld::{Old, LABEL};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn kills(old: &Old) -> usize {
    old.calls("tmux.log")
        .iter()
        .filter(|call| call.contains(&"kill-server".to_string()))
        .count()
}

#[test]
fn the_old_launch_agent_is_booted_out_and_its_plist_removed() {
    let old = Old::new(CONFIG);
    old.launch_agent();
    let plist = old.home(&format!("Library/LaunchAgents/{LABEL}.plist"));

    let run = old.switch();
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(!plist.exists(), "{}", run.out);
    let calls = old.calls("launchctl.log");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0][0], "bootout");
    assert!(
        calls[0][1].starts_with("gui/") && calls[0][1].ends_with(&format!("/{LABEL}")),
        "{calls:?}"
    );

    // not loaded any more (launchd says so): the plist goes all the same, and a second run asks launchd nothing
    old.launch_agent();
    std::fs::remove_file(old.s.root().join("launchctl-loaded")).unwrap();
    let run = old.switch();
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(!plist.exists(), "{}", run.out);
    let calls = old.calls("launchctl.log").len();
    assert_eq!(calls, 2);
    assert_eq!(old.switch().code, 0);
    assert_eq!(old.calls("launchctl.log").len(), calls, "no plist, no call");
}

#[test]
fn the_old_tmux_server_ends_once_no_session_works() {
    let old = Old::new(CONFIG);
    // one session is at work, one waits for you: the server stays, and the switch says so
    old.tmux(&[
        ("review-1", "✻ Reading… (12s · esc to interrupt)"),
        ("review-2", "❯ waiting for you"),
    ]);
    let run = old.switch();
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(kills(&old), 0, "{:?}", old.calls("tmux.log"));
    assert!(run.out.contains("review-1"), "{}", run.out);
    assert_eq!(old.memory("switch-tmux").as_deref(), Some("waiting"));

    // none works any more: the next run ends the server, once
    old.tmux(&[("review-1", "❯ done"), ("review-2", "❯ waiting for you")]);
    let run = old.switch();
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(kills(&old), 1, "{:?}", old.calls("tmux.log"));
    assert_eq!(old.memory("switch-tmux").as_deref(), Some("ended"));
    assert!(!old.s.root().join("tmux-sessions").exists());
    assert_eq!(old.switch().code, 0);
    assert_eq!(kills(&old), 1, "no server, no second kill");
}
