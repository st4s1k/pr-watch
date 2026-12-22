use std::fs;
use std::time::Duration;

use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use super::{Macwait, Mark, Wait};

const HOUR: i64 = 3600;

#[test]
fn live_keeps_mark_across_eight_hour_sleep_and_removes_dead_pid() {
    uncounted::reset();
    let root = std::env::temp_dir().join(format!("prw-macwait-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let state = StateDir::new(root.clone());
    let wait = Macwait::new(&state);
    let folder = state.join("macwait");
    fs::create_dir_all(&folder).unwrap();

    let now = clock::now();
    let started = now - 8 * HOUR;
    uncounted::tick_at(started, Duration::from_secs(10));
    uncounted::tick_at(now, Duration::from_secs(10));

    let live_mark = Mark {
        pid: std::process::id(),
        since: started,
        folder: "/work/PROJ-1".into(),
        key: Some("PROJ-1".into()),
        wait: Wait::Mac,
    };
    let live_file = folder.join(format!("{}.json", live_mark.pid));
    fs::write(&live_file, serde_json::to_string(&live_mark).unwrap()).unwrap();

    let dead_mark = Mark {
        pid: 999_999,
        since: now,
        folder: "/work/PROJ-2".into(),
        key: Some("PROJ-2".into()),
        wait: Wait::Mac,
    };
    let dead_file = folder.join(format!("{}.json", dead_mark.pid));
    fs::write(&dead_file, serde_json::to_string(&dead_mark).unwrap()).unwrap();

    let marks = wait.live();
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].pid, live_mark.pid);
    assert!(!dead_file.exists());
    assert!(live_file.exists());

    uncounted::reset();
    let _ = fs::remove_dir_all(&root);
}

fn build_wait() -> Wait {
    Wait::Build {
        of: Some("fix-2".into()),
        waiter: Some("fix-1".into()),
    }
}

#[test]
fn a_mark_lives_as_long_as_its_wait_may_last() {
    let state = StateDir::new(prw_types::fresh_dir("prw-macwait-limit"));
    let wait = Macwait::new(&state);
    let folder = state.join("macwait");
    fs::create_dir_all(&folder).unwrap();
    let shown_after = |minutes: i64, wait_for: Wait| {
        let mark = Mark {
            pid: std::process::id(),
            since: clock::now() - minutes * 60,
            folder: "/work/PROJ-1".into(),
            key: None,
            wait: wait_for,
        };
        fs::write(folder.join("1.json"), serde_json::to_string(&mark).unwrap()).unwrap();
        wait.live().len()
    };
    assert_eq!(shown_after(9, Wait::Mac), 1);
    assert_eq!(shown_after(20, Wait::Mac), 0);
    assert_eq!(shown_after(29, build_wait()), 1);
    assert_eq!(shown_after(40, build_wait()), 0);
}

#[test]
fn a_mark_is_there_while_it_is_held_and_says_the_last_wait() {
    let state = StateDir::new(prw_types::fresh_dir("prw-macwait-held"));
    let wait = Macwait::new(&state);
    let mut held = wait.begin("/work/PROJ-1", Wait::Mac);
    let since = wait.live()[0].since;
    held.turn_to(build_wait());
    let marks = wait.live();
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].wait, build_wait());
    assert_eq!(marks[0].since, since);
    drop(held);
    assert!(wait.live().is_empty());
}

#[test]
fn a_mark_of_an_older_pr_watch_waits_for_the_mac() {
    let old = r#"{"pid":7,"since":1,"folder":"/work","key":null}"#;
    assert_eq!(serde_json::from_str::<Mark>(old).unwrap().wait, Wait::Mac);
}
