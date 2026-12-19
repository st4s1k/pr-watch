use prw_dev::cmds::githubrelease::{find_release_with_sleep, Repo};
use prw_dev::github::Github;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct Recorded {
    method: String,
    target: String,
    auth: String,
    content_type: String,
    body: Vec<u8>,
}

struct MockReply {
    status: u16,
    body: String,
    link: Option<String>,
}

impl MockReply {
    fn json(status: u16, value: &Value) -> Self {
        Self {
            status,
            body: value.to_string(),
            link: None,
        }
    }

    fn json_with_link(status: u16, value: &Value, link: &str) -> Self {
        Self {
            status,
            body: value.to_string(),
            link: Some(link.to_string()),
        }
    }

    fn empty(status: u16) -> Self {
        Self {
            status,
            body: String::new(),
            link: None,
        }
    }
}

fn read_http_request(stream: &mut std::net::TcpStream) -> Recorded {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut chunk).unwrap();
        assert!(n > 0, "unexpected EOF before HTTP headers");
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let head = String::from_utf8_lossy(&raw[..header_end]).into_owned();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let mut auth = String::new();
    let mut content_type = String::new();
    let mut content_length: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "authorization" {
                auth = val.to_string();
            } else if key == "content-type" {
                content_type = val.to_string();
            } else if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
        }
    }
    let mut body = raw[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).unwrap();
        assert!(n > 0, "unexpected EOF before HTTP body");
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);
    Recorded {
        method,
        target,
        auth,
        content_type,
        body,
    }
}

fn spawn_mock(
    replies: Vec<MockReply>,
) -> (String, Arc<Mutex<Vec<Recorded>>>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_bg = Arc::clone(&seen);
    let mut queue = VecDeque::from(replies);
    let handle = thread::spawn(move || {
        while let Some(reply) = queue.pop_front() {
            let (mut stream, _) = listener.accept().unwrap();
            let req = read_http_request(&mut stream);
            seen_bg.lock().unwrap().push(req);
            let reason = match reply.status {
                200 => "OK",
                201 => "Created",
                204 => "No Content",
                401 => "Unauthorized",
                404 => "Not Found",
                500 => "Internal Server Error",
                _ => "Status",
            };
            let link_header = reply
                .link
                .as_deref()
                .map(|l| format!("Link: {l}\r\n"))
                .unwrap_or_default();
            let response = format!(
                "HTTP/1.1 {} {reason}\r\nContent-Type: application/json\r\n{link_header}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                reply.status,
                reply.body.len(),
                reply.body
            );
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
    (base, seen, handle)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("githubrelease-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fake_security(dir: &Path, token: Option<&str>) -> PathBuf {
    let script = dir.join("security");
    let body = match token {
        Some(tok) => format!("#!/bin/sh\necho '{tok}'\n"),
        None => "#!/bin/sh\nexit 44\n".to_string(),
    };
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn run_cli(base: &str, security: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .arg("run")
        .arg("github-release")
        .args(args)
        .env("PRW_GITHUB_API", base)
        .env("PRW_SECURITY_COMMAND", security)
        .env_remove("PR_WATCH_TOOLS")
        .output()
        .unwrap()
}

#[test]
fn repo_from_url_parses_ssh_https_and_rejects_local_paths() {
    assert_eq!(
        Repo::from_url("git@github.com:st4s1k/pr-watch.git"),
        Some(Repo {
            host: "github.com".to_string(),
            slug: "st4s1k/pr-watch".to_string(),
        })
    );
    assert_eq!(
        Repo::from_url("https://ghe.example/owner/repo"),
        Some(Repo {
            host: "ghe.example".to_string(),
            slug: "owner/repo".to_string(),
        })
    );
    assert_eq!(
        Repo::from_url("ssh://git@ghe.example:2222/owner/repo.git"),
        Some(Repo {
            host: "ghe.example".to_string(),
            slug: "owner/repo".to_string(),
        })
    );
    assert_eq!(Repo::from_url("/some/folder/repo.git"), None);
}

#[test]
fn auth_succeeds_with_valid_keychain_token_and_fails_on_401() {
    let dir = temp_dir("auth");
    let security = fake_security(&dir, Some("tok-release-1"));
    let (base, seen, server) = spawn_mock(vec![
        MockReply::json(200, &json!({"login": "st4s1k"})),
        MockReply::json(401, &json!({"message": "Bad credentials"})),
    ]);

    let ok = run_cli(&base, &security, &["auth", "--host", "github.com"]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );

    let bad = run_cli(&base, &security, &["auth", "--host", "github.com"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("no working GitHub token"),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );

    server.join().unwrap();
    let reqs = seen.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].target, "/user");
    assert_eq!(reqs[0].auth, "Bearer tok-release-1");
}

#[test]
fn create_sends_title_notes_draft_and_prerelease_to_rest_api() {
    let dir = temp_dir("create");
    let security = fake_security(&dir, Some("tok-create"));
    let notes = dir.join("notes.md");
    fs::write(&notes, "### New\n\n- **Added** Release API.\n").unwrap();
    let (base, seen, server) = spawn_mock(vec![MockReply::json(
        201,
        &json!({
            "id": 77,
            "html_url": "https://github.com/o/r/releases/tag/v1.426.0",
        }),
    )]);

    let out = run_cli(
        &base,
        &security,
        &[
            "create",
            "v1.426.0",
            "--title",
            "v1.426.0",
            "--notes-file",
            notes.to_str().unwrap(),
            "--draft",
            "--prerelease",
            "--host",
            "github.com",
            "--repo",
            "o/r",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "https://github.com/o/r/releases/tag/v1.426.0"
    );

    server.join().unwrap();
    let reqs = seen.lock().unwrap();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].method, "POST");
    assert_eq!(reqs[0].target, "/repos/o/r/releases");
    assert_eq!(reqs[0].auth, "Bearer tok-create");
    let body: Value = serde_json::from_slice(&reqs[0].body).unwrap();
    assert_eq!(body["tag_name"], "v1.426.0");
    assert_eq!(body["name"], "v1.426.0");
    assert_eq!(body["body"], "### New\n\n- **Added** Release API.\n");
    assert_eq!(body["draft"], true);
    assert_eq!(body["prerelease"], true);
}

#[test]
fn upload_with_clobber_finds_draft_deletes_existing_asset_and_uploads_new_bytes() {
    let dir = temp_dir("upload");
    let security = fake_security(&dir, Some("tok-upload"));
    let dmg = dir.join("PR-Watch-v1.426.0.dmg");
    let sha = dir.join("PR-Watch-v1.426.0.dmg.sha256");
    fs::write(&dmg, b"new-dmg-bytes").unwrap();
    fs::write(&sha, b"abc123  PR-Watch-v1.426.0.dmg\n").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let upload_url = format!("{base}/uploads/repos/o/r/releases/55/assets{{?name,label}}");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_bg = Arc::clone(&seen);
    let replies = VecDeque::from(vec![
        MockReply::json(404, &json!({"message": "Not Found"})),
        MockReply::json(
            200,
            &json!([{
                "id": 55,
                "tag_name": "v1.426.0",
                "draft": true,
                "upload_url": upload_url,
                "assets": [
                    {"id": 9001, "name": "PR-Watch-v1.426.0.dmg"}
                ]
            }]),
        ),
        MockReply::empty(204),
        MockReply::json(201, &json!({"id": 9002})),
        MockReply::json(201, &json!({"id": 9003})),
    ]);
    let server = thread::spawn(move || {
        let mut queue = replies;
        while let Some(reply) = queue.pop_front() {
            let (mut stream, _) = listener.accept().unwrap();
            let req = read_http_request(&mut stream);
            seen_bg.lock().unwrap().push(req);
            let response = format!(
                "HTTP/1.1 {} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                reply.status,
                reply.body.len(),
                reply.body
            );
            stream.write_all(response.as_bytes()).unwrap();
        }
    });

    let out = run_cli(
        &base,
        &security,
        &[
            "upload",
            "v1.426.0",
            "--clobber",
            "--host",
            "github.com",
            "--repo",
            "o/r",
            dmg.to_str().unwrap(),
            sha.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    server.join().unwrap();
    let reqs = seen.lock().unwrap();
    assert_eq!(reqs.len(), 5);
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].target, "/repos/o/r/releases/tags/v1.426.0");
    assert_eq!(reqs[1].method, "GET");
    assert_eq!(reqs[1].target, "/repos/o/r/releases?per_page=100");
    assert_eq!(reqs[2].method, "DELETE");
    assert_eq!(reqs[2].target, "/repos/o/r/releases/assets/9001");
    assert_eq!(reqs[3].method, "POST");
    assert_eq!(
        reqs[3].target,
        "/uploads/repos/o/r/releases/55/assets?name=PR-Watch-v1.426.0.dmg"
    );
    assert_eq!(reqs[3].content_type, "application/octet-stream");
    assert_eq!(reqs[3].body, b"new-dmg-bytes");
    assert_eq!(reqs[4].method, "POST");
    assert_eq!(
        reqs[4].target,
        "/uploads/repos/o/r/releases/55/assets?name=PR-Watch-v1.426.0.dmg.sha256"
    );
    assert_eq!(reqs[4].content_type, "text/plain");
    assert_eq!(reqs[4].body, b"abc123  PR-Watch-v1.426.0.dmg\n");
}

#[test]
fn edit_publishes_draft_and_promotes_prerelease_with_make_latest() {
    let dir = temp_dir("edit");
    let security = fake_security(&dir, Some("tok-edit"));
    let (base, seen, server) = spawn_mock(vec![
        MockReply::json(404, &json!({"message": "Not Found"})),
        MockReply::json(
            200,
            &json!([{"id": 88, "tag_name": "v1.426.0", "draft": true}]),
        ),
        MockReply::json(200, &json!({"id": 88, "draft": false})),
        MockReply::json(
            200,
            &json!({"id": 88, "tag_name": "v1.426.0", "prerelease": true}),
        ),
        MockReply::json(200, &json!({"id": 88, "prerelease": false})),
    ]);

    let publish = run_cli(
        &base,
        &security,
        &[
            "edit",
            "v1.426.0",
            "--draft=false",
            "--host",
            "github.com",
            "--repo",
            "o/r",
        ],
    );
    assert!(
        publish.status.success(),
        "{}",
        String::from_utf8_lossy(&publish.stderr)
    );

    let promote = run_cli(
        &base,
        &security,
        &[
            "edit",
            "v1.426.0",
            "--prerelease=false",
            "--latest",
            "--host",
            "github.com",
            "--repo",
            "o/r",
        ],
    );
    assert!(
        promote.status.success(),
        "{}",
        String::from_utf8_lossy(&promote.stderr)
    );

    server.join().unwrap();
    let reqs = seen.lock().unwrap();
    assert_eq!(reqs.len(), 5);
    assert_eq!(reqs[2].method, "PATCH");
    assert_eq!(reqs[2].target, "/repos/o/r/releases/88");
    assert_eq!(
        serde_json::from_slice::<Value>(&reqs[2].body).unwrap(),
        json!({"draft": false})
    );
    assert_eq!(reqs[4].method, "PATCH");
    assert_eq!(reqs[4].target, "/repos/o/r/releases/88");
    assert_eq!(
        serde_json::from_slice::<Value>(&reqs[4].body).unwrap(),
        json!({"prerelease": false, "make_latest": "true"})
    );
}

#[test]
fn view_and_error_paths_return_non_zero_on_missing_release_or_http_failure() {
    let dir = temp_dir("errors");
    let security = fake_security(&dir, Some("tok-err"));
    let (base, seen, server) = spawn_mock(vec![
        MockReply::json(200, &json!({"id": 12, "tag_name": "v1.426.0"})),
        MockReply::json(404, &json!({"message": "Not Found"})),
        MockReply::json(200, &json!([])),
        MockReply::json(500, &json!({"message": "boom"})),
    ]);

    let found = run_cli(
        &base,
        &security,
        &["view", "v1.426.0", "--host", "github.com", "--repo", "o/r"],
    );
    assert!(found.status.success());

    let missing = run_cli(
        &base,
        &security,
        &["view", "v9.9.9", "--host", "github.com", "--repo", "o/r"],
    );
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("release v9.9.9 not found"),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );

    let failed = run_cli(
        &base,
        &security,
        &[
            "create",
            "v1.426.0",
            "--host",
            "github.com",
            "--repo",
            "o/r",
        ],
    );
    assert_eq!(failed.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("HTTP 500"),
        "{}",
        String::from_utf8_lossy(&failed.stderr)
    );

    let usage = run_cli(&base, &security, &["edit", "v1.426.0", "--repo", "o/r"]);
    assert_eq!(usage.status.code(), Some(2));

    server.join().unwrap();
    assert_eq!(seen.lock().unwrap().len(), 4);
}

#[test]
fn find_release_retries_missing_draft_with_backoff_and_stops_paging() {
    let dir = temp_dir("retry-draft");
    let security = fake_security(&dir, Some("tok-retry"));
    let (base, seen, server) = spawn_mock(vec![
        MockReply::json(404, &json!({"message": "Not Found"})),
        MockReply::json(200, &json!([{"id": 10, "tag_name": "v1.433.0"}])),
        MockReply::json_with_link(
            200,
            &json!([{"id": 11, "tag_name": "v1.434.0", "draft": true}]),
            "</repos/o/r/releases?per_page=100&page=2>; rel=\"next\"",
        ),
    ]);

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", &security);
    let gh = Github::new();
    let repo = Repo {
        host: "github.com".to_string(),
        slug: "o/r".to_string(),
    };
    let mut sleeps = Vec::new();
    let found = find_release_with_sleep(&gh, &repo, "v1.434.0", |d| sleeps.push(d)).unwrap();

    assert_eq!(found["id"], 11);
    assert_eq!(found["tag_name"], "v1.434.0");
    assert_eq!(sleeps, vec![Duration::from_secs(1)]);

    server.join().unwrap();
    let reqs = seen.lock().unwrap();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0].target, "/repos/o/r/releases/tags/v1.434.0");
    assert_eq!(reqs[1].target, "/repos/o/r/releases?per_page=100");
    assert_eq!(reqs[2].target, "/repos/o/r/releases?per_page=100");
}

#[test]
fn find_release_exhausts_backoff_when_draft_never_appears() {
    let dir = temp_dir("retry-exhausted");
    let security = fake_security(&dir, Some("tok-exhausted"));
    let (base, seen, server) = spawn_mock(vec![
        MockReply::json(404, &json!({"message": "Not Found"})),
        MockReply::json(200, &json!([])),
        MockReply::json(200, &json!([])),
        MockReply::json(200, &json!([])),
        MockReply::json(200, &json!([])),
        MockReply::json(200, &json!([])),
    ]);

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", &security);
    let gh = Github::new();
    let repo = Repo {
        host: "github.com".to_string(),
        slug: "o/r".to_string(),
    };
    let mut sleeps = Vec::new();
    let err = find_release_with_sleep(&gh, &repo, "v1.434.0", |d| sleeps.push(d)).unwrap_err();

    assert!(err.to_string().contains("release v1.434.0 not found"));
    assert_eq!(
        sleeps,
        vec![
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
        ]
    );

    server.join().unwrap();
    assert_eq!(seen.lock().unwrap().len(), 6);
}

#[test]
fn the_token_goes_only_to_the_base_address() {
    let dir = temp_dir("token-own");
    let security = fake_security(&dir, Some("tok-own"));
    let (own, own_seen, own_server) = spawn_mock(vec![
        MockReply::json(200, &json!({})),
        MockReply::json(200, &json!({})),
    ]);
    let (other, other_seen, other_server) = spawn_mock(vec![MockReply::json(200, &json!({}))]);
    std::env::set_var("PRW_GITHUB_API", &own);
    std::env::set_var("PRW_SECURITY_COMMAND", &security);
    let gh = Github::new();
    let wait = Duration::from_secs(5);

    gh.get("github.com", &format!("{other}/x"), wait).unwrap();
    gh.get("github.com", &format!("{own}/y"), wait).unwrap();
    gh.get("github.com", "repos/o/r", wait).unwrap();

    other_server.join().unwrap();
    own_server.join().unwrap();
    assert_eq!(other_seen.lock().unwrap()[0].auth, "");
    for seen in own_seen.lock().unwrap().iter() {
        assert_eq!(seen.auth, "Bearer tok-own");
    }
}

#[test]
fn a_next_page_on_another_address_is_asked_without_the_token() {
    let dir = temp_dir("token-next");
    let security = fake_security(&dir, Some("tok-next"));
    let (other, other_seen, other_server) =
        spawn_mock(vec![MockReply::json(200, &json!([{"n": 2}]))]);
    let (own, own_seen, own_server) = spawn_mock(vec![MockReply::json_with_link(
        200,
        &json!([{"n": 1}]),
        &format!("<{other}/p2>; rel=\"next\""),
    )]);
    std::env::set_var("PRW_GITHUB_API", &own);
    std::env::set_var("PRW_SECURITY_COMMAND", &security);

    let pages = Github::new()
        .get_pages("github.com", "things", Duration::from_secs(5))
        .unwrap();

    other_server.join().unwrap();
    own_server.join().unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(own_seen.lock().unwrap()[0].auth, "Bearer tok-next");
    assert_eq!(other_seen.lock().unwrap()[0].auth, "");
}
