//! Two false red rows of Health: the login row after an update (the server kept the folder of the bundle the update
//! deleted, so `claude auth status` could not run), and its fix, which a login does not give for any failure but
//! Claude saying it is logged out. Plus the server moving to its own folder at start.
use crate::common::server::Server;
use crate::common::PRW;
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use testkit::{Run, Sandbox};

const CONFIG: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#;

/// `prw <args>` from a folder that was deleted under it, as a restarted server sees its old bundle.
fn from_deleted_folder(s: &Sandbox, env: &[(&str, &str)], args: &[&str]) -> Run {
    let mut command = s.command(Path::new("/bin/sh"));
    command
        .arg("-c")
        .arg(r#"mkdir gone && cd gone && rmdir ../gone && exec "$@""#)
        .arg("sh")
        .arg(PRW)
        .args(args)
        .current_dir(s.root())
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command.output().expect("runs");
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn setup() -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&crate::errors_health::health_world(
        (0, "me\n"),
        (0, "acme/orders\n"),
    ));
    s.install("fake-tty", "claude");
    s
}

fn background(health: &Value) -> Option<Value> {
    health["checks"]
        .as_array()?
        .iter()
        .find(|one| one["id"] == "background" && one["level"] == "red")
        .cloned()
}

#[test]
fn the_login_check_runs_in_the_state_folder_so_a_deleted_process_folder_is_no_problem() {
    let s = setup();
    let run = from_deleted_folder(&s, &[], &["health", "--json"]);
    let health: Value = run.json();
    assert_eq!(background(&health), None, "{health} {}", run.err);
}

#[test]
fn a_check_that_fails_with_no_answer_gives_open_logs_and_a_logout_still_gives_the_login() {
    let s = setup();
    // a claude that fails without saying anything of a login
    let broken = s.bin().join("claude");
    s.remove("claude"); // the fake is a link: write a new file, never through it
    std::fs::write(&broken, "#!/bin/sh\necho boom >&2\nexit 1\n").unwrap();
    let mut perms = std::fs::metadata(&broken).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&broken, perms).unwrap();
    let red = background(&s.prw(&["health", "--json"]).json()).expect("a red row");
    assert_eq!(red["fix"], "Open Logs.", "{red}");

    // Claude says it is logged out: the login fix (a fresh state, the first answer is kept 10 minutes)
    let s = setup();
    let out = s.prw_with(
        &[("FAKE_CLAUDE_LOGGED_OUT", "1")],
        "",
        &["health", "--json"],
    );
    let red = background(&out.json()).expect("a red row");
    assert_eq!(red["fix"], "Run claude auth login in a terminal.", "{red}");
}

#[test]
fn a_server_started_from_a_deleted_folder_moves_to_its_own_folder_at_start() {
    let s = setup();
    let mut command = s.command(Path::new("/bin/sh"));
    command
        .arg("-c")
        .arg(r#"mkdir gone && cd gone && rmdir ../gone && exec "$0" serve"#)
        .arg(PRW)
        .current_dir(s.root())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let server = Server::spawn(command);
    let pid = server.child.id().to_string();
    let lsof = std::process::Command::new("lsof")
        .args(["-a", "-p", &pid, "-d", "cwd", "-Fn"])
        .output()
        .expect("lsof runs");
    let said = String::from_utf8_lossy(&lsof.stdout).into_owned();
    let own = Path::new(PRW).parent().unwrap().parent().unwrap();
    let want = std::fs::canonicalize(own).unwrap();
    let got = said
        .lines()
        .find_map(|line| line.strip_prefix('n'))
        .unwrap_or_default();
    assert_eq!(
        std::fs::canonicalize(got).ok(),
        Some(want),
        "its folder: {said:?}"
    );
}

#[test]
fn the_login_check_starts_claude_with_telemetry_off() {
    let s = setup();
    s.prw(&["health", "--json"]);
    assert!(crate::common::quiet_starts(&s) >= 1, "the login check ran");
}
