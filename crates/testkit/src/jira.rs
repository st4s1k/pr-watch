use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::http::HttpReply;
use crate::jirasearch::JiraSearch;

#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub body: String,
    pub headers: String,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }
}

pub struct FakeJira {
    pub url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

impl FakeJira {
    pub fn start(routes: &[(&str, &str)]) -> FakeJira {
        Self::serve(None, routes, None, HttpReply::MARK_WAIT)
    }

    pub fn start_in(folder: PathBuf, routes: &[(&str, &str)]) -> FakeJira {
        Self::start_waiting(folder, routes, HttpReply::MARK_WAIT)
    }

    pub fn start_waiting(
        folder: PathBuf,
        routes: &[(&str, &str)],
        mark_wait: Duration,
    ) -> FakeJira {
        Self::serve(Some(folder), routes, None, mark_wait)
    }

    pub fn start_searching(routes: &[(&str, &str)], search: JiraSearch) -> FakeJira {
        Self::serve(None, routes, Some(search), HttpReply::MARK_WAIT)
    }

    fn serve(
        folder: Option<PathBuf>,
        routes: &[(&str, &str)],
        search: Option<JiraSearch>,
        mark_wait: Duration,
    ) -> FakeJira {
        let listener =
            TcpListener::bind("127.0.0.1:0").unwrap_or_else(|why| panic!("a free port: {why}"));
        let url = format!(
            "http://{}",
            listener
                .local_addr()
                .unwrap_or_else(|why| panic!("an address: {why}"))
        );
        let routes: Arc<Vec<(String, String)>> = Arc::new(
            routes
                .iter()
                .map(|(key, body)| (key.to_string(), body.to_string()))
                .collect(),
        );
        let folder = Arc::new(folder);
        let search = Arc::new(search);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let (seen, stop) = (Arc::clone(&seen), Arc::clone(&stop));
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let (routes, folder, search, seen) = (
                        Arc::clone(&routes),
                        Arc::clone(&folder),
                        Arc::clone(&search),
                        Arc::clone(&seen),
                    );
                    thread::spawn(move || {
                        answer(
                            stream,
                            &routes,
                            folder.as_deref(),
                            search.as_ref().as_ref(),
                            &seen,
                            mark_wait,
                        );
                    });
                }
            })
        };
        FakeJira {
            url,
            seen,
            stop,
            server: Some(server),
        }
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn writes(&self) -> Vec<Seen> {
        self.seen()
            .into_iter()
            .filter(|one| one.method != "GET" && !one.path.ends_with("/search/jql"))
            .collect()
    }
}

fn read_request(stream: &mut TcpStream) -> Option<Seen> {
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
    let first = head.lines().next().unwrap_or_default();
    let mut parts = first.split(' ');
    Some(Seen {
        method: parts.next().unwrap_or_default().to_string(),
        path: parts.next().unwrap_or_default().to_string(),
        body: String::from_utf8_lossy(&data[head_end..]).into_owned(),
        headers: head.lines().skip(1).collect::<Vec<_>>().join("\n"),
    })
}

fn with_status(body: &str) -> (String, &str) {
    match body.split_once(' ') {
        Some((code, rest)) if code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()) => {
            (format!("{code} Answer"), rest)
        }
        _ => ("200 OK".to_string(), body),
    }
}

fn route_of(routes: &[(String, String)], request: &Seen) -> String {
    let exact = format!("{} {}", request.method, request.path);
    let bare = format!(
        "{} {}",
        request.method,
        request.path.split('?').next().unwrap_or_default()
    );
    let by_body = routes.iter().map(|(route, _)| route).find(|route| {
        route
            .split_once(" ~")
            .is_some_and(|(to, words)| to == bare && request.body.contains(words))
    });
    match by_body {
        Some(route) => route.clone(),
        None if routes.iter().any(|(route, _)| *route == exact) => exact,
        None => bare,
    }
}

struct Plan<'a> {
    drop_conn: bool,
    sleep_ms: Option<u64>,
    until: Option<&'a str>,
    cut_after_bytes: Option<usize>,
    headers: Vec<(String, String)>,
    rest: &'a str,
}

impl<'a> Plan<'a> {
    fn parse(spec: &'a str) -> Self {
        let mut plan = Self {
            drop_conn: false,
            sleep_ms: None,
            until: None,
            cut_after_bytes: None,
            headers: Vec::new(),
            rest: spec,
        };
        loop {
            if plan.rest == "drop" {
                plan.drop_conn = true;
                plan.rest = "";
                break;
            }
            if let Some(after) = plan.rest.strip_prefix("header ") {
                let (token, tail) = after.split_once(' ').unwrap_or((after, ""));
                if let Some((name, value)) = token.split_once(':') {
                    if !name.is_empty() {
                        plan.headers.push((name.to_string(), value.to_string()));
                        plan.rest = tail.trim_start();
                        continue;
                    }
                }
            }
            if let Some(after) = plan.rest.strip_prefix("sleep ") {
                let (token, tail) = after.split_once(' ').unwrap_or((after, ""));
                if let Ok(ms) = token.parse::<u64>() {
                    plan.sleep_ms = Some(ms);
                    plan.rest = tail.trim_start();
                    continue;
                }
            }
            if let Some(after) = plan.rest.strip_prefix("until ") {
                let (token, tail) = after.split_once(' ').unwrap_or((after, ""));
                if !token.is_empty() {
                    plan.until = Some(token);
                    plan.rest = tail.trim_start();
                    continue;
                }
            }
            if let Some(after) = plan.rest.strip_prefix("cut ") {
                let (token, tail) = after.split_once(' ').unwrap_or((after, ""));
                if let Ok(bytes) = token.parse::<usize>() {
                    plan.cut_after_bytes = Some(bytes);
                    plan.rest = tail.trim_start();
                    continue;
                }
            }
            break;
        }
        plan
    }
}

fn answer(
    mut stream: TcpStream,
    routes: &[(String, String)],
    folder: Option<&Path>,
    search: Option<&JiraSearch>,
    seen: &Mutex<Vec<Seen>>,
    mark_wait: Duration,
) {
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    if let Some(search) = search.filter(|search| search.answers(&request)) {
        let said = search.answer(&request.body);
        seen.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(request);
        HttpReply::write(
            &mut stream,
            "200 OK",
            "application/json",
            &[],
            said.as_bytes(),
            None,
        );
        return;
    }
    let key = route_of(routes, &request);
    let mut log = seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let listed: Vec<&String> = routes
        .iter()
        .filter(|(route, _)| *route == key)
        .map(|(_, body)| body)
        .collect();
    let earlier = log
        .iter()
        .filter(|one| route_of(routes, one) == key)
        .count();
    let spec = listed
        .get(earlier.min(listed.len().saturating_sub(1)))
        .map(|body| body.as_str());
    log.push(request);
    drop(log);
    let Some(spec) = spec else {
        HttpReply::write(
            &mut stream,
            "404 Not Found",
            "application/json",
            &[],
            br#"{"errorMessages":["no such route"]}"#,
            None,
        );
        return;
    };
    let plan = Plan::parse(spec);
    if let Some(name) = plan.until {
        let path = Path::new(name);
        let mark = if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(dir) = folder {
            dir.join(path)
        } else {
            path.to_path_buf()
        };
        if !HttpReply::wait_until(&mark, mark_wait) {
            let why = format!("fake jira: the mark {} never came", mark.display());
            return HttpReply::fault(&mut stream, &serde_json::json!({"errorMessages": [why]}));
        }
    }
    if let Some(ms) = plan.sleep_ms {
        thread::sleep(Duration::from_millis(ms));
    }
    if plan.drop_conn {
        return;
    }
    let (status, body) = if plan.rest.is_empty() {
        ("204 No Content".to_string(), "")
    } else {
        with_status(plan.rest)
    };
    HttpReply::write(
        &mut stream,
        &status,
        "application/json",
        &plan.headers,
        body.as_bytes(),
        plan.cut_after_bytes,
    );
}

impl Drop for FakeJira {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.url.trim_start_matches("http://"));
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
    }
}
