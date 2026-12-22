#![allow(clippy::disallowed_methods)]
use super::*;
use crate::session::endpoint::{Endpoint, Listener};
use crate::session::served::{served, state};
use std::sync::mpsc;
use tokio::io::AsyncWriteExt;

fn older_host(dir: &StateDir, id: &str) {
    served(dir, id, |mut listener| async move {
        let Ok(mut conn) = listener.accept().await else {
            return;
        };
        let _ = Frame::read_async(&mut conn).await;
        let _ = conn
            .write_all(&Frame::new(Kind::Hello, 1u32.to_be_bytes()).bytes())
            .await;
        while let Ok(Some(_)) = Frame::read_async(&mut conn).await {}
    });
}

#[test]
fn a_host_older_than_the_size_request_is_not_asked_and_says_so_at_once() {
    let dir = state("old");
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
    let dir = state("mute");
    let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
    let server = served(&dir, "mute", |mut listener| async move {
        let mut held = Vec::new();
        loop {
            tokio::select! {
                _ = &mut stop_rx => break,
                accepted = listener.accept() => {
                    if let Ok(conn) = accepted {
                        held.push(conn);
                    }
                }
            }
        }
    });

    let (said, heard) = mpsc::channel();
    let asking = dir.clone();
    std::thread::spawn(move || {
        let mute: prw_types::SessionId = "mute".parse().unwrap();
        let client = Client::within(&asking, Duration::from_millis(200));
        let sent = client.send(&mute, "words").map_err(|why| why.to_string());
        let _ = said.send((sent, client.list().len()));
    });
    let answer = heard.recv_timeout(Duration::from_secs(60));
    let _ = stop_tx.send(());
    let _ = server.join();
    let listed = Endpoint::new(&dir).ids().contains(&"mute".to_string());
    let _ = std::fs::remove_dir_all(&dir);
    let (sent, live) = answer.expect("a silent host must not hold the client");
    assert_eq!(sent, Err("session mute: no answer in 200ms".to_string()));
    assert_eq!(live, 0);
    assert!(listed, "a host that is only slow is not forgotten");
}

#[test]
fn a_host_that_hangs_up_keeps_its_socket_and_is_unlisted() {
    let dir = state("hangup");
    let server = served(&dir, "hangup", |mut listener| async move {
        if let Ok(conn) = listener.accept().await {
            drop(conn);
        }
    });

    let live = Client::new(&dir).list();
    let _ = server.join();
    let kept = Endpoint::new(&dir).ids().contains(&"hangup".to_string());
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(live, Vec::<Value>::new());
    assert!(kept, "Client::list must not delete a live host's socket");
}

#[test]
fn a_dead_host_keeps_its_socket_and_a_new_bind_replaces_it() {
    let dir = state("dead");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let listener = rt.block_on(async { Listener::bind(&dir, "dead") }).unwrap();
    drop(listener);

    let live = Client::new(&dir).list();
    let kept = Endpoint::new(&dir).ids().contains(&"dead".to_string());
    let rebound = rt.block_on(async { Listener::bind(&dir, "dead") });
    let ok = rebound.is_ok();
    if let Ok(listener) = rebound {
        listener.close();
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(live, Vec::<Value>::new());
    assert!(kept, "Client::list must not delete a dead socket file");
    assert!(ok, "Listener::bind must replace a dead socket file");
}

fn reply_host(
    dir: &StateDir,
    id: &str,
    replies: Vec<String>,
) -> (
    std::thread::JoinHandle<()>,
    tokio::sync::oneshot::Sender<()>,
) {
    let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
    let handle = served(dir, id, |mut listener| async move {
        let mut tasks = Vec::new();
        for body in replies {
            let accepted = tokio::select! {
                _ = &mut stop_rx => break,
                accepted = listener.accept() => accepted,
            };
            let Ok(mut conn) = accepted else {
                break;
            };
            tasks.push(tokio::spawn(async move {
                let _ = Frame::read_async(&mut conn).await;
                let _ = conn.write_all(&Frame::hello().bytes()).await;
                let _ = Frame::read_async(&mut conn).await;
                let _ = conn.write_all(&Frame::new(Kind::Reply, body).bytes()).await;
            }));
        }
        for task in tasks {
            let _ = task.await;
        }
    });
    (handle, stop_tx)
}

#[test]
fn refusal_reply_errors_and_old_host_reply_succeeds() {
    let dir = state("ref");
    let (server, stop) = reply_host(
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
    let _ = stop.send(());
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

fn answers(count: usize) -> Vec<String> {
    (0..count).map(|n| format!(r#"{{"n":{n}}}"#)).collect()
}

#[test]
fn fifty_asks_build_the_ask_runtime_once() {
    let dir = state("once");
    let (server, stop) = reply_host(&dir, "busy", answers(50));
    let id: prw_types::SessionId = "busy".parse().unwrap();
    let client = Client::new(&dir);
    let before = Client::runtimes_built();
    let answered = (0..50).filter(|_| client.info(&id).is_ok()).count();
    let built = Client::runtimes_built() - before;
    let _ = stop.send(());
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(answered, 50);
    assert!(built <= 1, "50 asks built {built} runtimes");
}

#[test]
fn an_ask_from_inside_a_tokio_runtime_answers() {
    let dir = state("inside");
    let (server, stop) = reply_host(&dir, "nested", answers(2));
    let id: prw_types::SessionId = "nested".parse().unwrap();
    let threaded = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async { Client::new(&dir).info(&id) });
    let single = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async { Client::new(&dir).info(&id) });
    let _ = stop.send(());
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(threaded.ok(), Some(serde_json::json!({"n": 0})));
    assert_eq!(single.ok(), Some(serde_json::json!({"n": 1})));
}

#[test]
fn asks_from_several_threads_at_once_all_answer() {
    let dir = state("many");
    let (server, stop) = reply_host(&dir, "shared", answers(40));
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
    let _ = stop.send(());
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(answered, 40);
}

#[test]
fn a_gone_host_is_not_running() {
    let dir = state("gone");
    let rt = tokio::runtime::Runtime::new().unwrap();
    drop(rt.block_on(async { Listener::bind(&dir, "gone") }).unwrap());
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
    let dir = state("hang");
    let (heard, closed) = mpsc::channel();
    served(&dir, "slow", |mut listener| async move {
        let Ok(mut conn) = listener.accept().await else {
            return;
        };
        let _ = Frame::read_async(&mut conn).await;
        let ended = matches!(Frame::read_async(&mut conn).await, Ok(None) | Err(_));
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
