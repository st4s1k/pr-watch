#![allow(clippy::disallowed_methods)]
use super::*;
use crate::session::frame::{Frame, Kind, PROTOCOL};
use std::os::unix::net::UnixListener;
use std::sync::mpsc;
use std::time::Duration;

fn folder(tag: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-sh-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sessions")).expect("the sessions folder");
    StateDir::new(dir)
}

fn host(dir: &StateDir, id: &str, answers: usize) -> mpsc::Receiver<(Kind, Vec<u8>)> {
    let socket = UnixListener::bind(dir.join("sessions").join(format!("{id}.sock")))
        .expect("the host listens");
    let (heard, asks) = mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..answers {
            let Ok((mut conn, _)) = socket.accept() else {
                return;
            };
            let _ = Frame::read(&mut conn);
            let _ = Frame::new(Kind::Hello, PROTOCOL.to_be_bytes()).write(&mut conn);
            let Ok(Some(asked)) = Frame::read(&mut conn) else {
                return;
            };
            let _ = heard.send((asked.kind, asked.body));
            let _ = Frame::new(Kind::Reply, br#"{"id":"s1","attached":false}"#.to_vec())
                .write(&mut conn);
        }
    });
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
