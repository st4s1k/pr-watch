use std::fs::{self, File};
use std::io::Write as _;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::json;

use super::{ConfigKept, ConfigReadError};
use prw_types::fresh_dir;

static COUNT_LOCK: Mutex<()> = Mutex::new(());

fn scratch_state(name: &str) -> StateDir {
    let dir = fresh_dir(&format!("prw-configkept-{name}"));
    StateDir::new(dir)
}

fn write_at(path: &std::path::Path, text: &str, modified: SystemTime) {
    let mut file = File::create(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
    file.set_modified(modified).unwrap();
}

#[test]
fn settled_requires_at_least_two_seconds_and_rejects_future_times() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
    assert!(!ConfigKept::settled(
        now - Duration::from_millis(1_999),
        now
    ));
    assert!(ConfigKept::settled(now - Duration::from_secs(2), now));
    assert!(ConfigKept::settled(now - Duration::from_secs(60), now));
    assert!(!ConfigKept::settled(now + Duration::from_secs(1), now));
}

#[test]
fn old_file_reads_once_while_young_and_future_files_read_each_time() {
    let _guard = COUNT_LOCK.lock().unwrap();

    let old = scratch_state("old");
    write_at(
        &old.config(),
        r#"{"a": 1}"#,
        SystemTime::now() - Duration::from_secs(60),
    );
    Loads::reset();
    assert_eq!(*ConfigKept::read(&old).unwrap(), json!({"a": 1}));
    assert_eq!(*ConfigKept::read(&old).unwrap(), json!({"a": 1}));
    assert_eq!(Loads::counts()[Load::Config as usize], 1);

    let young = scratch_state("young");
    fs::write(young.config(), r#"{"a": 2}"#).unwrap();
    Loads::reset();
    assert_eq!(*ConfigKept::read(&young).unwrap(), json!({"a": 2}));
    assert_eq!(*ConfigKept::read(&young).unwrap(), json!({"a": 2}));
    assert_eq!(Loads::counts()[Load::Config as usize], 2);

    let future = scratch_state("future");
    write_at(
        &future.config(),
        r#"{"a": 3}"#,
        SystemTime::now() + Duration::from_secs(60),
    );
    Loads::reset();
    assert_eq!(*ConfigKept::read(&future).unwrap(), json!({"a": 3}));
    assert_eq!(*ConfigKept::read(&future).unwrap(), json!({"a": 3}));
    assert_eq!(Loads::counts()[Load::Config as usize], 2);

    let _ = fs::remove_dir_all(&old);
    let _ = fs::remove_dir_all(&young);
    let _ = fs::remove_dir_all(&future);
}

#[test]
fn in_place_edit_of_same_length_within_two_seconds_is_read() {
    let state = scratch_state("in-place");
    fs::write(state.config(), r#"{"a": 1}"#).unwrap();
    assert_eq!(*ConfigKept::read(&state).unwrap(), json!({"a": 1}));

    fs::write(state.config(), r#"{"a": 2}"#).unwrap();
    assert_eq!(*ConfigKept::read(&state).unwrap(), json!({"a": 2}));

    let _ = fs::remove_dir_all(&state);
}

#[cfg(unix)]
#[test]
fn renamed_file_with_same_length_and_old_mtime_is_read() {
    let state = scratch_state("rename");
    let old_time = SystemTime::now() - Duration::from_secs(60);
    write_at(&state.config(), r#"{"a": 1}"#, old_time);
    assert_eq!(*ConfigKept::read(&state).unwrap(), json!({"a": 1}));

    let temp = state.config().with_extension("json.new");
    write_at(&temp, r#"{"a": 2}"#, old_time);
    fs::rename(&temp, state.config()).unwrap();

    assert_eq!(*ConfigKept::read(&state).unwrap(), json!({"a": 2}));

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn two_state_folders_keep_separate_values() {
    let one = scratch_state("one");
    let two = scratch_state("two");
    let old_time = SystemTime::now() - Duration::from_secs(60);
    write_at(&one.config(), r#"{"n": 1}"#, old_time);
    write_at(&two.config(), r#"{"n": 2}"#, old_time);

    assert_eq!(*ConfigKept::read(&one).unwrap(), json!({"n": 1}));
    assert_eq!(*ConfigKept::read(&two).unwrap(), json!({"n": 2}));
    assert_eq!(*ConfigKept::read(&one).unwrap(), json!({"n": 1}));

    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

#[test]
fn a_missing_file_is_no_problem_and_a_broken_one_is() {
    let _guard = COUNT_LOCK.lock().unwrap();
    let state = scratch_state("if-there");
    assert!(matches!(ConfigKept::read_if_there(&state), Ok(None)));

    fs::write(state.config(), "{broken").unwrap();
    assert!(matches!(
        ConfigKept::read_if_there(&state),
        Err(ConfigReadError::Parse(_))
    ));

    let _ = fs::remove_dir_all(&state);
}

#[test]
fn broken_file_is_never_kept_and_repaired_file_is_read() {
    let _guard = COUNT_LOCK.lock().unwrap();
    let state = scratch_state("broken");
    let old_time = SystemTime::now() - Duration::from_secs(60);
    write_at(&state.config(), "{broken", old_time);

    Loads::reset();
    assert!(matches!(
        ConfigKept::read(&state),
        Err(ConfigReadError::Parse(_))
    ));
    assert!(matches!(
        ConfigKept::read(&state),
        Err(ConfigReadError::Parse(_))
    ));
    assert_eq!(Loads::counts()[Load::Config as usize], 2);

    write_at(&state.config(), r#"{"ok": true}"#, old_time);
    assert_eq!(*ConfigKept::read(&state).unwrap(), json!({"ok": true}));

    let _ = fs::remove_dir_all(&state);
}
