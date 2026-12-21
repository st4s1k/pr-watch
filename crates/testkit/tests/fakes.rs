use std::io::{Read, Write};
use std::net::TcpStream;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use testkit::{FakeGithub, FakeJira, Sandbox};

fn stopped(sandbox: &Sandbox, fake: &str, name: &str) -> String {
    let Err(payload) = catch_unwind(AssertUnwindSafe(|| sandbox.install(fake, name))) else {
        panic!("{fake} was not built and still went in");
    };
    payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_else(|| panic!("the stop carries its words"))
}

#[test]
fn a_fake_that_is_not_built_stops_the_test_and_names_how_to_build_it() {
    let sandbox = Sandbox::new("");
    let words = stopped(&sandbox, "fake-never-built", "docker");
    assert!(words.contains("fake-never-built"), "{words}");
    assert!(
        words.contains("cargo build -p testkit -p prw-host -p pr-watch -p ticket-workflow --bins"),
        "{words}"
    );
}

#[test]
fn a_fake_that_is_not_built_leaves_no_link_in_the_sandbox_bin() {
    let sandbox = Sandbox::new("");
    stopped(&sandbox, "fake-never-built", "docker");
    let left: Vec<_> = std::fs::read_dir(sandbox.bin())
        .unwrap_or_else(|why| panic!("the bin folder: {why}"))
        .flatten()
        .map(|one| one.file_name())
        .collect();
    assert!(
        left.iter()
            .all(|name| !name.to_string_lossy().starts_with("docker")),
        "{left:?}"
    );
}

#[test]
fn a_fake_that_is_built_goes_into_the_sandbox_bin() {
    let sandbox = Sandbox::new("");
    sandbox.install("fake-docker", "docker");
    assert!(sandbox
        .bin()
        .join(format!("docker{}", std::env::consts::EXE_SUFFIX))
        .is_file());
}

#[cfg(unix)]
#[test]
fn sandbox_command_drops_parent_pr_watch_dev_home() {
    let sandbox = Sandbox::new("");
    let prev = std::env::var_os("PR_WATCH_DEV_HOME");
    std::env::set_var("PR_WATCH_DEV_HOME", "/x");
    let mut cmd = sandbox.command(std::path::Path::new("/bin/sh"));
    cmd.args(["-c", "printf '%s' \"${PR_WATCH_DEV_HOME:-}\""]);
    let out = cmd.output().expect("sh runs");
    match prev {
        Some(v) => std::env::set_var("PR_WATCH_DEV_HOME", v),
        None => std::env::remove_var("PR_WATCH_DEV_HOME"),
    }
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

fn raw_get(url: &str, path: &str) -> Result<(u16, Vec<u8>), String> {
    let addr = url.trim_start_matches("http://");
    let mut stream = TcpStream::connect(addr).map_err(|why| format!("connect: {why}"))?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|why| format!("write: {why}"))?;
    let mut data = Vec::new();
    stream
        .read_to_end(&mut data)
        .map_err(|why| format!("read: {why}"))?;
    if data.is_empty() {
        return Err("connection closed".into());
    }
    let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") else {
        return Err("incomplete headers".into());
    };
    let head = String::from_utf8_lossy(&data[..at]);
    let status: u16 = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let length: usize = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse().ok())?
        })
        .unwrap_or(0);
    let body = data[at + 4..].to_vec();
    if body.len() < length {
        return Err(format!("incomplete body: {} of {length}", body.len()));
    }
    Ok((status, body))
}

#[test]
fn fake_jira_drop_closes_the_socket_without_a_reply() {
    let jira = FakeJira::start(&[("GET /drop", "drop")]);
    let err = raw_get(&jira.url, "/drop").expect_err("dropped");
    assert_eq!(err, "connection closed");
    assert_eq!(jira.seen().len(), 1);
}

#[test]
fn fake_jira_sleep_waits_before_replying() {
    let jira = FakeJira::start(&[("GET /slow", r#"sleep 120 {"ok":true}"#)]);
    let began = Instant::now();
    let (status, body) = raw_get(&jira.url, "/slow").expect("answered");
    assert!(began.elapsed() >= Duration::from_millis(100));
    assert_eq!(status, 200);
    assert_eq!(body, br#"{"ok":true}"#);
}

#[test]
fn fake_jira_until_waits_for_the_marker_file() {
    let sandbox = Sandbox::new("");
    let jira = FakeJira::start_in(
        sandbox.root().to_path_buf(),
        &[("GET /hold", r#"until go.mark 201 {"ready":true}"#)],
    );
    let url = jira.url.clone();
    let (tx, rx) = mpsc::channel();
    let caller = thread::spawn(move || {
        let _ = tx.send(raw_get(&url, "/hold"));
    });
    assert!(rx.recv_timeout(Duration::from_millis(60)).is_err());
    std::fs::write(sandbox.root().join("go.mark"), b"go").unwrap();
    let (status, body) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("answered after marker")
        .expect("ok reply");
    let _ = caller.join();
    assert_eq!(status, 201);
    assert_eq!(body, br#"{"ready":true}"#);
}

#[test]
fn fake_jira_cut_closes_the_body_before_content_length() {
    let jira = FakeJira::start(&[("GET /cut", r#"cut 5 {"ok":true,"more":"body"}"#)]);
    let err = raw_get(&jira.url, "/cut").expect_err("cut body");
    assert!(err.starts_with("incomplete body: 5 of "), "{err}");
}

#[test]
fn fake_github_cut_after_bytes_closes_the_body_before_content_length() {
    let sandbox = Sandbox::new("");
    let world = sandbox.root().join("world.json");
    let log = sandbox.root().join("github.log");
    std::fs::write(
        &world,
        json!({"answers": [{
            "call": "GET cut",
            "body": {"ok": true, "more": "body"},
            "cut_after_bytes": 5
        }]})
        .to_string(),
    )
    .unwrap();
    let gh = FakeGithub::start(world, log);
    let err = raw_get(&gh.url, "/cut").expect_err("cut body");
    assert!(err.starts_with("incomplete body: 5 of "), "{err}");
}

fn one_answer_world(world: &std::path::Path, said: &str) {
    std::fs::write(
        world,
        json!({"answers": [
            {"call": "GET other", "body": {"said": "never"}},
            {"call": "GET said", "body": {"said": said}}
        ]})
        .to_string(),
    )
    .unwrap();
}

#[test]
fn the_world_file_is_parsed_once_for_many_requests() {
    let sandbox = Sandbox::new("");
    let world = sandbox.root().join("world.json");
    one_answer_world(&world, "A");
    let gh = FakeGithub::start(world, sandbox.root().join("github.log"));
    for _ in 0..20 {
        let (status, body) = raw_get(&gh.url, "/said").expect("answered");
        assert_eq!(
            (status, body.as_slice()),
            (200, br#"{"said":"A"}"#.as_slice())
        );
    }
    assert_eq!(gh.world_parses(), 1);
}

#[test]
fn a_rewritten_world_answers_the_next_request() {
    let sandbox = Sandbox::new("");
    let world = sandbox.root().join("world.json");
    one_answer_world(&world, "A");
    let gh = FakeGithub::start(world.clone(), sandbox.root().join("github.log"));
    for round in 0..200 {
        let said = if round % 2 == 0 { "A" } else { "B" };
        one_answer_world(&world, said);
        let (status, body) = raw_get(&gh.url, "/said").expect("answered");
        assert_eq!(
            (status, String::from_utf8_lossy(&body).into_owned()),
            (200, format!(r#"{{"said":"{said}"}}"#)),
            "round {round}"
        );
    }
}
