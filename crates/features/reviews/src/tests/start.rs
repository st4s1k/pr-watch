use super::*;

#[test]
fn a_review_is_told_its_folder_is_no_checkout_and_which_repo_to_name() {
    let words = Start::first_words(
        "api",
        "ghe.acme.test/acme/api",
        "7",
        "abcdef0123",
        false,
        &[],
    );
    assert!(words.contains("not a git repo"));
    assert!(words.contains("-R ghe.acme.test/acme/api"));
    assert!(words.contains("prw read pr api 7 file <path>"));
    assert!(!words.contains("{repo}"));
}

#[test]
fn a_pass_is_reported_after_ten_minutes_once() {
    assert!(!Start::fault_due(0, FAULT_WAIT - 60, None), "9 minutes");
    assert!(Start::fault_due(0, FAULT_WAIT + 60, None), "11 minutes");
    assert!(
        !Start::fault_due(0, FAULT_WAIT + 180, Some(0)),
        "reported already"
    );
    assert!(
        Start::fault_due(1000, 1000 + FAULT_WAIT + 60, Some(0)),
        "a newer pass"
    );
}

#[test]
fn a_pass_is_chosen_from_what_was_seen() {
    let others = |ended, by_hand| Seen::Others { ended, by_hand };
    let mine = |text_only, recheck| Seen::Mine { text_only, recheck };
    let cases = [
        (others(false, false), Pass::Full),
        (others(true, false), Pass::Recheck),
        (others(true, true), Pass::Full),
        (mine(false, false), Pass::MineFirst),
        (mine(false, true), Pass::MineRecheck),
        (mine(true, true), Pass::Description),
        (Seen::Short, Pass::Full),
    ];
    for (number, (seen, pass)) in cases.into_iter().enumerate() {
        assert_eq!(seen.pass(), pass, "case {number}");
    }
}

#[test]
fn only_a_new_text_at_the_head_read_is_text_only() {
    let dir = std::env::temp_dir().join(format!("prw-rv-text-only-{}", std::process::id()));
    let conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    let notes = prw_core::keep::Keep::on(&conn);
    let only = |head, other| TextPass::text_only(&conn, "orders#7", head, other);
    notes
        .note_put("text-read", "orders#7", r#"{"head":"abc","print":"p"}"#)
        .unwrap();
    assert!(!only("abc", false), "the text did not change");
    notes
        .note_put(crate::textpass::CHANGED, "orders#7", "edited")
        .unwrap();
    assert!(only("abc", false));
    assert!(!only("def", false), "another head");
    assert!(!only("abc", true), "something else changed too");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_pass_tells_its_live_session_once_and_a_pass_with_no_session_tells_nothing() {
    use crate::sessionworld::{World, KEY, NOW};
    let mut w = World::new("tell");
    w.running("orders-301-review");
    w.live("orders-301-review", Kind::Review, "working", NOW - 60);
    w.sessions
        .expect_send()
        .with(
            mockall::predicate::eq("orders-301-review"),
            mockall::predicate::eq("continue"),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    w.ctx(|_, sessions, _, ctx| {
        Start::tell(ctx, sessions, KEY, "continue");
        Start::tell(ctx, sessions, "orders#999", "continue");
    });
}
