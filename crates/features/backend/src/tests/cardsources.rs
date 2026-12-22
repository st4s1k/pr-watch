use prw_sessions::testhelp::TestSessions;
use prw_store::store;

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

    TestSessions::damaged_ended(&mut conn, &"fix-shop-9".parse().unwrap()).unwrap();

    assert_eq!(listed(), alone);
    drop(std::fs::remove_dir_all(&dir));
}
