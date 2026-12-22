use std::cell::Cell;

use prw_core::log;
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::clock;
use prw_types::failure::usage;
use prw_types::fresh_dir;
use serde_json::json;

use super::*;

fn state(name: &str) -> StateDir {
    let folder = fresh_dir(&format!("prw-passread-{name}"));
    let state_dir = StateDir::new(&folder);
    let config = json!({"repos": [{"repo": "acme/orders", "name": "orders", "folder": folder}]});
    std::fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

fn claim(state_dir: &StateDir, key: &str, session: &str, head: &str) {
    let conn = store::open(&state_dir.db()).unwrap();
    let body = json!({
        "session": session,
        "head": head,
        "author": "ann",
        "at": clock::now(),
    });
    Keep::on(&conn)
        .note_put("review-claim", key, &body.to_string())
        .unwrap();
}

#[test]
fn a_failed_database_open_returns_no_head_and_logs_the_pr_and_error() {
    let state_dir = state("open-fails");
    let pass = PassRead {
        state_dir: &state_dir,
        session: "s1",
        open: || Err(usage("database is locked")),
    };

    let (head, lines) = log::captured(|| pass.head("orders", "167"));

    assert_eq!(head, None);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("orders#167"), "{}", lines[0]);
    assert!(lines[0].contains("database is locked"), "{}", lines[0]);
}

#[test]
fn head_matches_only_the_session_that_holds_the_claim() {
    let state_dir = state("claim-head");
    claim(&state_dir, "orders#167", "s1", "abc1230");
    let open = || store::open(&state_dir.db()).map_err(usage);

    let owned = PassRead {
        state_dir: &state_dir,
        session: "s1",
        open,
    };
    let other = PassRead {
        state_dir: &state_dir,
        session: "s2",
        open,
    };
    let empty = PassRead {
        state_dir: &state_dir,
        session: "",
        open,
    };

    assert_eq!(owned.head("orders", "167").as_deref(), Some("abc1230"));
    assert_eq!(other.head("orders", "167"), None);
    assert_eq!(empty.head("orders", "167"), None);
}

#[test]
fn read_words_are_kept_for_the_claiming_session() {
    let state_dir = state("keep-words");
    claim(&state_dir, "orders#167", "s1", "abc1230");
    let pass = PassRead {
        state_dir: &state_dir,
        session: "s1",
        open: || store::open(&state_dir.db()).map_err(usage),
    };

    pass.keep("orders", "167", vec![18050, 55580]);

    let conn = store::open(&state_dir.db()).unwrap();
    let kept = Keep::on(&conn)
        .note_get("pass-words", "orders#167")
        .unwrap()
        .unwrap();
    let words: Vec<u64> = serde_json::from_str(&kept).unwrap();
    assert_eq!(words, vec![18050, 55580]);
}

#[test]
fn an_unknown_repo_returns_no_head_without_opening_the_database() {
    let state_dir = state("unknown-repo");
    let calls = Cell::new(0usize);
    let pass = PassRead {
        state_dir: &state_dir,
        session: "s1",
        open: || {
            calls.set(calls.get() + 1);
            store::open(&state_dir.db()).map_err(usage)
        },
    };

    assert_eq!(pass.head("billing", "5"), None);
    assert_eq!(calls.get(), 0);
}
