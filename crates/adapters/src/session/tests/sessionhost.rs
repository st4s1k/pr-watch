#![allow(clippy::disallowed_methods)]
use super::*;
use crate::session::endpoint::Listener;
use crate::session::frame::{Frame, Kind, PROTOCOL};
use std::sync::mpsc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

fn folder(tag: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-sh-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sessions")).expect("the sessions folder");
    StateDir::new(dir)
}

fn host(dir: &StateDir, id: &str, answers: usize) -> mpsc::Receiver<(Kind, Vec<u8>)> {
    let dir = dir.clone();
    let id = id.to_string();
    let (bound_tx, bound_rx) = mpsc::sync_channel(1);
    let (heard, asks) = mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let mut listener = Listener::bind(&dir, &id).expect("the host listens");
            let _ = bound_tx.send(());
            for _ in 0..answers {
                let Ok(mut conn) = listener.accept().await else {
                    return;
                };
                let _ = Frame::read_async(&mut conn).await;
                let _ = conn
                    .write_all(&Frame::new(Kind::Hello, PROTOCOL.to_be_bytes()).bytes())
                    .await;
                let Ok(Some(asked)) = Frame::read_async(&mut conn).await else {
                    return;
                };
                let _ = heard.send((asked.kind, asked.body));
                let _ = conn
                    .write_all(
                        &Frame::new(Kind::Reply, br#"{"id":"s1","attached":false}"#.to_vec())
                            .bytes(),
                    )
                    .await;
            }
        });
    });
    bound_rx.recv().unwrap();
    asks
}

#[test]
fn a_text_and_keys_reach_the_host_by_the_sessions_id() {
    let dir = folder("send");
    let asks = host(&dir, "s1", 2);
    let sessions = SessionHost::new(&dir);

    let s1: prw_types::SessionId = "s1".parse().unwrap();
    sessions.send(&s1, "go on").expect("sent");
    sessions.press(&s1, b"\r").expect("pressed");

    let wait = Duration::from_secs(5);
    assert_eq!(
        asks.recv_timeout(wait).expect("the send"),
        (Kind::Send, b"go on".to_vec())
    );
    assert_eq!(
        asks.recv_timeout(wait).expect("the press"),
        (Kind::Press, b"\r".to_vec())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_info_comes_back_from_the_host_and_a_session_with_no_host_is_not_running() {
    let dir = folder("info");
    let _asks = host(&dir, "s1", 1);
    let sessions = SessionHost::new(&dir);

    let s1: prw_types::SessionId = "s1".parse().unwrap();
    let gone: prw_types::SessionId = "gone".parse().unwrap();
    assert_eq!(sessions.info(&s1).expect("the info")["id"], "s1");
    assert!(matches!(
        sessions.info(&gone),
        Err(ClientError::NotRunning(id)) if id == "gone"
    ));
    let _ = std::fs::remove_dir_all(&dir);
}
