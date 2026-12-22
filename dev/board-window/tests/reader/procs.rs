use prw_dev::reader::procs::{panes_by, panes_from_meta, Proc};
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

#[test]
fn panes_from_meta_filters_dead_pids() {
    let dir = std::env::temp_dir().join(format!("prw-meta-procs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("pr-watch-queue.meta.json"),
        r#"{"name":"pr-watch-queue","pid":101,"host_pid":100}"#,
    )
    .unwrap();
    fs::write(
        dir.join("pr-watch-dead.meta.json"),
        r#"{"name":"pr-watch-dead","pid":999,"host_pid":998}"#,
    )
    .unwrap();
    fs::write(dir.join("ignored.txt"), "not meta").unwrap();
    let table = vec![Proc {
        pid: "101".into(),
        ppid: "100".into(),
        secs: 5,
        command: "prw-dev run loop".into(),
    }];
    let got = panes_from_meta(&dir, &table);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(got, vec![("pr-watch-queue".to_string(), "101".to_string())]);
}
