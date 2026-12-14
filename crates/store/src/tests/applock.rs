use prw_types::statedir::StateDir;

use super::*;

#[test]
fn acquires_writes_pid_reports_running_and_releases_on_drop() {
    let dir = std::env::temp_dir().join(format!("prw-applock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);

    assert!(!AppLock::is_running(&state));
    let lock = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");
    assert!(AppLock::is_running(&state));
    assert_eq!(AppLock::pid(&state), Some(std::process::id()));
    assert_eq!(lock.holder_pid(), std::process::id());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(lock.path()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    assert!(AppLock::acquire(&state, false).unwrap().is_none());

    drop(lock);
    assert!(!AppLock::is_running(&state));
    let again = AppLock::acquire(&state, false).unwrap();
    assert!(again.is_some());
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn acquire_with_wait_acquires_when_holder_drops_and_errors_on_timeout() {
    let dir = std::env::temp_dir().join(format!("prw-applock-wait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);

    let lock = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");

    let err = AppLock::acquire_with_wait(&state, Some(Duration::from_millis(80)))
        .err()
        .expect("timeout error");
    assert_eq!(err.code, 2);

    let dropper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        drop(lock);
    });
    let next = AppLock::acquire_with_wait(&state, Some(Duration::from_secs(2)))
        .unwrap()
        .expect("acquired after drop");
    dropper.join().unwrap();
    drop(next);
    let _ = std::fs::remove_dir_all(&dir);
}
