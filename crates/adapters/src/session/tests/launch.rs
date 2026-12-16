use super::*;
use serde_json::json;
use std::os::unix::process::ExitStatusExt;

#[test]
fn an_early_end_says_how_the_program_ended() {
    let status = std::process::ExitStatus::from_raw(256);
    let said = ended_at_once(status, Some(&json!({"how": "Terminated by Hangup"}))).to_string();
    assert!(said.contains("Terminated by Hangup"), "{said}");
    assert!(ended_at_once(status, None)
        .to_string()
        .contains("kept no word"));
}

#[test]
fn eagain_is_not_collapsed_to_host_ended_at_once() {
    let status = std::process::ExitStatus::from_raw(i32::from(EAGAIN_EXIT) << 8);
    let err = ended_at_once(status, None);
    match err {
        StartError::HostNotStarted(io_err) => {
            assert_eq!(io_err.raw_os_error(), Some(libc::EAGAIN));
        }
        other => panic!("expected HostNotStarted(EAGAIN), got {other:?}"),
    }
}

#[test]
fn with_host_uses_explicit_file_and_rejects_missing_file() {
    let root = std::env::temp_dir().join(format!("prw-launch-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let state = StateDir::new(root.clone());
    let missing = root.join("missing-host");
    let present = root.join("present-host");
    std::fs::write(&present, b"").unwrap();

    assert!(matches!(
        Launch::new(&state).with_host(missing).host_exe(),
        Err(StartError::HostMissing(_))
    ));
    assert_eq!(
        Launch::new(&state)
            .with_host(present.clone())
            .host_exe()
            .unwrap(),
        present
    );

    let _ = std::fs::remove_dir_all(&root);
}
