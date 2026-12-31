#![allow(unsafe_code)]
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
fn host_write_meta_uses_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = prw_types::fresh_dir("prw-host-meta-private");
    let state = StateDir::new(root.join("state"));
    let host = Host::new(&state);
    host.write_meta("meta-priv", Some(42));
    let meta = host.meta_path("meta-priv");

    assert_eq!(
        std::fs::metadata(&*state).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(meta.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(&meta).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn host_kills_pgid_and_writes_meta_json() {
    use crate::session::client::Client;
    use crate::session::hoststart::HostStart;
    use prw_types::sessionid::SessionId;
    use prw_types::statedir::StateDir;
    use std::time::{Duration, Instant};

    let root = prw_types::fresh_dir("prw-hm");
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

#[cfg(unix)]
mod label {
    use super::*;
    use crate::session::launchd::tests::{folder, Fake};
    use prw_types::statedir::StateDir;

    fn run_with(name: &str, handoff: Option<&str>) -> (Vec<String>, String) {
        let root = folder(name);
        std::fs::create_dir_all(&root).unwrap();
        let out = root.join("label.txt");
        std::env::set_var(launchd::LABEL, "local.test.inherited");
        match handoff {
            Some(body) => {
                let file = root.join("job.env");
                std::fs::write(&file, body).unwrap();
                std::env::set_var(launchd::ENV_FILE, &file);
            }
            None => std::env::remove_var(launchd::ENV_FILE),
        }
        let state = StateDir::new(root.clone());
        let cmd = vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            format!(
                "printf %s \"${{PRW_LAUNCHD_LABEL-none}}\" > '{}'",
                out.display()
            ),
        ];
        let start = HostStart {
            id: Some("label-test"),
            job: "dev",
            ticket: "",
            pr: "",
            command: &cmd,
        };
        let fake = Fake::new(&root, vec![]);
        Host::new(&state).with_launchctl(&fake).run(&start);
        let seen = std::fs::read_to_string(&out).unwrap_or_default();
        let events = fake.seen();
        let _ = std::fs::remove_dir_all(root);
        (events, seen)
    }

    #[test]
    fn a_host_that_launchd_did_not_start_leaves_no_job_whatever_label_it_inherited() {
        let (events, seen) = run_with("lbl-in", None);

        assert_eq!(events, Vec::<String>::new());
        assert_eq!(seen, "none");
    }

    #[test]
    fn a_host_that_launchd_started_leaves_its_own_job_and_hands_its_command_no_label() {
        let (events, seen) = run_with(
            "lbl-own",
            Some(r#"[["PRW_LAUNCHD_LABEL","local.test.stale"]]"#),
        );

        assert_eq!(events, ["bootout local.test.inherited"]);
        assert_eq!(seen, "none");
    }
}

#[cfg(unix)]
struct Typed {
    sent: Result<(), prw_core::session::ClientError>,
    info: Result<serde_json::Value, prw_core::session::ClientError>,
    heard: usize,
}

#[cfg(unix)]
fn type_into(name: &str, writes: usize, text: &str) -> Typed {
    use crate::session::client::Client;
    use crate::session::hoststart::HostStart;
    use std::time::{Duration, Instant};

    let root = prw_types::fresh_dir(&format!("prw-{name}"));
    let heard = root.join("heard");
    let script = format!(
        "stty raw -echo; echo ready; sleep 1; head -c {writes} /dev/zero | tr '\\0' x; head -c {} > '{}'; sleep 60",
        text.len(),
        heard.display()
    );
    let state = StateDir::new(root.clone());
    let id: SessionId = name.parse().unwrap();
    let (host_state, host_name) = (state.clone(), name.to_string());
    let host = std::thread::spawn(move || {
        let command = vec!["/bin/sh".to_string(), "-c".to_string(), script];
        Host::new(&host_state).run(&HostStart {
            id: Some(&host_name),
            job: "fix",
            ticket: "",
            pr: "",
            command: &command,
        })
    });
    let client = Client::new(&state);
    let ready = Instant::now() + Duration::from_secs(20);
    while Instant::now() < ready
        && !client
            .screen(&id)
            .is_ok_and(|screen| screen.to_string().contains("ready"))
    {
        std::thread::sleep(Duration::from_millis(25));
    }
    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(Host::new(&state).meta_path(name)).unwrap())
            .unwrap();
    let program = i32::try_from(meta["pid"].as_i64().unwrap()).unwrap();

    let sent = client.send(&id, text);
    let info = client.info(&id);
    let len = || std::fs::metadata(&heard).map_or(0, |file| file.len());
    let read = Instant::now() + Duration::from_secs(5);
    while Instant::now() < read && len() < text.len() as u64 {
        std::thread::sleep(Duration::from_millis(25));
    }
    let heard = usize::try_from(len()).unwrap();

    unsafe {
        libc::kill(-program, libc::SIGKILL);
    }
    if sent.is_ok() {
        let _ = host.join().unwrap();
    }
    let _ = std::fs::remove_dir_all(&root);
    Typed { sent, info, heard }
}

#[cfg(unix)]
#[test]
fn a_long_message_to_a_quiet_program_arrives_whole() {
    let text = "m".repeat(60_000);
    let typed = type_into("quiet", 0, &text);
    assert!(typed.sent.is_ok(), "{:?}", typed.sent);
    assert!(typed.info.is_ok(), "{:?}", typed.info);
    assert_eq!(typed.heard, text.len());
}

#[cfg(unix)]
#[test]
fn a_long_message_to_a_program_that_is_writing_arrives_whole() {
    let text = "m".repeat(60_000);
    let typed = type_into("busy", 400_000, &text);
    assert!(
        typed.sent.is_ok() && typed.info.is_ok(),
        "the host hangs: sent {:?}, info {:?}, {} of {} bytes heard",
        typed.sent,
        typed.info,
        typed.heard,
        text.len()
    );
    assert_eq!(typed.heard, text.len());
}

#[cfg(unix)]
fn start_host(
    name: &str,
    script: String,
) -> (
    std::path::PathBuf,
    StateDir,
    SessionId,
    i32,
    std::thread::JoinHandle<ExitCode>,
) {
    use crate::session::client::Client;
    use crate::session::hoststart::HostStart;
    use std::time::{Duration, Instant};

    let root = prw_types::fresh_dir(&format!("prw-{name}"));
    let state = StateDir::new(root.clone());
    let id: SessionId = name.parse().unwrap();
    let (host_state, host_name) = (state.clone(), name.to_string());
    let host = std::thread::spawn(move || {
        let command = vec!["/bin/sh".to_string(), "-c".to_string(), script];
        Host::new(&host_state).run(&HostStart {
            id: Some(&host_name),
            job: "fix",
            ticket: "",
            pr: "",
            command: &command,
        })
    });
    let client = Client::new(&state);
    let ready = Instant::now() + Duration::from_secs(20);
    while Instant::now() < ready
        && !client
            .screen(&id)
            .is_ok_and(|screen| screen.to_string().contains("ready"))
    {
        std::thread::sleep(Duration::from_millis(25));
    }
    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(Host::new(&state).meta_path(name)).unwrap())
            .unwrap();
    let program = i32::try_from(meta["pid"].as_i64().unwrap()).unwrap();
    (root, state, id, program, host)
}

#[cfg(unix)]
#[test]
fn end_stops_a_host_whose_write_is_stuck() {
    use crate::session::client::Client;
    use prw_core::session::ClientError;
    use std::time::{Duration, Instant};

    let (root, state, id, program, host) =
        start_host("stuck-end", "stty raw -echo; echo ready; sleep 60".into());
    let client = Client::new(&state);
    let big = "w".repeat(16_384);
    let mut refused = false;
    for _ in 0..(KEYS_CAPACITY + 16) {
        if matches!(client.send(&id, &big), Err(ClientError::NotTakingInput(_))) {
            refused = true;
            break;
        }
    }
    assert!(refused, "deaf program must fill the writer channel");

    let ended = client.end(&id);
    assert!(ended.is_ok(), "{ended:?}");

    let (done, done_rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = done.send(host.join().is_ok());
    });
    assert_eq!(
        done_rx.recv_timeout(Duration::from_secs(5)),
        Ok(true),
        "host must return after end even with a stuck write"
    );

    let wait_dead = Instant::now() + Duration::from_secs(3);
    while unsafe { libc::kill(program, 0) } == 0 && Instant::now() < wait_dead {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_ne!(unsafe { libc::kill(program, 0) }, 0, "program must be gone");
    assert!(
        !Host::new(&state).meta_path("stuck-end").exists(),
        "meta.json must be removed"
    );
    assert!(
        !Endpoint::new(&state)
            .folder()
            .join("stuck-end.sock")
            .exists(),
        "socket must be removed"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_full_input_channel_refuses_send_and_press_at_once() {
    use crate::session::client::Client;
    use prw_core::session::ClientError;
    use std::time::{Duration, Instant};

    let (root, state, id, _program, host) =
        start_host("full-chan", "stty raw -echo; echo ready; sleep 60".into());
    let client = Client::new(&state);
    let big = "f".repeat(16_384);
    let start = Instant::now();
    let mut send_err = None;
    for _ in 0..(KEYS_CAPACITY + 16) {
        if let Err(err) = client.send(&id, &big) {
            send_err = Some(err);
            break;
        }
    }
    assert!(
        matches!(send_err, Some(ClientError::NotTakingInput(_))),
        "expected NotTakingInput, got {send_err:?}"
    );
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "refusal must not wait for client timeout: {:?}",
        start.elapsed()
    );

    let press_start = Instant::now();
    let pressed = client.press(&id, b"x");
    assert!(
        matches!(pressed, Err(ClientError::NotTakingInput(_))),
        "press must refuse when full: {pressed:?}"
    );
    assert!(press_start.elapsed() < Duration::from_secs(2));
    assert!(client.info(&id).is_ok());
    assert!(client.screen(&id).is_ok());

    client.end(&id).unwrap();
    let _ = host.join().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn concurrent_messages_and_a_press_never_mix() {
    use crate::session::client::Client;
    use std::sync::{Arc, Barrier};
    use std::time::{Duration, Instant};

    let out_dir = prw_types::fresh_dir("prw-order");
    let heard = out_dir.join("heard");
    let first = "A".repeat(200);
    let second = "B".repeat(200);
    let total = first.len() + 1 + second.len() + 1 + 1;
    let script = format!(
        "stty raw -echo; echo ready; head -c {total} > '{}'; sleep 60",
        heard.display()
    );
    let (root, state, id, _program, host) = start_host("order-mix", script);

    let barrier = Arc::new(Barrier::new(3));
    let (s1, id1, b1, t1) = (
        state.clone(),
        id.clone(),
        Arc::clone(&barrier),
        first.clone(),
    );
    let h1 = std::thread::spawn(move || {
        b1.wait();
        Client::new(&s1).send(&id1, &t1)
    });
    let (s2, id2, b2, t2) = (
        state.clone(),
        id.clone(),
        Arc::clone(&barrier),
        second.clone(),
    );
    let h2 = std::thread::spawn(move || {
        b2.wait();
        Client::new(&s2).send(&id2, &t2)
    });
    let (s3, id3, b3) = (state.clone(), id.clone(), Arc::clone(&barrier));
    let h3 = std::thread::spawn(move || {
        b3.wait();
        Client::new(&s3).press(&id3, b"P")
    });

    assert!(h1.join().unwrap().is_ok());
    assert!(h2.join().unwrap().is_ok());
    assert!(h3.join().unwrap().is_ok());

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline
        && std::fs::metadata(&heard).map_or(0, |f| f.len()) < total as u64
    {
        std::thread::sleep(Duration::from_millis(25));
    }
    let got = std::fs::read(&heard).unwrap_or_default();
    Client::new(&state).end(&id).unwrap();
    let _ = host.join().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&out_dir);

    let p1 = format!("{first}\r");
    let p2 = format!("{second}\r");
    let p3 = "P";
    let valid = [
        format!("{p1}{p2}{p3}"),
        format!("{p1}{p3}{p2}"),
        format!("{p2}{p1}{p3}"),
        format!("{p2}{p3}{p1}"),
        format!("{p3}{p1}{p2}"),
        format!("{p3}{p2}{p1}"),
    ];
    let got_str = String::from_utf8_lossy(&got);
    assert!(
        valid.iter().any(|expected| expected.as_bytes() == got),
        "messages or press interleaved: got {} bytes: {:?}",
        got.len(),
        got_str
    );
}

#[test]
fn host_stays_reachable_after_an_accept_error() {
    use crate::session::client::Client;

    struct FailOnce {
        failed: bool,
        inner: Listener,
    }

    impl Accept for FailOnce {
        async fn accept(&mut self) -> std::io::Result<Box<dyn Duplex>> {
            if !self.failed {
                self.failed = true;
                return Err(std::io::Error::other("too many open files"));
            }
            self.inner.accept().await
        }
    }

    let root = prw_types::fresh_dir("prw-acc");
    let state = StateDir::new(root.clone());
    let id: SessionId = "accept-err".parse().unwrap();
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: START_SIZE.1,
            cols: START_SIZE.0,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let (keys, _typed) = std::sync::mpsc::sync_channel::<Input>(KEYS_CAPACITY);
    let terminal: Shared = Arc::new(Mutex::new(Terminal {
        keys,
        master: Some(pair.master),
        program: None,
        screen: TermScreen::new(START_SIZE.0, START_SIZE.1),
        watchers: Vec::new(),
        count: 0,
    }));
    let meta = Meta {
        id: id.clone(),
        job: "fix".into(),
        ticket: String::new(),
        pr: String::new(),
        since: "2026-12-18T00:00:00Z".into(),
        command: vec!["sh".into()],
    };
    let (ended, mut ends) = channel::<()>(1);
    let (bound_tx, bound_rx) = std::sync::mpsc::sync_channel(1);
    let state_bg = state.clone();
    let server = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let listener = Listener::bind(&state_bg, "accept-err").unwrap();
            let _ = bound_tx.send(());
            let mut flaky = FailOnce {
                failed: false,
                inner: listener,
            };
            accept_all(&mut flaky, &mut ends, &terminal, &meta).await;
            flaky.inner.close();
        });
    });
    bound_rx.recv().unwrap();

    let answer = Client::new(&state).info(&id);
    let _ = ended.blocking_send(());
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(&root);

    let info = answer.expect("host must stay reachable after an accept error");
    assert_eq!(info["id"], "accept-err");
}

mod plain_text {
    use super::*;

    fn fake_terminal(bracketed_paste: bool) -> (Shared, std::sync::mpsc::Receiver<Input>) {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: START_SIZE.1,
                cols: START_SIZE.0,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let (keys, typed) = std::sync::mpsc::sync_channel::<Input>(KEYS_CAPACITY);
        let mut screen = TermScreen::new(START_SIZE.0, START_SIZE.1);
        if bracketed_paste {
            screen.process(b"\x1b[?2004h");
        }
        let terminal: Shared = Arc::new(Mutex::new(Terminal {
            keys,
            master: Some(pair.master),
            program: None,
            screen,
            watchers: Vec::new(),
            count: 0,
        }));
        (terminal, typed)
    }

    fn sent_message(bracketed_paste: bool, text: &[u8]) -> Vec<u8> {
        let (terminal, typed) = fake_terminal(bracketed_paste);
        assert!(message(&terminal, text));
        match typed.try_recv().unwrap() {
            Input::Message(bytes) => bytes,
            Input::Keys(_) => panic!("expected Input::Message"),
        }
    }

    #[test]
    fn control_characters_are_dropped_with_and_without_bracketed_paste() {
        let dirty = "hi\x1b[201~a\rb\x03c\x7fd\u{0085}e";
        let expected = b"hi[201~abcde";

        let raw = sent_message(false, dirty.as_bytes());
        assert_eq!(raw, expected);

        let pasted = sent_message(true, dirty.as_bytes());
        let expected_pasted = [b"\x1b[200~".as_slice(), expected, b"\x1b[201~"].concat();
        assert_eq!(pasted, expected_pasted);
    }

    #[test]
    fn newlines_tabs_and_unicode_stay_byte_equal() {
        let text = "line1\n\tline2 é ß 🚀 中";
        let raw = sent_message(false, text.as_bytes());
        assert_eq!(raw, text.as_bytes());
    }

    #[test]
    fn invalid_utf8_does_not_panic_and_holds_no_control_char() {
        let raw = sent_message(false, b"a\xff\x1bb\x80c");
        let text = std::str::from_utf8(&raw).expect("cleaned message must be valid utf-8");
        assert!(text
            .chars()
            .all(|c| matches!(c, '\n' | '\t') || !c.is_control()));
        assert!(text.contains('\u{FFFD}'));
        assert!(text.starts_with('a'));
        assert!(text.ends_with('c'));
    }
}

mod waiter {
    use super::*;
    use portable_pty::ChildKiller;
    use std::sync::Weak;

    #[derive(Clone, Debug)]
    struct Ended;

    impl ChildKiller for Ended {
        fn kill(&mut self) -> std::io::Result<()> {
            Ok(())
        }

        fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
            Box::new(self.clone())
        }
    }

    impl portable_pty::Child for Ended {
        fn try_wait(&mut self) -> std::io::Result<Option<portable_pty::ExitStatus>> {
            Ok(Some(portable_pty::ExitStatus::with_exit_code(0)))
        }

        fn wait(&mut self) -> std::io::Result<portable_pty::ExitStatus> {
            Ok(portable_pty::ExitStatus::with_exit_code(0))
        }

        fn process_id(&self) -> Option<u32> {
            None
        }

        #[cfg(windows)]
        fn as_raw_handle(&self) -> Option<std::os::windows::io::RawHandle> {
            None
        }
    }

    struct SlowToClose {
        terminal: Weak<Mutex<Terminal>>,
        closed: std::sync::mpsc::SyncSender<bool>,
    }

    impl MasterPty for SlowToClose {
        fn resize(&self, _size: PtySize) -> Result<(), anyhow::Error> {
            Ok(())
        }

        fn get_size(&self) -> Result<PtySize, anyhow::Error> {
            Ok(PtySize::default())
        }

        fn try_clone_reader(&self) -> Result<Box<dyn Read + Send>, anyhow::Error> {
            Ok(Box::new(std::io::empty()))
        }

        fn take_writer(&self) -> Result<Box<dyn Write + Send>, anyhow::Error> {
            Ok(Box::new(std::io::sink()))
        }

        #[cfg(unix)]
        fn process_group_leader(&self) -> Option<libc::pid_t> {
            None
        }

        #[cfg(unix)]
        fn as_raw_fd(&self) -> Option<std::os::unix::io::RawFd> {
            None
        }

        #[cfg(unix)]
        fn tty_name(&self) -> Option<std::path::PathBuf> {
            None
        }
    }

    impl Drop for SlowToClose {
        fn drop(&mut self) {
            let lock_free = self
                .terminal
                .upgrade()
                .is_some_and(|terminal| terminal.try_lock().is_ok());
            std::thread::sleep(Duration::from_millis(200));
            let _ = self.closed.send(lock_free);
        }
    }

    struct LateLastLine {
        given: bool,
    }

    impl Read for LateLastLine {
        fn read(&mut self, chunk: &mut [u8]) -> std::io::Result<usize> {
            if self.given {
                loop {
                    std::thread::park();
                }
            }
            std::thread::sleep(Duration::from_millis(300));
            self.given = true;
            let line = b"the-last-line\r\n";
            chunk[..line.len()].copy_from_slice(line);
            Ok(line.len())
        }
    }

    fn idle_terminal() -> (Shared, std::sync::mpsc::SyncSender<Input>) {
        let (keys, _typed) = std::sync::mpsc::sync_channel::<Input>(KEYS_CAPACITY);
        let terminal: Shared = Arc::new(Mutex::new(Terminal {
            keys: keys.clone(),
            master: None,
            program: None,
            screen: TermScreen::new(START_SIZE.0, START_SIZE.1),
            watchers: Vec::new(),
            count: 0,
        }));
        (terminal, keys)
    }

    #[test]
    fn output_still_coming_when_the_program_ends_is_read_before_the_session_ends() {
        let (terminal, keys) = idle_terminal();
        let (ended, mut ends) = channel::<()>(1);
        Host::spawn_reader(
            Box::new(LateLastLine { given: false }),
            Arc::clone(&terminal),
            keys,
            ended.clone(),
        );
        let _status = Host::spawn_waiter(Box::new(Ended), Arc::clone(&terminal), ended);

        ends.blocking_recv();

        let kept = screen(&terminal, Some("")).to_string();
        assert!(kept.contains("the-last-line"), "kept={kept}");
    }

    #[test]
    fn a_program_that_ended_is_forgotten_before_its_status_is_given() {
        let (terminal, _keys) = idle_terminal();
        lock(&terminal).program = Some(Program::of(&Ended));
        let (ended, _ends) = channel::<()>(1);

        Host::spawn_waiter(Box::new(Ended), Arc::clone(&terminal), ended)
            .blocking_recv()
            .unwrap();

        assert!(
            lock(&terminal).program.is_none(),
            "a later End would signal a pid that may be another program's"
        );
    }

    #[test]
    fn the_terminal_closes_outside_its_lock_before_the_programs_status_is_given() {
        let (terminal, _keys) = idle_terminal();
        let (closed_tx, closed) = std::sync::mpsc::sync_channel(1);
        lock(&terminal).master = Some(Box::new(SlowToClose {
            terminal: Arc::downgrade(&terminal),
            closed: closed_tx,
        }));
        let (ended, _ends) = channel::<()>(1);

        let status = Host::spawn_waiter(Box::new(Ended), Arc::clone(&terminal), ended)
            .blocking_recv()
            .unwrap();

        assert_eq!(status.map(|status| status.exit_code()), Some(0));
        assert_eq!(
            closed.try_recv(),
            Ok(true),
            "the terminal must be closed, with its lock free, before the status is given"
        );
    }
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    prw_types::fresh_dir(&format!("prw-host-{name}"))
}

#[test]
fn a_short_program_keeps_its_screen_exit_and_cleans_up() {
    use crate::session::hoststart::HostStart;
    use prw_core::session::last::LastScreens;

    let s = testkit::Sandbox::without_db("");
    let agy = s.fake("fake-agy");
    let answer_file = s.root().join("short-answer.txt");
    std::fs::write(&answer_file, "short-program-ok\r\n").unwrap();
    std::env::set_var("FAKE_AGY_ANSWER", &answer_file);
    let state = StateDir::new(s.state());
    let id: SessionId = "short-ok".parse().unwrap();
    let state_bg = state.clone();
    let agy_cmd = agy.to_string_lossy().into_owned();
    let host = std::thread::spawn(move || {
        let command = vec![agy_cmd, "-p".to_string()];
        Host::new(&state_bg).run(&HostStart {
            id: Some("short-ok"),
            job: "dev",
            ticket: "",
            pr: "",
            command: &command,
        })
    });
    let code = host.join().unwrap();
    assert_eq!(code, ExitCode::SUCCESS);
    let last = LastScreens::new(&state)
        .of(&id)
        .expect("last screen should be kept");
    let lines = last["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(lines.contains("short-program-ok"), "lines={lines}");
    assert_eq!(
        last["how"],
        portable_pty::ExitStatus::with_exit_code(0).to_string(),
        "how={}",
        last["how"]
    );
    assert!(!Host::new(&state).meta_path("short-ok").exists());
    assert_eq!(Endpoint::new(&state).ids(), Vec::<String>::new());
}

#[cfg(unix)]
struct LeftBehind {
    gone_after: Option<Duration>,
    code: Option<ExitCode>,
    last: Option<serde_json::Value>,
}

#[cfg(unix)]
impl LeftBehind {
    fn lines(&self) -> String {
        self.last.as_ref().expect("last screen should be kept")["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn how(&self) -> &serde_json::Value {
        &self.last.as_ref().expect("last screen should be kept")["how"]
    }
}

#[cfg(unix)]
fn until_gone(client: &crate::session::client::Client, id: &SessionId) -> Option<Duration> {
    let asked = std::time::Instant::now();
    while asked.elapsed() < Duration::from_secs(10) {
        if client.info(id).is_err() {
            return Some(asked.elapsed());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

#[cfg(unix)]
fn what_is_left(
    state: &StateDir,
    id: &SessionId,
    program: i32,
    host: std::thread::JoinHandle<ExitCode>,
    gone_after: Option<Duration>,
) -> LeftBehind {
    use prw_core::session::last::LastScreens;

    if gone_after.is_none() {
        unsafe {
            libc::kill(-program, libc::SIGKILL);
        }
    }
    let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = done_tx.send(host.join().ok());
    });
    let code = done_rx.recv_timeout(Duration::from_secs(10)).ok().flatten();
    LeftBehind {
        gone_after,
        code,
        last: LastScreens::new(state).of(id),
    }
}

#[cfg(unix)]
fn a_program_that_leaves(name: &str, leftover: &str, last_words: &str) -> LeftBehind {
    use crate::session::client::Client;

    let pid_file = std::env::temp_dir().join(format!("prw-{name}-{}.pid", std::process::id()));
    let _ = std::fs::remove_file(&pid_file);
    let pid = pid_file.display();
    let sleeper = format!("sh -c 'echo $$ > {pid}; exec sleep 30'");
    let leftover = leftover.replace("SLEEPER", &sleeper);
    let script = format!(
        "echo ready; read go; {leftover} & while [ ! -s '{pid}' ]; do sleep 0.05; done; {last_words}; exit 0"
    );
    let (root, state, id, program, host) = start_host(name, script);
    let client = Client::new(&state);
    client.send(&id, "go").unwrap();
    let gone_after = until_gone(&client, &id);

    let left = std::fs::read_to_string(&pid_file)
        .ok()
        .and_then(|pid| pid.trim().parse::<i32>().ok());
    if let Some(pid) = left {
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }
    let _ = std::fs::remove_file(&pid_file);
    let left = what_is_left(&state, &id, program, host, gone_after);
    let _ = std::fs::remove_dir_all(&root);
    left
}

#[cfg(unix)]
fn ends_with_its_program(left: &LeftBehind) {
    let gone_after = left
        .gone_after
        .expect("the host still answers 10 s after its program ended");
    assert!(
        gone_after < Duration::from_secs(3),
        "the host ended {gone_after:?} after its program"
    );
    assert_eq!(left.code, Some(ExitCode::SUCCESS));
    assert_eq!(
        left.how(),
        &portable_pty::ExitStatus::with_exit_code(0).to_string()
    );
}

#[cfg(unix)]
#[test]
fn a_session_ends_with_its_program_when_a_process_it_started_ignores_the_hang_up() {
    let left = a_program_that_leaves("left-hup", "(trap \"\" HUP; SLEEPER)", "true");
    eprintln!("program end to host end: {:?}", left.gone_after);
    ends_with_its_program(&left);
}

#[cfg(unix)]
#[test]
fn a_session_ends_with_its_program_when_a_process_it_started_left_its_group() {
    if which::which("setsid").is_err() {
        eprintln!("skipped: setsid is not installed here");
        return;
    }
    let left = a_program_that_leaves("left-group", "setsid SLEEPER", "true");
    eprintln!("program end to host end: {:?}", left.gone_after);
    ends_with_its_program(&left);
}

#[cfg(unix)]
#[test]
fn a_session_that_ends_early_keeps_its_last_line() {
    if which::which("setsid").is_err() {
        eprintln!("skipped: setsid is not installed here");
        return;
    }
    let left = a_program_that_leaves(
        "left-last",
        "setsid SLEEPER",
        "seq 1 3000; printf 'the-last-line\\n'",
    );
    let lines = left.lines();
    assert!(lines.contains("the-last-line"), "lines={lines}");
}

#[cfg(unix)]
const ENDS_WITHIN: Duration = Duration::from_secs(3);

#[cfg(unix)]
fn ended_by_request(name: &str, script: &str, asks: usize) -> LeftBehind {
    use crate::session::client::Client;

    let (root, state, id, program, host) = start_host(name, script.to_string());
    let client = Client::new(&state);
    client.end(&id).unwrap();
    for _ in 1..asks {
        std::thread::sleep(Duration::from_millis(300));
        client.end(&id).unwrap();
    }
    let gone_after = until_gone(&client, &id);
    eprintln!("last End to host gone: {gone_after:?}");
    let left = what_is_left(&state, &id, program, host, gone_after);
    let _ = std::fs::remove_dir_all(&root);
    left
}

#[cfg(unix)]
fn is_gone_in_time(left: &LeftBehind) {
    assert!(
        left.gone_after.is_some_and(|after| after < ENDS_WITHIN),
        "the host ended {:?} after it was asked to",
        left.gone_after
    );
}

#[cfg(unix)]
#[test]
fn end_makes_a_program_that_ignores_the_signals_go() {
    let left = ended_by_request(
        "end-deaf",
        "trap '' TERM HUP; echo ready; while :; do sleep 0.1; done",
        1,
    );

    is_gone_in_time(&left);
    assert!(left.lines().contains("ready"), "lines={}", left.lines());
}

#[cfg(unix)]
#[test]
fn a_program_that_stops_by_itself_in_time_is_not_killed() {
    let left = ended_by_request(
        "end-tidy",
        "trap 'sleep 0.3; echo the-last-line; exit 7' TERM; trap '' HUP; echo ready; while :; do sleep 0.05; done",
        1,
    );

    is_gone_in_time(&left);
    assert_eq!(left.code, Some(ExitCode::from(7)));
    assert_eq!(
        left.how(),
        &portable_pty::ExitStatus::with_exit_code(7).to_string()
    );
    assert!(
        left.lines().contains("the-last-line"),
        "lines={}",
        left.lines()
    );
}

#[cfg(unix)]
#[test]
fn end_makes_a_child_that_ignores_the_signals_go_with_its_program() {
    let pid_file = std::env::temp_dir().join(format!("prw-deaf-child-{}.pid", std::process::id()));
    let left = ended_by_request(
        "end-deaf-child",
        &format!(
            "trap '' TERM HUP; sleep 30 & echo $! > '{}'; echo ready; while :; do sleep 0.1; done",
            pid_file.display()
        ),
        1,
    );
    let child: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _ = std::fs::remove_file(&pid_file);

    is_gone_in_time(&left);
    assert!(goes(child), "the child must go with its program");
}

#[cfg(unix)]
#[test]
fn a_second_end_while_the_program_stops_asks_it_nothing_more() {
    let left = ended_by_request(
        "end-twice",
        "trap 'echo asked' TERM; trap '' HUP; echo ready; while :; do sleep 0.05; done",
        2,
    );

    is_gone_in_time(&left);
    let lines = left.lines();
    assert_eq!(lines.matches("asked").count(), 1, "lines={lines}");
}

#[ignore = "helper subprocess"]
#[test]
fn host_grandchild_sleeps() {
    let Some(pid_file) = std::env::var_os("PRW_TEST_GRANDCHILD_PID") else {
        return;
    };
    std::fs::write(pid_file, std::process::id().to_string()).unwrap();
    std::thread::sleep(Duration::from_secs(30));
}

#[ignore = "helper subprocess"]
#[test]
fn host_spawns_sleeping_child() {
    use std::io::Write;
    if std::env::var_os("PRW_TEST_GRANDCHILD_PID").is_none() {
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let mut child = std::process::Command::new(exe)
        .args([
            "--exact",
            "session::host::tests::host_grandchild_sleeps",
            "--ignored",
        ])
        .spawn()
        .unwrap();
    println!("ready");
    let _ = std::io::stdout().flush();
    std::thread::sleep(Duration::from_secs(30));
    let _ = child.kill();
    let _ = child.wait();
}

fn goes(pid: u32) -> bool {
    use prw_types::computer::Computer;
    use std::time::Instant;

    let dead_by = Instant::now() + Duration::from_secs(5);
    while Computer::alive(pid) && Instant::now() < dead_by {
        std::thread::sleep(Duration::from_millis(25));
    }
    let gone = !Computer::alive(pid);
    if !gone {
        crate::pid::kill_pid(pid);
    }
    gone
}

#[test]
fn end_stops_a_program_and_its_child_process() {
    use crate::session::client::Client;
    use crate::session::hoststart::HostStart;
    use std::time::Instant;

    let root = temp_dir("end-tree");
    let state = StateDir::new(root.clone());
    let pid_file = root.join("grandchild.pid");
    let id: SessionId = "end-tree".parse().unwrap();
    let exe = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let state_bg = state.clone();
    std::env::set_var("PRW_TEST_GRANDCHILD_PID", &pid_file);
    let host = std::thread::spawn(move || {
        let command = vec![
            exe,
            "--exact".to_string(),
            "session::host::tests::host_spawns_sleeping_child".to_string(),
            "--ignored".to_string(),
            "--nocapture".to_string(),
        ];
        Host::new(&state_bg).run(&HostStart {
            id: Some("end-tree"),
            job: "fix",
            ticket: "",
            pr: "",
            command: &command,
        })
    });

    let client = Client::new(&state);
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline
        && (std::fs::read_to_string(&pid_file).map_or(true, |s| s.trim().is_empty())
            || !client
                .screen(&id)
                .is_ok_and(|screen| screen.to_string().contains("ready")))
    {
        std::thread::sleep(Duration::from_millis(25));
    }
    let grandchild_pid: u32 = std::fs::read_to_string(&pid_file)
        .expect("grandchild pid should be written")
        .trim()
        .parse()
        .unwrap();
    assert!(
        prw_types::computer::Computer::alive(grandchild_pid),
        "grandchild must be alive before end"
    );

    client.end(&id).unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = done_tx.send(host.join().is_ok());
    });
    assert_eq!(done_rx.recv_timeout(Duration::from_secs(10)), Ok(true));

    let gone = goes(grandchild_pid);
    let _ = std::fs::remove_dir_all(&root);
    assert!(gone, "grandchild process should be stopped on end");
}

#[ignore = "helper subprocess"]
#[test]
fn host_runs_from_custom_path() {
    use crate::session::hoststart::HostStart;

    let Some(state_dir) = std::env::var_os("PRW_TEST_STATE_DIR") else {
        return;
    };
    let state = StateDir::new(std::path::PathBuf::from(state_dir));
    let command = vec!["prw-path-probe".to_string(), "-p".to_string()];
    let code = Host::new(&state).run(&HostStart {
        id: Some("path-probe"),
        job: "dev",
        ticket: "",
        pr: "",
        command: &command,
    });
    assert_eq!(code, ExitCode::SUCCESS);
}

#[test]
fn a_child_sees_the_hosts_path_before_the_registry() {
    use prw_core::session::last::LastScreens;

    let s = testkit::Sandbox::without_db("");
    let agy = s.fake("fake-agy");
    let custom_bin = s.root().join("custom-path-bin");
    std::fs::create_dir_all(&custom_bin).unwrap();
    let probe_bin = custom_bin.join(format!("prw-path-probe{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(&agy, &probe_bin).unwrap();
    let args_file = s.root().join("path-probe-args.jsonl");
    let answer_file = s.root().join("path-probe-answer.txt");
    std::fs::write(&answer_file, "path-probe-ok\r\n").unwrap();

    let joined_path = std::env::join_paths(std::iter::once(custom_bin.clone()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let state = StateDir::new(s.state());
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "session::host::tests::host_runs_from_custom_path",
            "--ignored",
        ])
        .env("PATH", joined_path)
        .env("PRW_TEST_STATE_DIR", s.state())
        .env("FAKE_TTY_ARGS", &args_file)
        .env("FAKE_AGY_ANSWER", &answer_file)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let id: SessionId = "path-probe".parse().unwrap();
    let last = LastScreens::new(&state).of(&id).expect("last screen kept");
    assert!(last.to_string().contains("path-probe-ok"), "{last}");
    let logged = std::fs::read_to_string(&args_file).expect("FAKE_TTY_ARGS written");
    let entry: serde_json::Value = serde_json::from_str(logged.lines().next().unwrap()).unwrap();
    let child_path = entry["env"]["PATH"].as_str().unwrap_or_default();
    let first_entry = std::env::split_paths(child_path).next();
    assert_eq!(
        first_entry.as_deref(),
        Some(custom_bin.as_path()),
        "child PATH={child_path}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn enabling_the_child_subreaper_marks_this_process_without_unsafe() {
    Host::enable_child_subreaper();

    let marked = rustix::process::child_subreaper().unwrap();
    assert!(marked.is_some(), "{marked:?}");
}
