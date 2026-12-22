use prw_dev::ship::trylock::TryLock;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Barrier};
use std::time::Duration;

const HOLD: &str = "PRW_TEST_TRYLOCK_HOLD";
const TAKERS: usize = 8;

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("trylock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn winners(lock: &Path) -> usize {
    let start = Arc::new(Barrier::new(TAKERS));
    let takers: Vec<_> = (0..TAKERS)
        .map(|_| {
            let start = Arc::clone(&start);
            let lock = lock.to_path_buf();
            std::thread::spawn(move || {
                start.wait();
                TryLock::take(&lock)
            })
        })
        .collect();
    takers
        .into_iter()
        .map(|taker| taker.join().unwrap())
        .filter(|won| *won)
        .count()
}

fn pid_in(lock: &Path) -> String {
    fs::read_to_string(lock.join("pid")).unwrap_or_default()
}

fn waits_for(what: impl Fn() -> bool) -> bool {
    (0..300).any(|_| {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
        false
    })
}

fn holder(lock: &Path) -> Child {
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "trylock::a_child_takes_the_lock_and_holds_it",
            "--ignored",
            "--nocapture",
        ])
        .env(HOLD, lock)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let id = child.id().to_string();
    assert!(
        waits_for(|| pid_in(lock).trim() == id),
        "the child took the lock"
    );
    child
}

fn end(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
#[ignore = "the child of the two-process tests, run by them"]
fn a_child_takes_the_lock_and_holds_it() {
    let Some(lock) = std::env::var_os(HOLD).map(PathBuf::from) else {
        return;
    };
    if !TryLock::take(&lock) {
        return;
    }
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn of_eight_takers_of_a_free_lock_exactly_one_wins() {
    let dir = folder("free");
    for round in 0..200 {
        let lock = dir.join(format!(".round-{round}.lock"));
        assert_eq!(winners(&lock), 1, "round {round}");
        TryLock::free(&lock);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn of_eight_takers_of_a_dead_holders_lock_exactly_one_wins() {
    let dir = folder("dead");
    for round in 0..300 {
        let lock = dir.join(format!(".round-{round}.lock"));
        fs::create_dir_all(&lock).unwrap();
        fs::write(lock.join("pid"), "99999999").unwrap();
        assert_eq!(winners(&lock), 1, "round {round}");
        TryLock::free(&lock);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_lock_another_process_holds_is_not_taken_while_it_lives() {
    let dir = folder("child-lives");
    let lock = dir.join(".train.lock");
    let child = holder(&lock);
    let id = child.id().to_string();
    assert!(!TryLock::take(&lock));
    assert_eq!(pid_in(&lock).trim(), id, "the holder's pid stays");
    end(child);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_live_holder_whose_pid_file_reads_dead_still_keeps_the_lock() {
    let dir = folder("pid-reads-dead");
    let lock = dir.join(".train.lock");
    let child = holder(&lock);
    fs::write(lock.join("pid"), "99999999").unwrap();
    assert!(!TryLock::take(&lock), "the child holds the system lock");
    end(child);
    assert!(TryLock::take(&lock));
    assert_eq!(pid_in(&lock).trim(), std::process::id().to_string());
    TryLock::free(&lock);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_free_of_a_lock_whose_pid_is_no_longer_ours_lets_it_be_taken_again() {
    let dir = folder("not-ours");
    let lock = dir.join(".train.lock");
    assert!(TryLock::take(&lock));
    fs::write(lock.join("pid"), "99999999").unwrap();
    TryLock::free(&lock);
    assert_eq!(pid_in(&lock), "99999999", "a pid not ours is left alone");
    assert!(TryLock::take(&lock));
    fs::remove_dir_all(&lock).unwrap();
    TryLock::free(&lock);
    assert!(TryLock::take(&lock));
    TryLock::free(&lock);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_holder_that_dies_leaves_the_lock_free_to_take() {
    let dir = folder("child-dies");
    let lock = dir.join(".train.lock");
    end(holder(&lock));
    assert!(TryLock::take(&lock));
    assert_eq!(pid_in(&lock).trim(), std::process::id().to_string());
    TryLock::free(&lock);
    assert!(!lock.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_live_holder_on_the_old_lock_keeps_it() {
    let dir = folder("old-holder");
    let lock = dir.join(".train.lock");
    let sleep = Command::new("sleep").arg("30").spawn().unwrap();
    let id = sleep.id().to_string();
    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), &id).unwrap();
    assert!(!TryLock::take(&lock));
    assert_eq!(pid_in(&lock), id, "the folder and its pid stay");
    let entries: Vec<_> = fs::read_dir(&lock)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, ["pid"]);
    end(sleep);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_guard_holds_the_lock_and_frees_it_when_it_is_dropped() {
    let dir = folder("guard");
    let lock = dir.join(".train.lock");
    let guard = TryLock::guard(&lock);
    assert!(guard.is_some());
    assert_eq!(pid_in(&lock).trim(), std::process::id().to_string());
    assert!(TryLock::guard(&lock).is_none());
    assert!(!TryLock::take(&lock), "a refused guard frees nothing");
    drop(guard);
    assert!(TryLock::take(&lock));
    TryLock::free(&lock);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_guard_frees_the_lock_when_its_holder_panics() {
    let dir = folder("guard-panics");
    let lock = dir.join(".train.lock");
    let ended = std::panic::catch_unwind(|| {
        let _guard = TryLock::guard(&lock).unwrap();
        assert!(!TryLock::take(&lock));
        panic!("the holder's work broke");
    });
    assert_eq!(
        ended.unwrap_err().downcast_ref::<&str>(),
        Some(&"the holder's work broke")
    );
    assert!(TryLock::take(&lock));
    TryLock::free(&lock);
    let _ = fs::remove_dir_all(&dir);
}
