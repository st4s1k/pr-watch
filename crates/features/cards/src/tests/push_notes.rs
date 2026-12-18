use prw_pr::pr::Pr;
use serde_json::{json, Value};

use super::PushNotes;

const HEAD: &str = "abcdef0123";

fn notes(lost: &str, rebase: Value) -> PushNotes {
    PushNotes {
        auto: true,
        pushed: Value::Null,
        hold: String::new(),
        lost: lost.into(),
        rebase,
        conflict: Value::Null,
        carried: Value::Null,
    }
}

#[test]
fn a_push_lost_at_this_head_says_not_pushed_pushed_meanwhile() {
    let line = notes(HEAD, Value::Null).line(Pr::Fixing, HEAD, true);
    assert_eq!(
        line["line"],
        json!({"text": "not pushed: pushed meanwhile", "needs": false})
    );
}

#[test]
fn a_push_lost_at_an_older_head_says_nothing() {
    let line = notes("0123456789", Value::Null).line(Pr::Fixing, HEAD, true);
    assert_eq!(line, json!({"on": true}));
}

#[test]
fn a_rebase_the_check_stopped_at_this_head_keeps_its_words_and_last_lines() {
    let kept = json!({"state": "skipped", "head": HEAD, "main": "m1", "reason": "check",
        "text": "the check failed (make test)", "detail": "line 24\nthe tests broke"});
    let shown = notes("", kept).rebase_part(HEAD);
    assert_eq!(
        shown,
        json!({"state": "skipped", "reason": "check", "text": "the check failed (make test)",
            "detail": "line 24\nthe tests broke"})
    );
}

#[test]
fn a_rebase_skipped_at_an_older_head_is_not_on_the_card() {
    let kept =
        json!({"state": "skipped", "head": "0123456789", "text": "the check failed (make test)"});
    assert_eq!(notes("", kept).rebase_part(HEAD), Value::Null);
}

#[test]
fn the_files_a_conflict_session_kept_show_only_while_the_head_is_the_one_it_read() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    assert_eq!(
        PushNotes::of(&conn, "o#1").unwrap().conflict_part(HEAD),
        Value::Null
    );
    prw_store::keep::Keep::on(&conn)
        .note_put(
            prw_pr::engine::CONFLICT_UNMERGED,
            "o#1",
            &json!({"head": HEAD, "files": ["a.rs", "b.rs"]}).to_string(),
        )
        .unwrap();
    let kept = PushNotes::of(&conn, "o#1").unwrap();
    assert_eq!(kept.conflict_part(HEAD), json!({"files": ["a.rs", "b.rs"]}));
    assert_eq!(
        kept.conflict_part("fedcba9876"),
        Value::Null,
        "a push moved the head: the old files are not this conflict's"
    );
}
