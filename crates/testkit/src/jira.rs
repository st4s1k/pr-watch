use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

/// One request the fake Jira got.
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    /// The path with its query, as sent.
    pub path: String,
    pub body: String,
    /// The headers as sent, one `name: value` per line.
    pub headers: String,
}

impl Seen {
    /// The value of one header (name in any case), if the request had it.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }
}

/// A fake Jira: an HTTP server on a free local port answering each `METHOD /path` with its canned body (404 for any
/// other), and keeping every request with its body. A route listed again is the next answer for it (the last one
/// repeats), so a status can change after a move. A route that ends ` ~words` answers only the requests whose body
/// holds those words (one search among several). A body of "" answers 204; one that starts with a status code and a
/// space (`401 {...}`) answers with that status. Stopped when dropped.
pub struct FakeJira {
    pub url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

impl FakeJira {
    pub fn start(routes: &[(&str, &str)]) -> FakeJira {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let url = format!("http://{}", listener.local_addr().expect("an address"));
        let routes: Vec<(String, String)> = routes
            .iter()
            .map(|(key, body)| (key.to_string(), body.to_string()))
            .collect();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let (seen, stop) = (seen.clone(), stop.clone());
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    answer(stream, &routes, &seen);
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

    /// Every request so far, in order.
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().expect("seen").clone()
    }

    /// The writes so far: every request that is not a GET (a search is a POST that only reads).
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

/// A canned body with the status it starts with (`401 {...}`), else 200.
fn with_status(body: &str) -> (String, &str) {
    match body.split_once(' ') {
        Some((code, rest)) if code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()) => {
            (format!("{code} Answer"), rest)
        }
        _ => ("200 OK".to_string(), body),
    }
}

/// The route that answers `request`: one that names words of its body (`METHOD /path ~words`), else its path with
/// its query, else its bare path.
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

fn answer(mut stream: TcpStream, routes: &[(String, String)], seen: &Mutex<Vec<Seen>>) {
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    let key = route_of(routes, &request);
    let mut log = seen.lock().expect("seen");
    let listed: Vec<&String> = routes
        .iter()
        .filter(|(route, _)| *route == key)
        .map(|(_, body)| body)
        .collect();
    let earlier = log
        .iter()
        .filter(|one| route_of(routes, one) == key)
        .count();
    let (status, body) = match listed.get(earlier.min(listed.len().saturating_sub(1))) {
        Some(body) if body.is_empty() => ("204 No Content".to_string(), ""),
        Some(body) => with_status(body),
        None => (
            "404 Not Found".to_string(),
            r#"{"errorMessages":["no such route"]}"#,
        ),
    };
    log.push(request);
    drop(log);
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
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
