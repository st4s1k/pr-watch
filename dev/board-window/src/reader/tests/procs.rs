use super::panes_by;
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn script(name: &str, body: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-procs-{}-{name}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("fake-tmux");
    fs::write(&path, body).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();
    path
}

#[test]
fn panes_missing_tmux_is_an_error() {
    let err = panes_by("/nonexistent-tmux-binary-for-test").unwrap_err();
    assert!(err.to_string().contains("tmux"), "{err}");
}

#[test]
fn panes_no_server_running_is_empty_ok() {
    let bin = script(
        "noserver",
        "#!/bin/sh\necho 'no server running on /tmp/tmux' >&2\nexit 1\n",
    );
    let got = panes_by(bin.to_str().unwrap()).unwrap();
    let _ = fs::remove_dir_all(bin.parent().unwrap());
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn panes_other_exit_is_an_error() {
    let bin = script("fail", "#!/bin/sh\necho 'permission denied' >&2\nexit 1\n");
    let err = panes_by(bin.to_str().unwrap()).unwrap_err();
    let _ = fs::remove_dir_all(bin.parent().unwrap());
    assert!(
        err.to_string().contains("tmux: exit 1: permission denied"),
        "{err}"
    );
}
