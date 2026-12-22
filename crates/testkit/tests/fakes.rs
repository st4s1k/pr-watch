use std::io::{Read, Write};
use std::net::TcpStream;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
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

fn long_world(said: &str) -> String {
    let mut answers: Vec<_> = (0..400)
        .map(|at| json!({"call": format!("GET filler/{at}"), "body": {"said": said.repeat(100)}}))
        .collect();
    answers.push(json!({"call": "GET user", "body": {"login": said}}));
    json!({ "answers": answers }).to_string()
}

#[test]
fn a_world_swapped_while_github_is_asked_is_never_read_half_written() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let sandbox = Sandbox::new("");
    let worlds = [long_world("a"), long_world("b")];
    sandbox.world(&worlds[0]);
    let gh = FakeGithub::start(
        sandbox.root().join("gh-world.json"),
        sandbox.root().join("github.log"),
    );
    let done = AtomicBool::new(false);
    let asks = 500;
    let torn: Vec<_> = thread::scope(|scope| {
        scope.spawn(|| {
            for world in worlds.iter().cycle() {
                if done.load(Ordering::SeqCst) {
                    break;
                }
                sandbox.world(world);
            }
        });
        let answers: Vec<_> = (0..asks)
            .map(|_| raw_get(&gh.url, "/user").map(|(status, _)| status))
            .collect();
        done.store(true, Ordering::SeqCst);
        answers
            .into_iter()
            .filter(|answer| *answer != Ok(200))
            .collect()
    });
    assert!(
        torn.is_empty(),
        "{} of {asks} answers were not 200, the first: {:?}",
        torn.len(),
        torn.first()
    );
}

#[test]
fn a_swapped_world_leaves_no_second_file_beside_it() {
    let sandbox = Sandbox::new("");
    let files = || {
        let mut names: Vec<_> = std::fs::read_dir(sandbox.root())
            .unwrap()
            .map(|one| one.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    let before = files();
    assert!(before.iter().any(|name| name == "gh-world.json"));
    for said in ["a", "b", "c"] {
        sandbox.world(&long_world(said));
    }
    assert_eq!(files(), before);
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

fn github_of(sandbox: &Sandbox, world: &str) -> FakeGithub {
    let file = sandbox.root().join("world.json");
    std::fs::write(&file, world).unwrap();
    FakeGithub::start(file, sandbox.root().join("github.log"))
}

fn assert_fault(url: &str, path: &str, named: &str) {
    let (status, body) = raw_get(url, path).expect("answered");
    let said = String::from_utf8_lossy(&body).into_owned();
    assert_eq!(status, 599, "{said}");
    let reply: Value = serde_json::from_str(&said).expect("a JSON body");
    let words = reply["message"]
        .as_str()
        .or_else(|| reply["errorMessages"][0].as_str())
        .unwrap_or_else(|| panic!("the fault has words: {said}"));
    assert!(words.contains(named), "{named} is not in: {words}");
}

#[test]
fn a_world_that_does_not_parse_answers_599_and_names_it() {
    let sandbox = Sandbox::new("");
    let world = sandbox.root().join("world.json");
    let gh = github_of(&sandbox, r#"{"answers":["#);
    for broken in [r#"{"answers":["#, "", "[]", r#"{"answer": []}"#] {
        std::fs::write(&world, broken).unwrap();
        assert_fault(&gh.url, "/said", &world.display().to_string());
    }
    std::fs::remove_file(&world).unwrap();
    assert_fault(&gh.url, "/said", &world.display().to_string());
    one_answer_world(&world, "A");
    let (status, _) = raw_get(&gh.url, "/said").expect("answered");
    assert_eq!(status, 200);
}

#[test]
fn a_world_entry_without_a_call_answers_599() {
    let sandbox = Sandbox::new("");
    let world = sandbox.root().join("world.json");
    let gh = github_of(&sandbox, r#"{"answers": [{"body": {}}]}"#);
    assert_fault(&gh.url, "/said", "answers[0]");
    std::fs::write(
        &world,
        r#"{"answers": [{"call": "GET said", "body": {}}, {"call": 7}]}"#,
    )
    .unwrap();
    assert_fault(&gh.url, "/said", "answers[1]");
}

#[test]
fn a_missing_file_answers_599_and_names_the_path() {
    let sandbox = Sandbox::new("");
    let nope = sandbox.root().join("nope").display().to_string();
    let gh = github_of(
        &sandbox,
        &json!({"answers": [{"call": "GET pack", "file": nope}]}).to_string(),
    );
    assert_fault(&gh.url, "/pack", &nope);
}

#[test]
fn a_status_written_as_text_answers_599() {
    let sandbox = Sandbox::new("");
    let gh = github_of(
        &sandbox,
        &json!({"answers": [
            {"call": "GET said", "status": "500", "body": {}},
            {"call": "GET low", "status": 99, "body": {}},
            {"call": "GET high", "status": 600, "body": {}},
            {"call": "GET plain", "body": {}}
        ]})
        .to_string(),
    );
    for call in ["said", "low", "high"] {
        assert_fault(&gh.url, &format!("/{call}"), &format!("GET {call}"));
    }
    let (status, _) = raw_get(&gh.url, "/plain").expect("answered");
    assert_eq!(status, 200);
}

#[test]
fn a_mark_that_never_comes_answers_599_for_github_and_jira() {
    let sandbox = Sandbox::new("");
    let limit = Duration::from_millis(100);
    let mark = sandbox.root().join("go.mark").display().to_string();
    let world = sandbox.root().join("world.json");
    std::fs::write(
        &world,
        json!({"answers": [{"call": "GET hold", "until": "go.mark", "body": {}}]}).to_string(),
    )
    .unwrap();
    let gh = FakeGithub::start_waiting(world, sandbox.root().join("github.log"), limit);
    let jira = FakeJira::start_waiting(
        sandbox.root().to_path_buf(),
        &[("GET /hold", r#"until go.mark 201 {"ready":true}"#)],
        limit,
    );
    let began = Instant::now();
    assert_fault(&gh.url, "/hold", &mark);
    assert_fault(&jira.url, "/hold", &mark);
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_call_log_that_cannot_be_written_is_said() {
    let sandbox = Sandbox::new("");
    let world = sandbox.root().join("world.json");
    one_answer_world(&world, "A");
    let log = sandbox.root().join("missing").join("github.log");
    let gh = FakeGithub::start(world, log.clone());
    assert_fault(&gh.url, "/said", &log.display().to_string());
}

fn run_fake(program: &str, words: &[&str], env: &[(&str, &Path)]) -> Output {
    Command::new(program)
        .args(words)
        .env_remove("FAKE_DOCKER_LOG")
        .envs(env.iter().copied())
        .output()
        .unwrap_or_else(|why| panic!("{program} runs: {why}"))
}

fn assert_stopped(run: &Output, file: &Path) {
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "it went on: {said}");
    assert!(said.contains(&file.display().to_string()), "{said}");
}

#[test]
fn a_fake_program_that_cannot_write_its_call_log_stops_and_names_it() {
    let sandbox = Sandbox::new("");
    let log = sandbox.root().join("missing").join("calls.log");
    let sessions = sandbox.root().join("sessions");
    std::fs::write(&sessions, "").unwrap();
    for (program, name) in [
        (env!("CARGO_BIN_EXE_fake-docker"), "FAKE_DOCKER_LOG"),
        (env!("CARGO_BIN_EXE_fake-tmux"), "FAKE_TMUX_LOG"),
        (env!("CARGO_BIN_EXE_fake-launchctl"), "FAKE_LAUNCHCTL_LOG"),
    ] {
        let env = [("FAKE_TMUX_SESSIONS", sessions.as_path()), (name, &log)];
        assert_stopped(&run_fake(program, &["list"], &env), &log);
    }
}

#[test]
fn fake_docker_stops_on_an_images_file_it_cannot_read() {
    let sandbox = Sandbox::new("");
    let images = sandbox.root().join("images");
    let run = run_fake(
        env!("CARGO_BIN_EXE_fake-docker"),
        &["image", "prune"],
        &[("FAKE_DOCKER_IMAGES", &images)],
    );
    assert_stopped(&run, &images);
}
