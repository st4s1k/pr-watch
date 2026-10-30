//! `prw serve` end to end (part 1): the page as it is, its token, the saved port, the event stream and the phone's
//! listener. `prw` runs as a program in the testkit's sandbox; the test speaks plain HTTP to it.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use testkit::Sandbox;

const PRW: &str = env!("CARGO_BIN_EXE_prw");
const TOKEN_FREE: &str = "/fonts/ubuntu-sans-latin-variable.woff2";

/// A running `prw serve`: the address it printed and the process.
struct Server {
    child: Child,
    port: u16,
    token: String,
    line: String,
}

impl Server {
    fn start(s: &Sandbox, env: &[(&str, &str)]) -> Server {
        let mut command = s.command(Path::new(PRW));
        command.arg("serve").envs(env.iter().copied());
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
        let rest = line
            .strip_prefix("http://127.0.0.1:")
            .unwrap_or_else(|| panic!("not the address line: {line:?}"));
        let (port, token) = rest.split_once("/?t=").expect("port and token");
        Server {
            port: port.parse().expect("a port"),
            token: token.to_string(),
            line,
            child,
        }
    }

    fn stop(mut self) {
        self.child.kill().expect("kill");
        self.child.wait().expect("wait");
    }

    fn get(&self, path: &str) -> Reply {
        self.ask("GET", path, &[], "")
    }

    /// A request on the computer's own address with the token, as the page makes it.
    fn api(&self, method: &str, path: &str, body: &Value) -> Reply {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let with = format!("{path}{}t={}", join(path), self.token);
        self.ask(method, &with, &[("Origin", &origin)], &body.to_string())
    }

    fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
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

fn join(path: &str) -> &'static str {
    if path.contains('?') {
        "&"
    } else {
        "?"
    }
}

struct Reply {
    code: u16,
    head: String,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|why| panic!("not JSON ({why}): {}", self.body))
    }
}

fn request(
    to: &str,
    host: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    let mut stream = TcpStream::connect(to).unwrap_or_else(|why| panic!("connect {to}: {why}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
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
    let _ = stream.read_to_end(&mut raw);
    let raw = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let code = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("no status in {head:?}"));
    Reply {
        code,
        head: head.to_string(),
        body: body.to_string(),
    }
}

/// The names `pages.py` lists between `start` and `end`, in its order.
fn listed(source: &str, start: &str, end: &str) -> Vec<String> {
    let from = source.find(start).expect("the start") + start.len();
    let part = &source[from..from + source[from..].find(end).expect("the end")];
    part.split('"')
        .skip(1)
        .step_by(2)
        .filter(|name| name.starts_with("ui/"))
        .map(String::from)
        .collect()
}

fn page_files() -> (Vec<String>, Vec<String>) {
    let pages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/pages.py");
    let source = std::fs::read_to_string(pages).expect("dashboard/pages.py");
    (
        listed(&source, "UI_JS = (", "UI_CSS = ("),
        listed(&source, "UI_CSS = (", "LATER = {"),
    )
}

fn in_order(html: &str, names: &[String]) {
    let mut at = 0;
    for name in names {
        let mark = format!("/* {name} */");
        let found = html[at..]
            .find(&mark)
            .unwrap_or_else(|| panic!("{name} is not inlined in its order"));
        at += found + mark.len();
    }
}

/// The first event line of the stream after `after` ran, read within 5 s.
fn event_after(server: &Server, after: impl FnOnce()) -> String {
    let mut after = Some(after);
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", server.port)).unwrap();
    let origin = format!(
        "GET /api/stream?t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
        server.token, server.port
    );
    stream.write_all(origin.as_bytes()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let mut seen = String::new();
    let mut chunk = [0u8; 1024];
    let ends = Instant::now() + Duration::from_secs(8);
    while Instant::now() < ends {
        if let Ok(n) = stream.read(&mut chunk) {
            seen.push_str(&String::from_utf8_lossy(&chunk[..n]));
        }
        if seen.contains(": open") {
            if let Some(after) = after.take() {
                after();
            }
        }
        if let Some(line) = seen.lines().find(|line| line.starts_with("data:")) {
            return line.to_string();
        }
    }
    panic!("no event arrived: {seen:?}");
}

#[test]
fn prw_serve_serves_the_page() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"title": "Test <PR> Watch"}"#);
    let first = Server::start(&s, &[]);

    // The token: every address needs it, but the fonts.
    assert_eq!(first.ask("GET", "/", &[], "").code, 403);
    assert_eq!(
        first.ask("GET", "/api/later?name=mytickets", &[], "").code,
        403
    );
    assert_eq!(first.get(TOKEN_FREE).code, 200);
    // A POST needs the page's own Origin.
    let theme = json!({"theme": "cosmic"});
    let url = format!("/api/ui?t={}", first.token);
    let other = [("Origin", "http://evil.example")];
    assert_eq!(
        first.ask("POST", &url, &other, &theme.to_string()).code,
        403
    );
    assert_eq!(first.ask("POST", &url, &[], &theme.to_string()).code, 403);
    assert_eq!(first.api("POST", "/api/ui", &theme).json()["ok"], true);
    assert_eq!(
        first
            .api("POST", "/api/ui", &json!({"theme": "No Good"}))
            .code,
        400
    );

    // The page: each ui file inlined in its order, the saved theme, the title (escaped), no mark left.
    let home = first.api("GET", "/", &json!({}));
    assert_eq!(home.code, 200, "{}", home.head);
    let (js, css) = page_files();
    assert!(js.len() > 100 && css.len() > 50, "pages.py was read");
    in_order(&home.body, &js);
    in_order(&home.body, &css);
    assert!(
        home.body.contains(r#"{"theme":"cosmic"}"#),
        "the saved theme"
    );
    assert!(
        home.body.contains("<title>Test &lt;PR&gt; Watch</title>"),
        "the title"
    );
    assert!(!home.body.contains("/*{{"), "a mark is left in the page");
    for path in ["/panel", "/setup", "/gallery"] {
        assert_eq!(first.api("GET", path, &json!({})).code, 200, "{path}");
    }
    assert_eq!(first.api("GET", "/vendor/xterm.css", &json!({})).code, 200);
    assert_eq!(first.api("GET", "/vendor/nothing.js", &json!({})).code, 404);
    let later = first
        .api("GET", "/api/later?name=mytickets", &json!({}))
        .json();
    assert!(later["js"]
        .as_str()
        .unwrap()
        .contains("/* ui/mytickets/mytickets.js */"));
    assert_eq!(
        first.api("GET", "/api/later?name=nothing", &json!({})).code,
        404
    );
    let nothing = first.api("GET", "/api/nothing-yet", &json!({}));
    assert_eq!(nothing.code, 404);
    assert!(nothing.json()["message"].as_str().unwrap().len() > 3);

    // The same port and token after a stop, and after prw quit.
    let line = first.line.clone();
    first.stop();
    let again = Server::start(&s, &[]);
    assert_eq!(again.line, line);
    let quit = s.prw(&["quit"]);
    assert_eq!(quit.code, 0, "{}", quit.err);
    let mut again = again;
    assert!(
        again.child.wait().unwrap().success(),
        "prw quit ends prw serve"
    );
    let third = Server::start(&s, &[]);
    assert_eq!(third.line, line);

    // A port still taken after the wait stops serve with one line naming the port.
    let mut taken = s.command(Path::new(PRW));
    let run = taken
        .env("PRW_PORT_WAIT_SECS", "1")
        .args(["serve"])
        .output()
        .expect("runs");
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(
        !run.status.success() && said.contains(&third.port.to_string()),
        "{said}"
    );

    // The stream: one small event per change another process makes.
    let event = event_after(&third, || {
        let body =
            json!({"pictures": [{"key": "orders#1", "mine": true, "head": "h", "base": "main"}]});
        let run = s.prw_with(&[], &body.to_string(), &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    });
    assert!(event.contains(r#""kind":"pr""#), "{event}");
    third.stop();

    phone(&s);
}

/// The phone's listener: this computer's local address (::1 stands for it here), a private client in its range.
fn phone(s: &Sandbox) {
    let network = s.state().join("network.json");
    std::fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let env = [
        ("PRW_NETWORK", net.as_str()),
        ("PRW_PHONE_CLIENTS", "::1/128"),
        ("PRW_PHONE_EVERY", "0.2"),
    ];
    let server = Server::start(s, &env);
    assert_eq!(
        server.api("GET", "/api/phone", &json!({})).json()["status"],
        "off"
    );
    let on = server.api("POST", "/api/phone", &json!({"on": true}));
    assert_eq!(on.code, 200, "{}", on.body);
    let phone = server.api("GET", "/api/phone", &json!({})).json();
    assert_eq!(phone["status"], "listening", "{phone}");
    let url = phone["url"].as_str().unwrap();
    assert_eq!(
        url,
        format!("http://[::1]:{}/?t={}", server.port, server.token)
    );
    assert!(
        phone["qr"].as_str().unwrap().contains("<svg"),
        "the QR code"
    );

    let to = format!("[::1]:{}", server.port);
    let host = to.as_str();
    let token = format!("/?t={}", server.token);
    assert_eq!(request(&to, host, "GET", &token, &[], "").code, 200);
    let setup = format!("/setup?t={}", server.token);
    assert_eq!(
        request(&to, host, "GET", &setup, &[], "").code,
        403,
        "the setup is for the computer only"
    );
    assert_eq!(
        request(&to, "evil.example", "GET", &token, &[], "").code,
        403
    );
    assert_eq!(
        request(&to, host, "GET", "/", &[], "").code,
        403,
        "no token, no cookie"
    );
    let cookie = request(&to, host, "GET", &token, &[], "").head;
    assert!(
        cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"),
        "{cookie}"
    );
    let name = cookie
        .split("set-cookie: ")
        .nth(1)
        .or_else(|| cookie.split("Set-Cookie: ").nth(1))
        .unwrap();
    let pair = name.split(';').next().unwrap();
    let back = request(&to, host, "GET", "/", &[("Cookie", pair)], "");
    assert_eq!(
        back.code, 302,
        "the phone's cookie brings it back with the token"
    );
    server.stop();

    // A client outside a private range is refused, with the switch still on after a restart.
    let env = [("PRW_NETWORK", net.as_str()), ("PRW_PHONE_EVERY", "0.2")];
    let server = Server::start(s, &env);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(
        request(&to, host, "GET", &token, &[], "").code,
        403,
        "a public address"
    );
    let off = server.api("POST", "/api/phone", &json!({"on": false}));
    assert_eq!(off.json()["phone"]["status"], "off");
    assert!(TcpStream::connect(&to).is_err(), "the listener is stopped");
    server.stop();
}

// ---------- part 2: the cards from the kept states ----------

const T0: &str = "2026-11-02T10:00:00Z";

/// The fields a page reads of one address, from `shapes/<name>.json`: dotted paths, `[]` for every element of a list.
fn shape(name: &str) -> Vec<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/shapes")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(file).expect("a shape file"))
        .expect("a list of paths")
}

fn has(value: &Value, path: &str) -> bool {
    match path.split_once('.') {
        _ if path.is_empty() => true,
        Some((head, rest)) if head.ends_with("[]") => value[&head[..head.len() - 2]]
            .as_array()
            .is_some_and(|list| list.iter().all(|one| has(one, rest))),
        Some((head, rest)) => value.get(head).is_some_and(|inner| has(inner, rest)),
        None if path.ends_with("[]") => value[&path[..path.len() - 2]].is_array(),
        None => value.get(path).is_some(),
    }
}

fn reads(value: &Value, name: &str) {
    for path in shape(name) {
        assert!(
            has(value, &path),
            "{name}: the page reads {path}, which is not there:\n{value:#}"
        );
    }
}

fn node(number: u32, author: &str, title: &str, extra: Value) -> Value {
    let mut node = json!({
        "number": number, "title": title, "headRefName": format!("feature/x-{number}"), "baseRefName": "main",
        "headRefOid": format!("h{number}"), "isDraft": false, "merged": false, "closed": false,
        "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "additions": 10, "deletions": 2,
        "author": {"login": author, "name": format!("Name of {author}")},
        "reviewRequests": {"nodes": []}, "reviews": {"nodes": []}, "reviewThreads": {"nodes": []},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": []}}}}]},
    });
    for (name, value) in extra.as_object().expect("extra") {
        node[name] = value.clone();
    }
    node
}

fn answer(args: &[&str], has: &[&str], stdout: String) -> Value {
    json!({"args": args, "has": has, "stdout": stdout})
}

/// Three PRs: yours with two findings (orders#167), yours behind main (orders#170), one to review (auth#9).
fn world(s: &Sandbox) {
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/auth", "name": "auth"}]}"#);
    let thread = |resolved: bool| json!({"isResolved": resolved, "comments": {"nodes": [{"author": {"login": "me"}}]}});
    let said = |id: &str, by: &str| {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "src/a.rs", "line": 7,
        "comments": {"nodes": [{"author": {"login": by, "name": format!("Name of {by}")}, "body": "Why?", "url": format!("https://x/{id}"), "createdAt": "2026-10-30T09:00:00Z"}]}})
    };
    let review = json!({"nodes": [{"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h167"}}]});
    let orders = json!({"data": {"repository": {
        "pr167": node(167, "me", "ORD-5 Add the thing", json!({"reviews": review, "reviewThreads": {"nodes": [thread(false), thread(false), thread(true),
            said("T1", "lena"), said("T2", "omar"), said("T3", "lena")]}})),
        "pr170": node(170, "me", "Move it", json!({"mergeStateStatus": "BEHIND"})),
    }}});
    let auth = json!({"data": {"repository": {"pr9": node(9, "dana", "Fix the auth thing", json!({"headRefName": "bugfix/auth-12-x"}))}}});
    s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n170\n".into()),
        answer(&["api", "repos/acme/auth/pulls?state=open&per_page=100"], &[], "9\n".into()),
        answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
        answer(&["api", "graphql"], &["name=auth"], auth.to_string()),
    ]}).to_string());
}

/// orders#170 merges: the next check reads it by its number and keeps it merged.
fn merged(s: &Sandbox) {
    let orders = json!({"data": {"repository": {
        "pr167": node(167, "me", "ORD-5 Add the thing", json!({})),
        "pr170": node(170, "me", "Move it", json!({"merged": true, "closed": true})),
    }}});
    s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
        answer(&["api", "repos/acme/auth/pulls?state=open&per_page=100"], &[], "9\n".into()),
        answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
        answer(&["api", "graphql"], &["name=auth"], json!({"data": {"repository": {"pr9": node(9, "dana", "Fix the auth thing", json!({}))}}}).to_string()),
    ]}).to_string());
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn card<'a>(status: &'a Value, key: &str) -> &'a Value {
    let (repo, number) = key.split_once('#').unwrap();
    let number: u64 = number.parse().unwrap();
    status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["repo"] == repo && card["number"] == number)
        .unwrap_or_else(|| panic!("no card {key} in {status:#}"))
}

/// The boxes (x, y, w, h), the arrows (from, to, points) and the words (x, y, w) of a diagram.
type Drawn = (
    Vec<(f64, f64, f64, f64)>,
    Vec<(String, String, Vec<(f64, f64)>)>,
    Vec<(f64, f64, f64)>,
);

fn attr(tag: &str, name: &str) -> String {
    let at = tag
        .find(&format!(" {name}=\""))
        .unwrap_or_else(|| panic!("no {name} in {tag}"))
        + name.len()
        + 3;
    tag[at..].split('"').next().unwrap().to_string()
}

fn number(tag: &str, name: &str) -> f64 {
    attr(tag, name).parse().unwrap()
}

fn drawn(svg: &str) -> Drawn {
    let tags = |start: &str| -> Vec<String> {
        svg.split(start)
            .skip(1)
            .map(|rest| format!(" {}", rest.split('>').next().unwrap()))
            .collect()
    };
    let boxes = tags("<rect ")
        .iter()
        .map(|t| {
            (
                number(t, "x"),
                number(t, "y"),
                number(t, "width"),
                number(t, "height"),
            )
        })
        .collect();
    let arrows = tags("<path class=\"e\"")
        .iter()
        .map(|t| {
            let points = attr(t, "d")
                .replace('M', "")
                .split('L')
                .map(|p| {
                    let (x, y) = p.trim().split_once(' ').unwrap();
                    (x.parse().unwrap(), y.parse().unwrap())
                })
                .collect();
            (attr(t, "data-from"), attr(t, "data-to"), points)
        })
        .collect();
    let words = tags("<text class=\"lbl\"")
        .iter()
        .map(|t| (number(t, "x"), number(t, "y"), number(t, "data-w")))
        .collect();
    (boxes, arrows, words)
}

/// No arrow and no words cross the inside of a box.
fn nothing_crosses(drawn: &Drawn) {
    let (boxes, arrows, words) = drawn;
    let inside = |(bx, by, bw, bh): &(f64, f64, f64, f64),
                  (x0, y0, x1, y1): (f64, f64, f64, f64)| {
        x0.max(*bx + 0.5) < x1.min(bx + bw - 0.5) && y0.max(*by + 0.5) < y1.min(by + bh - 0.5)
    };
    for (from, to, points) in arrows {
        for pair in points.windows(2) {
            let rect = (
                pair[0].0.min(pair[1].0),
                pair[0].1.min(pair[1].1) - 0.1,
                pair[0].0.max(pair[1].0),
                pair[0].1.max(pair[1].1) + 0.1,
            );
            let rect = (rect.0 - 0.1, rect.1, rect.2 + 0.1, rect.3);
            assert!(
                !boxes.iter().any(|b| inside(b, rect)),
                "the arrow {from} to {to} crosses a box"
            );
        }
    }
    for (x, y, w) in words {
        let rect = (x - w / 2.0, y - 10.0, x + w / 2.0, *y + 2.0);
        assert!(
            !boxes.iter().any(|b| inside(b, rect)),
            "words at {x},{y} cross a box"
        );
    }
}

#[test]
fn prw_serve_gives_the_cards() {
    let s = Sandbox::new(PRW);
    world(&s);
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    for event in ["read", "plan"] {
        let moved = s.prw(&["state", "move", "step", "ORD-5", event, "--by", "session"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
    }
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let get = |path: &str| server.api("GET", path, &json!({}));

    // /api/status: each card's state and owner as one name, with the fields the page reads.
    let status = get("/api/status").json();
    reads(&status, "status");
    let fixing = card(&status, "orders#167");
    assert_eq!(fixing["stateName"], "Fixing · fix session");
    assert_eq!(
        card(&status, "orders#170")["stateName"],
        "Behind main · PR Watch"
    );
    assert_eq!(fixing["ticket"], "ORD-5");
    let missing = fixing["ready"]["missing"].as_array().unwrap();
    assert!(
        missing
            .iter()
            .any(|m| m["kind"] == "findings" && m["say"] == "2 findings · fix session"),
        "{missing:?}"
    );
    assert_eq!(fixing["ready"]["ready"], false);

    // The teammates' comments in groups per author, and the ticket's steps under the card.
    let from = &fixing["fromReviewers"];
    assert_eq!(from["count"], 3);
    assert_eq!(from["threads"].as_array().unwrap().len(), 3);
    assert_eq!(from["threads"][0]["path"], "src/a.rs");
    assert_eq!(from["threads"][0]["comments"][0]["body"], "Why?");
    assert_eq!(from["groups"][0]["by"], "lena");
    assert_eq!(from["groups"][0]["count"], 2);
    assert_eq!(from["groups"][1]["by"], "omar");
    let stages: Vec<(&str, &str)> = fixing["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["name"].as_str().unwrap(), s["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        stages,
        [
            ("Read", "done"),
            ("Plan", "run"),
            ("Build", "wait"),
            ("Test", "wait"),
            ("PR", "wait")
        ]
    );
    assert_eq!(card(&status, "orders#170")["steps"], json!([]));
    let auth = status["repos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "auth")
        .unwrap();
    assert_eq!(auth["prs"][0]["turn"], "me", "auth#9 waits for your review");
    assert_eq!(auth["prs"][0]["url"], "https://github.com/acme/auth/pull/9");

    // /api/summary: no GitHub call, your turn is the one to review.
    let calls = s.gh_calls().len();
    let summary = get("/api/summary").json();
    reads(&summary, "summary");
    assert_eq!(summary["yourTurn"], 1);
    assert_eq!(s.gh_calls().len(), calls, "the cards never call GitHub");

    // /api/map: the PR's moves, and `prw cards --json` agrees with the page.
    let map = get("/api/map?repo=orders&number=167").json();
    reads(&map, "map");
    assert_eq!(map["now"]["state"], "Fixing");
    assert_eq!(
        map["toGo"].as_array().unwrap().last().unwrap()["state"],
        "Merged"
    );
    assert_eq!(get("/api/map?repo=orders&number=999").code, 404);

    // A ticket's map: its steps, and the PRs it has.
    let ticket = get("/api/map?ticket=ORD-5").json();
    reads(&ticket, "mapticket");
    assert_eq!(ticket["now"]["state"], "Planning");
    assert_eq!(ticket["prs"][0]["pr"], "orders#167");
    assert_eq!(
        ticket["toGo"].as_array().unwrap().last().unwrap()["state"],
        "Done"
    );
    assert_eq!(get("/api/map?ticket=NONE-1").code, 404);
    let public = s.prw(&["cards", "--json"]).json();
    reads(&public, "cards");
    assert_eq!(public["version"], 1);
    let same = public["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "orders#167")
        .unwrap();
    assert_eq!(same["stateName"], fixing["stateName"]);
    assert_eq!(same["ready"], fixing["ready"]);
    assert_eq!(public["cards"].as_array().unwrap().len(), 3);

    // The Stages map's diagram: a place for every state, an arrow for every move, nothing crossed.
    let tables = s.prw(&["tables", "--json"]).json();
    let pr = tables["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "pr")
        .unwrap();
    let picture = get("/api/map/diagram").json();
    assert_eq!(picture["ok"], true);
    let svg = picture["svg"].as_str().unwrap();
    for state in pr["states"].as_array().unwrap() {
        let id = format!("data-id=\"{}\"", state["id"].as_str().unwrap());
        assert!(svg.contains(&id), "{id} has no place");
    }
    let drawn = drawn(svg);
    for row in pr["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| !r["from"].is_null() && r["from"] != r["to"])
    {
        let (from, to) = (row["from"].as_str().unwrap(), row["to"].as_str().unwrap());
        assert!(
            drawn.1.iter().any(|a| a.0 == from && a.1 == to),
            "the move {from} to {to} ({}) has no arrow",
            row["event"]
        );
    }
    nothing_crosses(&drawn);
    assert_eq!(get("/api/map/review/diagram").json()["ok"], true);

    // A merged PR of yours is on the Merged list with its title and branch.
    assert_eq!(status["merged"]["mine"], json!([]));
    merged(&s);
    let after = get("/api/status").json();
    reads(&after, "status");
    let list = after["merged"]["mine"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{after:#}");
    assert_eq!(list[0]["title"], "Move it");
    assert_eq!(list[0]["branch"], "feature/x-170");
    assert_eq!(list[0]["url"], "https://github.com/acme/orders/pull/170");
    assert_eq!(after["merged"]["prs"], json!([]));
    server.stop();
}
