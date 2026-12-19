#![allow(clippy::disallowed_methods)]
use super::*;
use std::os::unix::net::UnixListener;
use std::sync::mpsc;

fn older_host(dir: &StateDir, id: &str) {
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let socket = UnixListener::bind(dir.join("sessions").join(format!("{id}.sock"))).unwrap();
    std::thread::spawn(move || {
        let Ok((mut conn, _)) = socket.accept() else {
            return;
        };
        let _ = Frame::read(&mut conn);
        let _ = Frame::new(Kind::Hello, 1u32.to_be_bytes()).write(&mut conn);
        while let Ok(Some(_)) = Frame::read(&mut conn) {}
    });
}

#[test]
fn a_host_older_than_the_size_request_is_not_asked_and_says_so_at_once() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-cl-{}", std::process::id())));
    older_host(&dir, "old");
    let (said, heard) = mpsc::channel();
    let asking = dir.clone();
    std::thread::spawn(move || {
        let old: prw_types::SessionId = "old".parse().unwrap();
        let _ = said.send(
            Client::new(&asking)
                .resize(&old, 120, 40)
                .map_err(|why| why.to_string()),
        );
    });
    let answer = heard.recv_timeout(Duration::from_secs(5));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        answer.expect("an older host never answers a size, so the client must not wait for one"),
        Err("session old runs an older host that takes no size".to_string())
    );
}

#[test]
fn a_silent_host_is_given_up_on_and_stays_listed() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-cs-{}", std::process::id())));
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let marker = dir.join("sessions").join("mute.sock");
    let _silent = UnixListener::bind(&marker).unwrap();
    let (said, heard) = mpsc::channel();
    let asking = dir.clone();
    std::thread::spawn(move || {
        let mute: prw_types::SessionId = "mute".parse().unwrap();
        let client = Client::within(&asking, Duration::from_millis(200));
        let sent = client.send(&mute, "words").map_err(|why| why.to_string());
        let _ = said.send((sent, client.list().len()));
    });
    let answer = heard.recv_timeout(Duration::from_secs(60));
    let listed = marker.exists();
    let _ = std::fs::remove_dir_all(&dir);
    let (sent, live) = answer.expect("a silent host must not hold the client");
    assert_eq!(sent, Err("session mute: no answer in 200ms".to_string()));
    assert_eq!(live, 0);
    assert!(listed, "a host that is only slow is not forgotten");
}

#[test]
fn a_host_that_hangs_up_keeps_its_socket_and_is_unlisted() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-ch-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let marker = dir.join("sessions").join("hangup.sock");
    let listener = UnixListener::bind(&marker).unwrap();
    let server = std::thread::spawn(move || {
        if let Ok((conn, _)) = listener.accept() {
            drop(conn);
        }
    });

    let live = Client::new(&dir).list();
    let _ = server.join();
    let kept = marker.exists();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(live, Vec::<Value>::new());
    assert!(kept, "Client::list must not delete a live host's socket");
}

#[test]
fn a_dead_host_keeps_its_socket_and_a_new_bind_replaces_it() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-cd-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let marker = dir.join("sessions").join("dead.sock");
    let listener = UnixListener::bind(&marker).unwrap();
    drop(listener);

    let live = Client::new(&dir).list();
    let kept = marker.exists();
    let rebound = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async { super::super::endpoint::Listener::bind(&dir, "dead") });
    let ok = rebound.is_ok();
    if let Ok(listener) = rebound {
        listener.close();
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(live, Vec::<Value>::new());
    assert!(kept, "Client::list must not delete a dead socket file");
    assert!(ok, "Listener::bind must replace a dead socket file");
}

fn reply_host(dir: &StateDir, id: &str, replies: Vec<String>) -> std::thread::JoinHandle<()> {
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let socket = UnixListener::bind(dir.join("sessions").join(format!("{id}.sock"))).unwrap();
    std::thread::spawn(move || {
        for body in replies {
            let Ok((mut conn, _)) = socket.accept() else {
                return;
            };
            let _ = Frame::read(&mut conn);
            let _ = Frame::hello().write(&mut conn);
            let _ = Frame::read(&mut conn);
            let _ = Frame::new(Kind::Reply, body).write(&mut conn);
        }
    })
}

#[test]
fn refusal_reply_errors_and_old_host_reply_succeeds() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-cr-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir);
    let server = reply_host(
        &dir,
        "ref",
        vec![
            r#"{"sent":false,"refused":"the session does not take input now"}"#.into(),
            r#"{"pressed":false,"refused":"the session does not take input now"}"#.into(),
            r#"{"sent":true}"#.into(),
            r#"{"pressed":true}"#.into(),
        ],
    );
    let id: prw_types::SessionId = "ref".parse().unwrap();
    let client = Client::new(&dir);
    let send_refused = client.send(&id, "hi");
    let press_refused = client.press(&id, b"x");
    let send_old = client.send(&id, "hi");
    let press_old = client.press(&id, b"x");
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(matches!(
        send_refused,
        Err(ClientError::NotTakingInput(ref s)) if s == "ref"
    ));
    assert!(matches!(
        press_refused,
        Err(ClientError::NotTakingInput(ref s)) if s == "ref"
    ));
    assert!(send_old.is_ok(), "{send_old:?}");
    assert!(press_old.is_ok(), "{press_old:?}");
}

fn fresh(tag: &str) -> StateDir {
    let dir =
        StateDir::new(std::env::temp_dir().join(format!("prw-c{tag}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn answers(count: usize) -> Vec<String> {
    (0..count).map(|n| format!(r#"{{"n":{n}}}"#)).collect()
}

#[test]
fn fifty_asks_build_the_ask_runtime_once() {
    let dir = fresh("once");
    let server = reply_host(&dir, "busy", answers(50));
    let id: prw_types::SessionId = "busy".parse().unwrap();
    let client = Client::new(&dir);
    let before = Client::runtimes_built();
    let answered = (0..50).filter(|_| client.info(&id).is_ok()).count();
    let built = Client::runtimes_built() - before;
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(answered, 50);
    assert!(built <= 1, "50 asks built {built} runtimes");
}

#[test]
fn an_ask_from_inside_a_tokio_runtime_answers() {
    let dir = fresh("inside");
    let server = reply_host(&dir, "nested", answers(2));
    let id: prw_types::SessionId = "nested".parse().unwrap();
    let threaded = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async { Client::new(&dir).info(&id) });
    let single = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async { Client::new(&dir).info(&id) });
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(threaded.ok(), Some(serde_json::json!({"n": 0})));
    assert_eq!(single.ok(), Some(serde_json::json!({"n": 1})));
}

#[test]
fn asks_from_several_threads_at_once_all_answer() {
    let dir = fresh("many");
    let server = reply_host(&dir, "shared", answers(40));
    let answered: usize = std::thread::scope(|scope| {
        let askers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let id: prw_types::SessionId = "shared".parse().unwrap();
                    let client = Client::new(&dir);
                    (0..5).filter(|_| client.info(&id).is_ok()).count()
                })
            })
            .collect();
        askers.into_iter().map(|asker| asker.join().unwrap()).sum()
    });
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(answered, 40);
}

#[test]
fn a_gone_host_is_not_running() {
    let dir = fresh("gone");
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    drop(UnixListener::bind(dir.join("sessions").join("gone.sock")).unwrap());
    let id: prw_types::SessionId = "gone".parse().unwrap();
    let answer = Client::new(&dir).info(&id);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        matches!(answer, Err(ClientError::NotRunning(ref s)) if s == "gone"),
        "{answer:?}"
    );
}

#[test]
fn an_ask_past_its_limit_hangs_up_on_the_host() {
    let dir = fresh("hang");
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    let socket = UnixListener::bind(dir.join("sessions").join("slow.sock")).unwrap();
    let (heard, closed) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((mut conn, _)) = socket.accept() else {
            return;
        };
        let _ = Frame::read(&mut conn);
        let ended = matches!(Frame::read(&mut conn), Ok(None) | Err(_));
        let _ = heard.send(ended);
    });
    let id: prw_types::SessionId = "slow".parse().unwrap();
    let answer = Client::within(&dir, Duration::from_millis(200))
        .info(&id)
        .map_err(|why| why.to_string());
    let hung_up = closed.recv_timeout(Duration::from_secs(5));
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(answer, Err("session slow: no answer in 200ms".to_string()));
    assert_eq!(
        hung_up,
        Ok(true),
        "the ask must close its connection at the limit"
    );
}
