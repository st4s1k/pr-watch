use std::io::{self, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

pub(crate) struct HttpReply;

impl HttpReply {
    pub(crate) const MARK_WAIT: Duration = Duration::from_secs(120);

    pub(crate) fn stop_server(
        name: &str,
        url: &str,
        stop: &AtomicBool,
        server: Option<JoinHandle<()>>,
    ) {
        stop.store(true, Ordering::SeqCst);
        match TcpStream::connect(url.trim_start_matches("http://")) {
            Err(why) if why.kind() != io::ErrorKind::ConnectionRefused => {
                eprintln!("testkit: {name} wake failed: {why}");
            }
            _ => {}
        }
        if let Some(server) = server {
            if server.join().is_err() {
                eprintln!("testkit: {name} server thread panicked");
            }
        }
    }

    pub(crate) fn wait_until(mark: &Path, limit: Duration) -> bool {
        let give_up = Instant::now() + limit;
        while !mark.exists() {
            if Instant::now() >= give_up {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
        true
    }

    pub(crate) fn fault(stream: &mut TcpStream, body: &Value) {
        Self::write(
            stream,
            "599 Fault",
            "application/json",
            &[],
            body.to_string().as_bytes(),
            None,
        );
    }

    pub(crate) fn write(
        stream: &mut TcpStream,
        status: &str,
        content_type: &str,
        headers: &[(String, String)],
        body: &[u8],
        cut_after_bytes: Option<usize>,
    ) {
        let extra = headers
            .iter()
            .fold(String::new(), |mut lines, (name, value)| {
                lines.push_str(name);
                lines.push_str(": ");
                lines.push_str(value);
                lines.push_str("\r\n");
                lines
            });
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        if let Err(why) = stream.write_all(head.as_bytes()) {
            if !is_disconnect(&why) {
                eprintln!("testkit: http head write failed: {why}");
            }
            return;
        }
        let send = match cut_after_bytes {
            Some(limit) => &body[..limit.min(body.len())],
            None => body,
        };
        if let Err(why) = stream.write_all(send) {
            if !is_disconnect(&why) {
                eprintln!("testkit: http body write failed: {why}");
            }
        }
    }
}

fn is_disconnect(why: &io::Error) -> bool {
    matches!(
        why.kind(),
        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
    )
}
