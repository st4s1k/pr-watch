use serde_json::{json, Value};

use super::{Lent, FILE};
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;

fn lent_text(state: &StateDir) -> Value {
    serde_json::from_str(&std::fs::read_to_string(state.join(FILE)).unwrap()).unwrap()
}

fn lend(state: &StateDir, key: &str) -> std::io::Result<()> {
    let pick = ["git", "cherry-pick", "abc1234"].map(String::from).to_vec();
    Lent::new(state).set(key, &state.join("tree"), &[pick])
}

fn entry(state: &StateDir) -> Value {
    json!({"folder": state.join("tree"), "commands": [["git", "cherry-pick", "abc1234"]]})
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_and_keeps_its_bytes() {
    let state = StateDir::from(fresh_dir("prw-lent-unread"));
    lend(&state, "acme/orders#1").unwrap();
    lend(&state, "acme/orders#2").unwrap();
    let mut bytes = std::fs::read(state.join(FILE)).unwrap();
    bytes.extend([0xff, 0xfe]);
    std::fs::write(state.join(FILE), &bytes).unwrap();

    let set = lend(&state, "acme/orders#1");

    assert_eq!(std::fs::read(state.join(FILE)).unwrap(), bytes);
    assert_eq!(set.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    drop(std::fs::remove_dir_all(&*state));
}

#[test]
fn a_file_that_is_not_there_gets_the_first_entry() {
    let state = StateDir::from(fresh_dir("prw-lent-first"));
    lend(&state, "acme/orders#1").unwrap();
    assert_eq!(lent_text(&state), json!({"acme/orders#1": entry(&state)}));
    drop(std::fs::remove_dir_all(&*state));
}

#[test]
fn a_file_that_holds_no_json_object_starts_anew() {
    let state = StateDir::from(fresh_dir("prw-lent-anew"));
    for text in ["{ cut off", "[1, 2]"] {
        std::fs::write(state.join(FILE), text).unwrap();
        lend(&state, "acme/orders#1").unwrap();
        assert_eq!(lent_text(&state), json!({"acme/orders#1": entry(&state)}));
    }
    drop(std::fs::remove_dir_all(&*state));
}

#[cfg(unix)]
#[test]
fn branch_times_out_without_hanging() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let dir = prw_types::fresh_dir("prw-lent-timeout");
    let script = dir.join("git");
    std::fs::write(&script, "#!/bin/sh\nsleep 3600\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let out = super::branch_with(script.to_str().unwrap(), &dir, Duration::from_millis(100));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "");
}
