use serde_json::json;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::thread;

const TOKEN: &str = "tok-artifact-secret";

struct Seen {
    target: String,
    auth: String,
}

struct Reply {
    status: u16,
    location: Option<String>,
    body: Vec<u8>,
}

impl Reply {
    fn json(value: &serde_json::Value) -> Self {
        Self {
            status: 200,
            location: None,
            body: value.to_string().into_bytes(),
        }
    }

    fn bytes(body: Vec<u8>) -> Self {
        Self {
            status: 200,
            location: None,
            body,
        }
    }

    fn redirect(to: &str) -> Self {
        Self {
            status: 302,
            location: Some(to.to_string()),
            body: Vec::new(),
        }
    }
}

struct Server {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    handle: thread::JoinHandle<()>,
}

impl Server {
    fn start(replies: impl FnOnce(&str) -> Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let replies = replies(&base);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_bg = Arc::clone(&seen);
        let handle = thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut chunk = [0u8; 4096];
                while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = stream.read(&mut chunk).unwrap();
                    assert!(n > 0, "unexpected EOF before HTTP headers");
                    raw.extend_from_slice(&chunk[..n]);
                }
                let head = String::from_utf8_lossy(&raw).into_owned();
                let target = head
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("")
                    .to_string();
                let auth = head
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("authorization")
                            .then(|| v.trim().to_string())
                    })
                    .unwrap_or_default();
                seen_bg.lock().unwrap().push(Seen { target, auth });
                let location = reply
                    .location
                    .map(|l| format!("Location: {l}\r\n"))
                    .unwrap_or_default();
                let head = format!(
                    "HTTP/1.1 {} Status\r\n{location}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    reply.status,
                    reply.body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&reply.body).unwrap();
            }
        });
        Self { base, seen, handle }
    }

    fn finish(self) -> Vec<Seen> {
        self.handle.join().unwrap();
        std::mem::take(&mut *self.seen.lock().unwrap())
    }
}

fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in entries {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("artifact-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fake_security(dir: &Path) -> PathBuf {
    let script = dir.join("security");
    fs::write(&script, format!("#!/bin/sh\necho '{TOKEN}'\n")).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn run(base: &str, dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .arg("run")
        .arg("artifact")
        .args(args)
        .env("PRW_GITHUB_API", base)
        .env("PRW_SECURITY_COMMAND", fake_security(dir))
        .env_remove("PR_WATCH_TOOLS")
        .output()
        .unwrap()
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn listing(base: &str, expired: bool) -> serde_json::Value {
    json!({
        "total_count": 2,
        "artifacts": [
            {"id": 1, "name": "other", "expired": false,
             "archive_download_url": format!("{base}/repos/o/r/actions/artifacts/1/zip")},
            {"id": 2, "name": "tt-files", "expired": expired,
             "archive_download_url": format!("{base}/repos/o/r/actions/artifacts/2/zip")},
        ]
    })
}

#[test]
fn a_found_artifact_is_unzipped_and_the_token_stays_off_the_redirect_host() {
    let dir = temp_dir("found");
    let out_dir = dir.join("run8");
    let blob = Server::start(|_| {
        vec![Reply::bytes(zip_of(&[
            ("a.txt", "alpha"),
            ("sub/b.txt", "beta"),
        ]))]
    });
    let api = Server::start(|base| {
        vec![
            Reply::json(&listing(base, false)),
            Reply::redirect(&format!("{}/blob/x", blob.base)),
        ]
    });

    let out = run(
        &api.base,
        &dir,
        &[
            "123",
            "tt-files",
            out_dir.to_str().unwrap(),
            "--repo",
            "o/r",
        ],
    );

    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(fs::read_to_string(out_dir.join("a.txt")).unwrap(), "alpha");
    assert_eq!(
        fs::read_to_string(out_dir.join("sub/b.txt")).unwrap(),
        "beta"
    );
    let last = String::from_utf8_lossy(&out.stdout)
        .lines()
        .last()
        .unwrap()
        .to_string();
    assert_eq!(last, format!("2 files written to {}", out_dir.display()));
    let asked = api.finish();
    assert_eq!(
        asked[0].target,
        "/repos/o/r/actions/runs/123/artifacts?per_page=100"
    );
    assert_eq!(asked[1].target, "/repos/o/r/actions/artifacts/2/zip");
    assert_eq!(asked[1].auth, format!("Bearer {TOKEN}"));
    let blob_asked = blob.finish();
    assert_eq!(blob_asked[0].target, "/blob/x");
    assert_eq!(blob_asked[0].auth, "");
    assert!(!said(&out).contains(TOKEN));
}

#[test]
fn a_missing_name_fails_and_lists_the_names_present() {
    let dir = temp_dir("missing");
    let out_dir = dir.join("run8");
    let api = Server::start(|_| vec![Reply::json(&listing("http://unused", false))]);

    let out = run(
        &api.base,
        &dir,
        &["123", "nope", out_dir.to_str().unwrap(), "--repo", "o/r"],
    );

    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    let text = said(&out);
    assert!(text.contains("nope"), "{text}");
    assert!(
        text.contains("other") && text.contains("tt-files"),
        "{text}"
    );
    assert!(!out_dir.exists());
    api.finish();
}

#[test]
fn an_expired_artifact_says_so() {
    let dir = temp_dir("expired");
    let out_dir = dir.join("run8");
    let api = Server::start(|_| vec![Reply::json(&listing("http://unused", true))]);

    let out = run(
        &api.base,
        &dir,
        &[
            "123",
            "tt-files",
            out_dir.to_str().unwrap(),
            "--repo",
            "o/r",
        ],
    );

    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(said(&out).contains("expired"), "{}", said(&out));
    api.finish();
}

#[test]
fn an_entry_that_climbs_out_of_the_folder_is_refused_and_nothing_is_written() {
    let dir = temp_dir("climb");
    let out_dir = dir.join("run8");
    let api = Server::start(|base| {
        vec![
            Reply::json(&listing(base, false)),
            Reply::bytes(zip_of(&[("ok.txt", "fine"), ("../evil.txt", "bad")])),
        ]
    });

    let out = run(
        &api.base,
        &dir,
        &[
            "123",
            "tt-files",
            out_dir.to_str().unwrap(),
            "--repo",
            "o/r",
        ],
    );

    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(said(&out).contains("../evil.txt"), "{}", said(&out));
    assert!(!dir.join("evil.txt").exists());
    assert!(!out_dir.join("ok.txt").exists());
    assert!(!said(&out).contains(TOKEN));
    api.finish();
}
