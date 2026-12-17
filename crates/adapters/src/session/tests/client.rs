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
