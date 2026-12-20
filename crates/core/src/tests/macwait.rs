use std::fs;
use std::time::Duration;

use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use super::{Macwait, Mark};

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
    };
    let live_file = folder.join(format!("{}.json", live_mark.pid));
    fs::write(&live_file, serde_json::to_string(&live_mark).unwrap()).unwrap();

    let dead_mark = Mark {
        pid: 999_999,
        since: now,
        folder: "/work/PROJ-2".into(),
        key: Some("PROJ-2".into()),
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
