use std::io::{BufRead, Read, Write};
use std::net::TcpListener;

use prw_core::cli::providers::ServerProbe;

use super::HttpProbe;

#[test]
fn an_unreachable_port_does_not_answer() {
    assert!(!HttpProbe.answers("http://127.0.0.1:1/"));
}

#[test]
fn a_responding_http_server_answers() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    let answer = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut request = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while request.read_line(&mut line).unwrap() > 2 {
            line.clear();
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n")
            .unwrap();
    });
    assert!(HttpProbe.answers(&url));
    answer.join().unwrap();
}

#[test]
fn a_tls_certificate_error_still_counts_as_answering() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/", server.local_addr().unwrap());
    let answer = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut hello = [0u8; 512];
        let _ = stream.read(&mut hello);
        stream
            .write_all(&[0x15, 0x03, 0x03, 0x00, 0x02, 0x02, 0x2a])
            .unwrap();
        let _ = stream.flush();
    });
    assert!(HttpProbe.answers(&url));
    answer.join().unwrap();
}

#[test]
fn a_non_loopback_http_url_is_refused_without_connecting() {
    let started = std::time::Instant::now();
    assert!(!HttpProbe.answers("http://192.0.2.1:81/"));
    assert!(
        started.elapsed() < std::time::Duration::from_millis(500),
        "took {:?}",
        started.elapsed()
    );
}
