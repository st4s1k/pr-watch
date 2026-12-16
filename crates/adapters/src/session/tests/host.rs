use tokio::sync::mpsc::channel;

use super::*;

#[test]
fn a_viewer_too_slow_for_its_frames_is_let_go_so_it_attaches_again() {
    let (slow, _slow_frames) = channel::<Frame>(1);
    let (quick, mut quick_frames) = channel::<Frame>(2);
    let mut watchers = vec![(1, slow), (2, quick)];

    tell_each(&mut watchers, &Frame::new(Kind::Output, "a"));
    tell_each(&mut watchers, &Frame::new(Kind::Output, "b"));

    let left: Vec<u64> = watchers.iter().map(|(id, _)| *id).collect();
    assert_eq!(left, vec![2]);
    assert_eq!(quick_frames.try_recv().unwrap().body, b"a");
    assert_eq!(quick_frames.try_recv().unwrap().body, b"b");
}

#[cfg(unix)]
#[test]
fn host_kills_pgid_and_writes_meta_json() {
    use crate::session::client::Client;
    use crate::session::hoststart::HostStart;
    use prw_types::sessionid::SessionId;
    use prw_types::statedir::StateDir;
    use std::time::{Duration, Instant};

    let root = std::env::temp_dir().join(format!("prw-hm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let pid_file = root.join("grandchild.pid");
    let state = StateDir::new(root.clone());
    let id: SessionId = "pgid-test".parse().unwrap();
    let script = format!("sleep 30 & echo $! > '{}'; wait", pid_file.display());

    let state_thread = state.clone();
    let handle = std::thread::spawn(move || {
        let cmd = vec!["/bin/sh".to_string(), "-c".to_string(), script];
        let start = HostStart {
            id: Some("pgid-test"),
            job: "dev",
            ticket: "",
            pr: "",
            command: &cmd,
        };
        Host::new(&state_thread).run(&start)
    });

    let meta = Host::new(&state).meta_path("pgid-test");
    let deadline = Instant::now() + Duration::from_secs(5);
    while (!meta.exists() || !pid_file.exists()) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(meta.exists(), "meta.json should exist while host runs");
    let meta_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
    assert_eq!(meta_json["name"], "pgid-test");
    assert!(meta_json["pid"].as_u64().is_some());

    let grandchild_pid: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(unsafe { libc::kill(grandchild_pid, 0) }, 0);

    Client::new(&state).end(&id).unwrap();
    let _ = handle.join().unwrap();

    let wait_dead = Instant::now() + Duration::from_secs(3);
    while unsafe { libc::kill(grandchild_pid, 0) } == 0 && Instant::now() < wait_dead {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_ne!(
        unsafe { libc::kill(grandchild_pid, 0) },
        0,
        "grandchild in PTY pgid should be killed"
    );
    assert!(!meta.exists(), "meta.json should be removed on exit");
    assert!(
        !Endpoint::new(&state)
            .folder()
            .join("pgid-test.sock")
            .exists(),
        "socket should be removed on exit"
    );

    let _ = std::fs::remove_dir_all(&root);
}
