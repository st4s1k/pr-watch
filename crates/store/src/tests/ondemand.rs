use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::*;
use prw_core::filelock::FileLock;

struct Home {
    folder: PathBuf,
    state: StateDir,
}

impl Home {
    fn new(name: &str) -> Home {
        let folder =
            std::env::temp_dir().join(format!("prw-ondemand-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        Home {
            state: StateDir::new(&folder),
            folder,
        }
    }

    fn clone_of(&self, name: &str) -> PathBuf {
        let clone = self.state.checkouts().join(".repos").join(name);
        fs::create_dir_all(clone.join(".git")).unwrap();
        clone
    }

    fn read_days_ago(&self, name: &str, days: u64) -> PathBuf {
        let clone = self.clone_of(name);
        let at = SystemTime::now() - Duration::from_secs(days * 86_400);
        Stamps::of(&clone).touch(MARK, at);
        clone
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_clone_last_read_longer_ago_than_the_days_is_dropped() {
    let home = Home::new("old");
    let old = home.read_days_ago("acme__money-lib", 8);
    let dropped = OnDemand::of(&home.state).drop_unread(7);
    assert_eq!(dropped, vec!["acme__money-lib".to_string()]);
    assert!(!old.exists());
}

#[test]
fn a_clone_read_today_stays() {
    let home = Home::new("today");
    let fresh = home.clone_of("acme__money-lib");
    OnDemand::read(&fresh);
    assert_eq!(
        OnDemand::of(&home.state).drop_unread(7),
        Vec::<String>::new()
    );
    assert!(fresh.exists());
}

#[test]
fn a_watched_repos_clone_has_no_mark_and_stays_however_old() {
    let home = Home::new("watched");
    let watched = home.clone_of("orders");
    Stamps::of(&watched).touch(
        "refs%2Fremotes%2Forigin%2Fmain",
        SystemTime::now() - Duration::from_hours(2160),
    );
    assert_eq!(
        OnDemand::of(&home.state).drop_unread(7),
        Vec::<String>::new()
    );
    assert!(watched.exists());
}

#[test]
fn a_clone_in_use_stays() {
    let home = Home::new("in-use");
    let old = home.read_days_ago("acme__money-lib", 30);
    let lock = old.parent().unwrap().join("acme__money-lib.lock");
    let _in_use = FileLock::wait(&lock).unwrap();
    assert_eq!(
        OnDemand::of(&home.state).drop_unread(7),
        Vec::<String>::new()
    );
    assert!(old.exists());
}
