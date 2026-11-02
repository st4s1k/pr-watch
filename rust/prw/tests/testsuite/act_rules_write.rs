//! The one write of Settings outside prw's state folder: "Add them for me" puts prw's permission rules into
//! `permissions.allow` of `~/.claude/settings.json`. A file that is not JSON is left as it is and nothing else is
//! written; a good one is copied to the state folder's `backups/` first and keeps everything else in it; a second press
//! adds nothing and copies nothing; with no file there is nothing to copy.
use crate::common;

use std::fs;

use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

fn press(server: &Server) -> Value {
    server.api("POST", "/api/setup/rules", &json!({})).json()
}

fn backups(s: &Sandbox) -> usize {
    fs::read_dir(s.state().join("backups")).map_or(0, |dir| dir.count())
}

#[test]
fn the_rules_write_keeps_a_backup_and_never_breaks_the_file() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let server = Server::start(&s, &[]);
    let file = s.home().join(".claude").join("settings.json");

    // no file yet: made, with nothing to copy
    let made = press(&server);
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(made["status"], "added");
    assert_eq!(backups(&s), 0);
    fs::remove_file(&file).unwrap();

    // a file that is not JSON: refused, left as it is, no backup
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "{ not json").unwrap();
    let refused = press(&server);
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(refused["message"]
        .as_str()
        .unwrap()
        .starts_with("Not added:"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "{ not json");
    assert_eq!(backups(&s), 0);

    // a file that is not Claude Code's shape: refused too
    fs::write(&file, r#"{"permissions": {"allow": "all"}}"#).unwrap();
    assert_eq!(press(&server)["ok"], false);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        r#"{"permissions": {"allow": "all"}}"#
    );

    // a good file: copied first, everything else kept
    let old = r#"{"permissions": {"allow": ["Bash(ls:*)"]}, "model": "x"}"#;
    fs::write(&file, old).unwrap();
    let added = press(&server);
    assert_eq!(added["ok"], true, "{added}");
    assert_eq!(backups(&s), 1);
    let kept = fs::read_dir(s.state().join("backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        fs::read_to_string(kept).unwrap(),
        old,
        "the old file, as it was"
    );
    let now: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(now["model"], "x");
    assert_eq!(now["permissions"]["allow"][0], "Bash(ls:*)");
    assert_eq!(now["permissions"]["allow"].as_array().unwrap().len(), 2);

    // pressed again: nothing added, nothing copied
    let again = press(&server);
    assert_eq!(again["status"], "present");
    assert_eq!(backups(&s), 1);
    assert_eq!(
        now,
        serde_json::from_str::<Value>(&fs::read_to_string(&file).unwrap()).unwrap()
    );
    server.stop();
}
