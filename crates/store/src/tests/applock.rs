use prw_types::statedir::StateDir;

use super::*;

#[test]
fn acquires_writes_pid_reports_running_and_releases_on_drop() {
    let dir = std::env::temp_dir().join(format!("prw-applock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);

    assert!(!AppLock::is_running(&state).unwrap());
    let lock = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");
    assert!(AppLock::is_running(&state).unwrap());
    let path = state.app_lock();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    assert!(AppLock::acquire(&state, false).unwrap().is_none());

    drop(lock);
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written.trim(), std::process::id().to_string());
    assert!(!AppLock::is_running(&state).unwrap());
    let again = AppLock::acquire(&state, false).unwrap();
    assert!(again.is_some());
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn acquire_with_wait_acquires_when_holder_drops_and_gives_none_after_the_wait() {
    let dir = std::env::temp_dir().join(format!("prw-applock-wait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);

    let lock = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");

    let held = AppLock::acquire_with_wait(&state, Some(Duration::from_millis(80))).unwrap();
    assert!(held.is_none());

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

#[test]
fn a_lock_file_that_cannot_be_opened_is_an_error_not_a_stopped_app() {
    let dir = std::env::temp_dir().join(format!("prw-applock-unreadable-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    std::fs::create_dir_all(state.app_lock()).unwrap();

    let answer = AppLock::is_running(&state);

    let _ = std::fs::remove_dir_all(&dir);
    let why = answer.expect_err("a folder is no lock file");
    assert!(why.line.starts_with("app lock open failed: "), "{why}");
}
