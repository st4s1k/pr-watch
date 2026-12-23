use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

#[path = "../src/tests/module.rs"]
mod module;
#[path = "../src/tests/temp.rs"]
mod temp;
use temp::Temp;

const FIXTURE: &str = "../../ticketboard/tests/fixture/tickets/acme-invoices/ABC-100/ABC-100.xml";

fn world() -> (Temp, String) {
    let home = Temp::new();
    let tickets = home.0.join("work/tickets");
    let config = format!(r#"{{"tickets_dir": "{}"}}"#, tickets.display());
    home.put(".config/ticketboard/config.json", &config);
    let export = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let text = fs::read_to_string(export).expect("the fixture's export");
    home.put("work/tickets/acme-invoices/ABC-100/ABC-100.xml", &text);
    let repo = home.repo("repos/acme-invoices", "feature/ABC-100");
    let folder = repo.to_string_lossy().into_owned();
    (home, folder)
}

fn board(home: &Temp, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ticketboard"))
        .args(args)
        .env_clear()
        .env("HOME", &home.0)
        .env("TMPDIR", home.0.join("tmp"))
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("the program runs")
}

fn said(run: &Output) -> Value {
    let line = String::from_utf8_lossy(&run.stdout);
    serde_json::from_str(line.trim()).unwrap_or_else(|_| panic!("one JSON line, got {line:?}"))
}

#[test]
fn the_board_answers_with_no_prw_on_path() {
    let (home, repo) = world();
    let run = board(&home, &["probe", &repo]);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let probe = said(&run);
    assert_eq!(probe["key"], "ABC-100");
    assert_eq!(probe["away"], false);
    assert_eq!(probe["service"], "acme-invoices");
}

#[test]
fn the_card_without_credentials_says_one_line() {
    let (home, repo) = world();
    let tw = home.0.join(".local/bin/ticket-workflow");
    fs::create_dir_all(tw.parent().unwrap()).unwrap();
    fs::write(&tw, "#!/bin/sh\necho 'no Jira login saved' >&2\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tw, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let ask = r#"{"key":"","seen":{},"fresh":false}"#;
    let run = board(&home, &["jira", &repo, ask]);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let card = said(&run);
    assert_eq!(card["ok"], false);
    let why = card["why"].as_str().expect("a line");
    assert!(why.contains("ticket-workflow jira login"), "{why}");
    assert!(!why.contains('\n'), "{why}");
}

#[test]
fn the_board_draws_with_no_prw_on_path() {
    let (home, repo) = world();
    let run = board(&home, &["board", &repo, r#"{"key":"","seen":null}"#]);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let drawn = said(&run);
    assert_eq!(drawn["ok"], true, "{drawn}");
    assert_eq!(drawn["story"]["key"], "ABC-100");
    assert_eq!(drawn["jira"], Value::Null);
}

#[test]
fn a_wrong_call_says_the_usage_and_exits_2() {
    let home = Temp::new();
    for args in [
        &[][..],
        &["probe"],
        &["jira", "."],
        &["jira", ".", "not json"],
        &["board", "."],
        &["moves", "."],
        &["pace", "."],
        &["name", "."],
        &["peer", "."],
    ] {
        let run = board(&home, args);
        assert_eq!(run.status.code(), Some(2), "{args:?}");
        let err = String::from_utf8_lossy(&run.stderr);
        assert!(
            err.contains(
                "ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask> | board <folder> <ask> | moves <folder> <ask> | pace <folder> <ask> | name <folder> <ask> | peer <folder> <ask>"
            ),
            "{args:?}: {err}"
        );
        assert!(run.stdout.is_empty(), "{args:?}");
    }
}

fn hooks_ask(word: &str) -> String {
    let text = include_str!("../../../ticketboard/tests/fixture/asks.js");
    module::module_json(text)[word]["ask"].to_string()
}

#[test]
fn the_asks_the_hooks_make_are_taken_by_each_word() {
    let (home, repo) = world();
    let tw = home.0.join(".local/bin/ticket-workflow");
    fs::create_dir_all(tw.parent().unwrap()).unwrap();
    fs::write(&tw, "#!/bin/sh\necho 'no Jira login saved' >&2\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tw, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let probe = board(&home, &["probe", &repo]);
    assert_eq!(said(&probe)["key"], "ABC-100");
    let drawn = said(&board(&home, &["board", &repo, &hooks_ask("board")]));
    assert_eq!(drawn["ok"], true, "{drawn}");
    assert_eq!(drawn["story"]["key"], "ABC-100");
    let card = board(&home, &["jira", &repo, &hooks_ask("jira")]);
    assert_eq!(card.status.code(), Some(0));
    assert_eq!(said(&card)["ok"], false, "no credentials in this home");
    let probed = board(&home, &["jira-probe", &repo, &hooks_ask("jira-probe")]);
    assert_eq!(probed.status.code(), Some(0), "the ask was read");
    let said = said(&probed);
    assert_eq!(said["ok"], false, "no credentials in this home");
    assert!(
        said["why"]
            .as_str()
            .is_some_and(|why| why.contains("no Jira login")),
        "{said}"
    );
    let moves = board(&home, &["moves", &repo, &hooks_ask("moves")]);
    assert_eq!(moves.status.code(), Some(0), "the ask was read");
    let moves = self::said(&moves);
    assert_eq!(moves["said"], serde_json::json!([]));
    assert_eq!(moves["known"]["story"], "ABC-100");
    let pace = board(&home, &["pace", &repo, &hooks_ask("pace")]);
    assert_eq!(pace.status.code(), Some(0), "the ask was read");
    assert_eq!(
        String::from_utf8_lossy(&pace.stdout),
        "{\"github\":30000,\"jira\":30000,\"urls\":120000}\n"
    );
    let name = board(&home, &["name", &repo, &hooks_ask("name")]);
    assert_eq!(name.status.code(), Some(0), "the ask was read");
    assert_eq!(
        String::from_utf8_lossy(&name.stdout),
        "{\"name\":\"INV-7-invoices\",\"started\":false}\n"
    );
    let peer = board(&home, &["peer", &repo, &hooks_ask("peer")]);
    assert_eq!(peer.status.code(), Some(0), "the ask was read");
    assert_eq!(
        String::from_utf8_lossy(&peer.stdout),
        "{\"key\":\"s-platform\",\"name\":\"platform-chat\",\"notice\":null,\"text\":\"on it\"}\n"
    );
}

#[test]
fn a_broken_config_fails_probe_with_one_stderr_line() {
    let (home, repo) = world();
    home.put(".config/ticketboard/config.json", r#"{"tickets_dir": "#);
    let run = board(&home, &["probe", &repo]);
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "");
    let err = String::from_utf8_lossy(&run.stderr);
    assert_eq!(err.lines().count(), 1, "{err:?}");
    assert!(err.contains("config.json"), "{err:?}");
}

#[test]
fn a_broken_config_still_lets_pace_succeed() {
    let (home, repo) = world();
    home.put(".config/ticketboard/config.json", r#"{"tickets_dir": "#);
    let pace = board(&home, &["pace", &repo, &hooks_ask("pace")]);
    assert_eq!(
        pace.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&pace.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&pace.stdout),
        "{\"github\":30000,\"jira\":30000,\"urls\":120000}\n"
    );
}
