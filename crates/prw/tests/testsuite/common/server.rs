//! A running `prw serve` and a plain HTTP client for it, shared by the tests that speak to the page's server.
#![allow(dead_code)]
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::Duration;

use serde_json::Value;
use testkit::Sandbox;

const PRW: &str = env!("CARGO_BIN_EXE_prw");

/// A running `prw serve`: the address it printed and the process.
pub struct Server {
    pub child: Child,
    pub port: u16,
    pub token: String,
    pub line: String,
}

impl Server {
    pub fn start(s: &Sandbox, env: &[(&str, &str)]) -> Server {
        let mut command = s.command(Path::new(PRW));
        command.arg("serve").envs(env.iter().copied());
        Server::spawn(command)
    }

    /// A server started by `command`, which must run `prw serve`.
    pub fn spawn(mut command: std::process::Command) -> Server {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("prw serve runs");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("stdout"))
            .read_line(&mut line)
            .expect("the address line");
        let line = line.trim().to_string();
        let Some(rest) = line.strip_prefix("http://127.0.0.1:") else {
            let _ = child.kill();
            let said = child
                .wait_with_output()
                .map(|out| out.stderr)
                .unwrap_or_default();
            panic!(
                "not the address line: {line:?}; its stderr: {}",
                String::from_utf8_lossy(&said)
            );
        };
        let (port, token) = rest.split_once("/?t=").expect("port and token");
        Server {
            port: port.parse().expect("a port"),
            token: token.to_string(),
            line,
            child,
        }
    }

    pub fn stop(self) {
        drop(self);
    }

    pub fn get(&self, path: &str) -> Reply {
        self.ask("GET", path, &[], "")
    }

    /// A request on the computer's own address with the token, as the page makes it.
    pub fn api(&self, method: &str, path: &str, body: &Value) -> Reply {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let with = format!("{path}{}t={}", join(path), self.token);
        self.ask(method, &with, &[("Origin", &origin)], &body.to_string())
    }

    /// A page or part of it, asked as the browser asks: with the token.
    pub fn page(&self, path: &str) -> Reply {
        self.get(&format!("{path}{}t={}", join(path), self.token))
    }

    /// A form post as htmx sends it: from the page's own origin, the fields as pairs.
    pub fn form(&self, path: &str, fields: &[(&str, &str)]) -> Reply {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let path = format!("{path}{}t={}", join(path), self.token);
        let body: Vec<String> = fields
            .iter()
            .map(|(name, text)| format!("{}={}", encode(name), encode(text)))
            .collect();
        let headers = [
            ("Origin", origin.as_str()),
            ("HX-Request", "true"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ];
        self.ask("POST", &path, &headers, &body.join("&"))
    }

    pub fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
        let host = format!("127.0.0.1:{}", self.port);
        request(
            &format!("127.0.0.1:{}", self.port),
            &host,
            method,
            path,
            headers,
            body,
        )
    }
}

/// The server ends with its test: on a pass, a failed assert and a panic.
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn join(path: &str) -> &'static str {
    if path.contains('?') {
        "&"
    } else {
        "?"
    }
}

pub struct Reply {
    pub code: u16,
    pub head: String,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|why| panic!("not JSON ({why}): {}", self.body))
    }
}

pub fn request(
    to: &str,
    host: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    let mut stream = TcpStream::connect(to).unwrap_or_else(|why| panic!("connect {to}: {why}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let mut text = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str(&format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ));
    stream.write_all(text.as_bytes()).unwrap();
    let mut raw = Vec::new();
    // a busy machine can make an answer slow: 60 s, and a reply that never came says why;
    // an answer that does not end (the event stream) is read as far as its head and the first chunk
    let mut read = Ok(());
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(why) => {
                read = Err(why);
                break;
            }
        }
        let seen = String::from_utf8_lossy(&raw).to_ascii_lowercase();
        if seen.contains("\r\n\r\n") && seen.contains("text/event-stream") {
            break;
        }
    }
    let raw = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let code = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("no status in {head:?} for {method} {path} (read: {read:?})"));
    Reply {
        code,
        head: head.to_string(),
        body: body.to_string(),
    }
}

/// Whether nothing listens at `to` any more, within 5 s: a listener told to stop is gone a moment after the answer
/// that says so.
pub fn stops_listening(to: &str) -> bool {
    let ends = std::time::Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(to).is_ok() {
        if std::time::Instant::now() >= ends {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// An answer that does not end: the head at once, then the body as it comes.
pub struct Stream {
    pub head: String,
    stream: TcpStream,
    body: Vec<u8>,
}

impl Stream {
    /// A header of the answer.
    pub fn header(&self, name: &str) -> Option<String> {
        let prefix = format!("{}:", name.to_ascii_lowercase());
        self.head.lines().find_map(|line| {
            let lower = line.to_ascii_lowercase();
            lower
                .starts_with(&prefix)
                .then(|| line[prefix.len()..].trim().to_string())
        })
    }

    /// Reads until the body shows `text` (true) or `seconds` pass (false).
    pub fn sees(&mut self, text: &str, seconds: u64) -> bool {
        let ends = std::time::Instant::now() + Duration::from_secs(seconds);
        self.stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        while std::time::Instant::now() < ends {
            if String::from_utf8_lossy(&self.body).contains(text) {
                return true;
            }
            let mut chunk = [0u8; 4096];
            match self.stream.read(&mut chunk) {
                Ok(0) => return false,
                Ok(n) => self.body.extend_from_slice(&chunk[..n]),
                Err(_) => {}
            }
        }
        String::from_utf8_lossy(&self.body).contains(text)
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

impl Server {
    /// A POST the page makes whose answer streams.
    pub fn stream(&self, path: &str, body: &Value) -> Stream {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", self.port)).unwrap();
        let body = body.to_string();
        let text = format!(
            "POST {path}?t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: {origin}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            self.token,
            self.port,
            body.len()
        );
        stream.write_all(text.as_bytes()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let mut raw = Vec::new();
        let mut chunk = [0u8; 1];
        while !raw.ends_with(b"\r\n\r\n") {
            match stream.read(&mut chunk) {
                Ok(1) => raw.push(chunk[0]),
                _ => break,
            }
        }
        let head = String::from_utf8_lossy(&raw).into_owned();
        Stream {
            head,
            stream,
            body: Vec::new(),
        }
    }

    /// The app's own event stream (`app=1`), open until the returned connection is dropped.
    pub fn app_stream(&self) -> TcpStream {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", self.port)).unwrap();
        let text = format!(
            "GET /api/stream?app=1&t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            self.token, self.port
        );
        stream.write_all(text.as_bytes()).unwrap();
        stream
    }

    /// The first event line of the stream (the app's own with `app`) that holds `wanted`, after `after` ran once the
    /// stream was open, read within 8 s.
    pub fn heard_after(&self, app: bool, wanted: &str, after: impl FnOnce()) -> String {
        let mut after = Some(after);
        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", self.port)).unwrap();
        let mark = if app { "app=1&" } else { "" };
        let origin = format!(
            "GET /api/stream?{mark}t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            self.token, self.port
        );
        stream.write_all(origin.as_bytes()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let mut seen = String::new();
        let mut chunk = [0u8; 1024];
        let ends = std::time::Instant::now() + Duration::from_secs(8);
        while std::time::Instant::now() < ends {
            if let Ok(n) = stream.read(&mut chunk) {
                seen.push_str(&String::from_utf8_lossy(&chunk[..n]));
            }
            if seen.contains(": open") {
                if let Some(after) = after.take() {
                    after();
                }
            }
            let line = seen
                .lines()
                .find(|line| line.starts_with("data:") && line.contains(wanted));
            if let Some(line) = line {
                return line.to_string();
            }
        }
        panic!("no event arrived: {seen:?}");
    }
}
