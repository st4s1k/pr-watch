use std::fmt::Write as _;
use std::io::Write;
use std::net::TcpStream;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

pub(crate) struct HttpReply;

impl HttpReply {
    pub(crate) const MARK_WAIT: Duration = Duration::from_secs(120);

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
                let _ = write!(lines, "{name}: {value}\r\n");
                lines
            });
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let send = match cut_after_bytes {
            Some(limit) => &body[..limit.min(body.len())],
            None => body,
        };
        let _ = stream.write_all(send);
    }
}
