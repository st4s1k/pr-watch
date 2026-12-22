use prw_sessions::testhelp::TestSessions;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;

use super::*;
use crate::cards::tests::{EnvGuard, FakeParts};

#[test]
fn a_cards_sessions_are_those_with_no_session_of_yours_while_they_cannot_be_read() {
    let dir = std::env::temp_dir().join(format!("prw-cardsources-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    let state_dir = StateDir::new(&dir);
    let _claude = EnvGuard::set("CLAUDE_CONFIG_DIR", &dir);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let parts = FakeParts::new();
    let listed = || {
        CardSources::of(&state_dir, &parts)
            .sessions(&["ORD-5".to_string()], &[])
            .unwrap()
    };
    let alone = listed();
    TestSessions::yours(&dir, "ORD-5 by hand").unwrap();
    assert_ne!(listed(), alone, "your session is on the list");

    TestSessions::damaged_running(&mut conn, &"fix-shop-9".parse().unwrap()).unwrap();

    assert_eq!(listed(), alone);
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn a_sessions_read_that_fails_is_not_a_card_with_no_session() {
    let dir = fresh_dir("prw-serve-cardsources-unread");
    let state_dir = StateDir::new(&dir);
    drop(prw_store::store::open(&state_dir.db()).unwrap());
    let parts = FakeParts::new();
    let sources = CardSources::of(&state_dir, &parts);
    let keys = ["PRJ-1".to_string()];
    assert_eq!(sources.sessions(&keys, &[]), Ok(Vec::new()));

    TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
    let why = sources.sessions(&keys, &[]).unwrap_err();
    assert!(
        why.line.starts_with("the sessions could not be read: "),
        "{why}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
