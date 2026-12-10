use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::Value;

pub struct FakeGithub {
    pub url: String,
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

struct Request {
    method: String,
    path: String,
    body: String,
}

impl FakeGithub {
    pub fn start(world: PathBuf, log: PathBuf) -> FakeGithub {
        let listener =
            TcpListener::bind("127.0.0.1:0").unwrap_or_else(|why| panic!("a free port: {why}"));
        let url = format!(
            "http://{}",
            listener
                .local_addr()
                .unwrap_or_else(|why| panic!("an address: {why}"))
        );
        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let stop = Arc::clone(&stop);
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let (world, log) = (world.clone(), log.clone());
                    thread::spawn(move || answer(stream, &world, &log));
                }
            })
        };
        FakeGithub {
            url,
            stop,
            server: Some(server),
        }
    }
}

impl Drop for FakeGithub {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.url.trim_start_matches("http://"));
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 4096];
    let head_end = loop {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            return None;
        }
        data.extend_from_slice(&buffer[..read]);
        if let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break at + 4;
        }
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let length: usize = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse().ok())?
        })
        .unwrap_or(0);
    while data.len() < head_end + length {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
    }
    let mut first = head.lines().next().unwrap_or_default().split(' ');
    Some(Request {
        method: first.next().unwrap_or_default().to_string(),
        path: first.next().unwrap_or_default().to_string(),
        body: String::from_utf8_lossy(&data[head_end..]).into_owned(),
    })
}

fn world_http(world: &PathBuf) -> Vec<Value> {
    fs::read_to_string(world)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|world| world["http"].as_array().cloned())
        .unwrap_or_default()
}

fn found(entries: &[Value], request: &Request) -> Option<Value> {
    let call = format!(
        "{} {}",
        request.method,
        request.path.trim_start_matches('/')
    );
    entries
        .iter()
        .find(|entry| {
            entry["call"]
                .as_str()
                .is_some_and(|wanted| call.starts_with(wanted))
                && entry["has"].as_array().is_none_or(|texts| {
                    texts
                        .iter()
                        .filter_map(Value::as_str)
                        .all(|text| request.body.contains(text))
                })
        })
        .cloned()
}

fn builtin(request: &Request) -> Option<Value> {
    (request.method == "GET"
        && request
            .path
            .trim_start_matches('/')
            .starts_with("rate_limit"))
    .then(|| serde_json::json!({"status": 200, "body": {"resources": {}}}))
}

fn answer(mut stream: TcpStream, world: &PathBuf, log: &PathBuf) {
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
        let _ = file.write_all(
            format!(
                "{} {} {}\n",
                request.method,
                request.path.trim_start_matches('/'),
                request.body
            )
            .as_bytes(),
        );
    }
    let entry = found(&world_http(world), &request).or_else(|| builtin(&request));
    let Some(entry) = entry else {
        let body = format!(
            r#"{{"message":"fake github: no answer in the world for {} {}"}}"#,
            request.method,
            request.path.trim_start_matches('/')
        );
        reply(&mut stream, 404, &[], &body);
        return;
    };
    if entry["drop"] == true {
        return;
    }
    if let Some(ms) = entry["sleep_ms"].as_u64() {
        thread::sleep(Duration::from_millis(ms));
    }
    let body = match &entry["body"] {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let headers: Vec<(String, String)> = entry["headers"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string())))
        .collect();
    let status = entry["status"]
        .as_u64()
        .and_then(|code| u16::try_from(code).ok())
        .unwrap_or(200);
    reply(&mut stream, status, &headers, &body);
}

fn reply(stream: &mut TcpStream, status: u16, headers: &[(String, String)], body: &str) {
    let extra = headers
        .iter()
        .fold(String::new(), |mut lines, (name, value)| {
            let _ = write!(lines, "{name}: {value}\r\n");
            lines
        });
    let text = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(text.as_bytes());
}
