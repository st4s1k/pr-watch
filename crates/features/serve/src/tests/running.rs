#![allow(clippy::disallowed_methods)] // a test of a socket measures real time
use super::*;
use std::io::Read;
use std::net::TcpListener;

/// A serve in this test: a socket that takes one request, answers its head and then `after`.
fn serving(after: fn(&mut TcpStream)) -> (Running, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let to = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let read = stream.read(&mut request).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n: open\n\n")
            .unwrap();
        after(&mut stream);
        String::from_utf8_lossy(&request[..read]).into_owned()
    });
    let running = Running {
        port: to.port(),
        to,
        token: "tok".into(),
    };
    (running, handle)
}

#[test]
fn a_held_stream_is_open_until_the_server_ends_it() {
    let (running, handle) = serving(|stream| {
        std::thread::sleep(Duration::from_millis(100));
        let _ = stream.write_all(b": beat\n\n");
    });
    let started = std::time::Instant::now();
    running
        .hold("/api/stream?app=1", Duration::from_secs(5))
        .unwrap();
    assert!(
        started.elapsed() >= Duration::from_millis(100),
        "it returned before the server ended the stream"
    );
    let request = handle.join().unwrap();
    assert!(
        request.starts_with("GET /api/stream?app=1&t=tok HTTP/1.1"),
        "{request}"
    );
}

#[test]
fn a_held_stream_that_goes_quiet_ends() {
    let (running, handle) = serving(|_| std::thread::sleep(Duration::from_millis(600)));
    let started = std::time::Instant::now();
    running
        .hold("/api/stream?app=1", Duration::from_millis(150))
        .unwrap();
    assert!(started.elapsed() < Duration::from_millis(500));
    handle.join().unwrap();
}
