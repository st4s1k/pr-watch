use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

pub struct FakeGithub {
    pub url: String,
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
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
    let headers = head
        .lines()
        .skip(1)
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_ascii_lowercase(), value.trim().to_string()))
        })
        .collect();
    Some(Request {
        method: first.next().unwrap_or_default().to_string(),
        path: first.next().unwrap_or_default().to_string(),
        headers,
        body: String::from_utf8_lossy(&data[head_end..]).into_owned(),
    })
}

fn world_entries(world: &PathBuf) -> Vec<Value> {
    fs::read_to_string(world)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|world| world["answers"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry["call"].is_string())
        .collect()
}

fn flatten(prefix: &str, value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => map.iter().for_each(|(key, one)| {
            let name = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}[{key}]")
            };
            flatten(&name, one, out);
        }),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .for_each(|(at, one)| flatten(&format!("{prefix}[{at}]"), one, out)),
        Value::String(text) => out.push(format!("{prefix}={text}")),
        other => out.push(format!("{prefix}={other}")),
    }
}

fn haystack(request: &Request) -> String {
    let mut lines = vec![format!(
        "{} {}",
        request.method,
        request.path.trim_start_matches('/')
    )];
    lines.extend(
        request
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}")),
    );
    lines.push(request.body.clone());
    if let Ok(body) = serde_json::from_str::<Value>(&request.body) {
        let mut flat = Vec::new();
        match body.get("query") {
            Some(query) => {
                flat.push(format!("query={}", query.as_str().unwrap_or_default()));
                flatten("", &body["variables"], &mut flat);
            }
            None => flatten("", &body, &mut flat),
        }
        lines.extend(flat);
    }
    lines.join("\n")
}

fn entry_matches(entry: &Value, call: &str, seen: &str) -> bool {
    entry["call"]
        .as_str()
        .is_some_and(|wanted| call.starts_with(wanted))
        && entry["has"].as_array().is_none_or(|texts| {
            texts
                .iter()
                .filter_map(Value::as_str)
                .all(|text| seen.contains(text))
        })
}

fn body_json(entry: &Value) -> Option<Value> {
    match &entry["body"] {
        Value::Object(_) => Some(entry["body"].clone()),
        Value::String(text) => serde_json::from_str(text).ok(),
        _ => None,
    }
}

fn is_error_entry(entry: &Value) -> bool {
    entry["drop"] == true || entry["status"].as_u64().unwrap_or(200) >= 400
}

fn copy_error(target: &mut Value, err: &Value) {
    if let Some(obj) = target.as_object_mut() {
        for field in ["drop", "status", "body"] {
            if let Some(val) = err.get(field) {
                obj.insert(field.to_string(), val.clone());
            } else {
                obj.remove(field);
            }
        }
    }
}

fn merge_repo_document(entry: &mut Value, entries: &[Value], first: usize, call: &str, seen: &str) {
    if call != "POST graphql"
        || !seen.contains("defaultBranchRef")
        || !seen.contains("pullRequests(states: [OPEN]")
        || is_error_entry(entry)
    {
        return;
    }
    let Some(mut primary) = body_json(entry) else {
        return;
    };
    if primary
        .pointer("/data/repository")
        .and_then(Value::as_object)
        .is_none()
    {
        return;
    }
    for other in &entries[first + 1..] {
        if !entry_matches(other, call, seen) {
            continue;
        }
        if let Some(obj) = entry.as_object_mut() {
            for timing in ["until", "sleep_ms"] {
                if !obj.contains_key(timing) {
                    if let Some(val) = other.get(timing) {
                        obj.insert(timing.to_string(), val.clone());
                    }
                }
            }
        }
        let has_pulls = primary.pointer("/data/repository/pullRequests").is_some();
        let has_branch = primary
            .pointer("/data/repository/defaultBranchRef")
            .is_some_and(|v| !v.is_null());
        if is_error_entry(other) {
            if !has_pulls || !has_branch {
                copy_error(entry, other);
                return;
            }
            continue;
        }
        if let Some(other_repo) = body_json(other)
            .as_ref()
            .and_then(|v| v.pointer("/data/repository"))
            .and_then(Value::as_object)
        {
            if let Some(repo_map) = primary
                .pointer_mut("/data/repository")
                .and_then(Value::as_object_mut)
            {
                for (k, v) in other_repo {
                    if repo_map.get(k).is_none_or(Value::is_null) {
                        repo_map.insert(k.clone(), v.clone());
                    }
                }
            }
        }
    }
    entry["body"] = primary;
}

fn found(entries: &[Value], request: &Request) -> Option<Value> {
    let call = format!(
        "{} {}",
        request.method,
        request.path.trim_start_matches('/')
    );
    let seen = haystack(request);
    let (first, mut entry) = entries
        .iter()
        .enumerate()
        .find(|(_, entry)| entry_matches(entry, &call, &seen))
        .map(|(at, entry)| (at, entry.clone()))?;
    merge_repo_document(&mut entry, entries, first, &call, &seen);
    Some(entry)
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
    let entry = found(&world_entries(world), &request).or_else(|| builtin(&request));
    let Some(entry) = entry else {
        let body = format!(
            r#"{{"message":"fake github: no answer in the world for {} {}"}}"#,
            request.method,
            request.path.trim_start_matches('/')
        );
        reply(&mut stream, 404, "application/json", &[], body.as_bytes());
        return;
    };
    if entry["drop"] == true {
        return;
    }
    if let Some(name) = entry["until"].as_str() {
        let mark = world.with_file_name(name);
        let give_up = Instant::now() + Duration::from_secs(120);
        while !mark.exists() && Instant::now() < give_up {
            thread::sleep(Duration::from_millis(20));
        }
    }
    if let Some(ms) = entry["sleep_ms"].as_u64() {
        thread::sleep(Duration::from_millis(ms));
    }
    let (content_type, body) = match entry["file"].as_str() {
        Some(path) => (
            "application/octet-stream",
            fs::read(path).unwrap_or_default(),
        ),
        None => (
            "application/json",
            match &entry["body"] {
                Value::String(text) => text.as_bytes().to_vec(),
                Value::Null => Vec::new(),
                other => other.to_string().into_bytes(),
            },
        ),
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
    reply(&mut stream, status, content_type, &headers, &body);
}

fn reply(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    headers: &[(String, String)],
    body: &[u8],
) {
    let extra = headers
        .iter()
        .fold(String::new(), |mut lines, (name, value)| {
            let _ = write!(lines, "{name}: {value}\r\n");
            lines
        });
    let head = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: {content_type}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}
