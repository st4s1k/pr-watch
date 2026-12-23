use prw_dev::github::{Github, Pages};
use reqwest::Method;
use serde_json::json;
use std::io::Write;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use syn::visit::Visit;

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("src is readable").flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() && name != "tests" {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") && name != "tests.rs" {
            found.push(path);
        }
    }
    found
}

struct GhCalls {
    file: String,
    hits: Vec<String>,
}

impl<'ast> Visit<'ast> for GhCalls {
    fn visit_lit_str(&mut self, lit: &'ast syn::LitStr) {
        let value = lit.value();
        if value == "gh" || value.starts_with("gh ") || value.contains("GH_HOST") {
            self.hits.push(format!("{}: {:?}", self.file, value));
        }
    }
}

#[test]
fn no_src_file_starts_gh() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut hits = Vec::new();
    for path in sources(&src) {
        let rel = path
            .strip_prefix(&src)
            .expect("under src")
            .to_string_lossy()
            .into_owned();
        let text = std::fs::read_to_string(&path).expect("source is readable");
        let parsed = syn::parse_file(&text).unwrap_or_else(|why| panic!("{rel}: {why}"));
        let mut scan = GhCalls {
            file: rel,
            hits: Vec::new(),
        };
        scan.visit_file(&parsed);
        hits.extend(scan.hits);
    }
    assert!(
        hits.is_empty(),
        "dev/board-window/src/ still references gh:\n{}",
        hits.join("\n")
    );
}

#[test]
fn github_client_uses_keychain_token_and_rest_api() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("github-client-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let security = dir.join("security");
    std::fs::write(&security, "#!/bin/sh\necho 'tok-dev-123'\n").unwrap();
    std::fs::set_permissions(&security, std::fs::Permissions::from_mode(0o755)).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let base_for_thread = base.clone();

    let server = thread::spawn(move || {
        for _ in 0..5 {
            let (mut stream, _) = listener.accept().unwrap();
            let req = crate::common::read_http_request(&mut stream);
            assert_eq!(req.auth, "Bearer tok-dev-123");
            let response = match (req.method.as_str(), req.target.as_str()) {
                ("GET", "/user") => {
                    let body = r#"{"login":"st4s1k"}"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                }
                ("GET", "/repos/o/r/releases?per_page=100") => {
                    let body = r#"[{"tag_name":"v1.0.0"}]"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nLink: <{base_for_thread}/repos/o/r/releases?page=2>; rel=\"next\"\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                }
                ("GET", "/repos/o/r/releases?page=2") => {
                    let body = r#"[{"tag_name":"v1.1.0"}]"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                }
                ("PUT", "/repos/o/r/actions/permissions") => {
                    let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                    assert_eq!(body, json!({"enabled": true, "allowed_actions": "all"}));
                    "HTTP/1.1 204 No Content\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
                        .to_string()
                }
                ("POST", "/uploads/123?name=app%201.dmg") => {
                    assert_eq!(req.content_type, "application/octet-stream");
                    assert_eq!(req.body, b"dmg-bytes");
                    "HTTP/1.1 201 Created\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}"
                        .to_string()
                }
                (method, target) => panic!("unexpected request: {method} {target}"),
            };
            stream.write_all(response.as_bytes()).unwrap();
        }
    });

    std::env::set_var("PRW_GITHUB_API", &base);
    std::env::set_var("PRW_SECURITY_COMMAND", &security);

    let gh = Github::new();
    assert!(gh.signed_in("github.com"));

    let pages = match gh
        .get_pages_checked(
            "github.com",
            "repos/o/r/releases?per_page=100",
            Duration::from_secs(5),
        )
        .unwrap()
    {
        Pages::Ok(pages) => pages,
        Pages::Denied(status) => panic!("denied: HTTP {status}"),
    };
    let tags: Vec<&str> = pages
        .iter()
        .filter_map(|v| v["tag_name"].as_str())
        .collect();
    assert_eq!(tags, vec!["v1.0.0", "v1.1.0"]);

    gh.write(
        "github.com",
        Method::PUT,
        "repos/o/r/actions/permissions",
        Some(&json!({"enabled": true, "allowed_actions": "all"})),
        Duration::from_secs(5),
    )
    .unwrap();

    gh.upload_asset(
        "github.com",
        &format!("{base}/uploads/123{{?name,label}}"),
        "app 1.dmg",
        "application/octet-stream",
        b"dmg-bytes".to_vec(),
        Duration::from_secs(5),
    )
    .unwrap();

    server.join().unwrap();

    let args = Github::git_credential_args(&dir);
    assert_eq!(args.len(), 4);
    assert_eq!(args[0], "-c");
    assert_eq!(args[1], "credential.helper=");
    assert_eq!(args[2], "-c");
    assert!(args[3].starts_with("credential.helper=!'"));
    assert!(args[3].ends_with("' git-credential"));

    let _ = std::fs::remove_dir_all(&dir);
}
